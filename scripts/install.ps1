# Installs md-export on Windows for the current user, or updates it:
# https://github.com/jdc-projects/md-export#install
#
# It writes only to %LOCALAPPDATA%\Programs\md-export, and adds the folder `current` in it to the user's PATH.
# MD_EXPORT_VERSION chooses another version, and MD_EXPORT_RELEASES another address to download from.

# In a block, so that half a download does nothing and `iex` leaves nothing behind in the user's terminal.
# For the same reason it throws, as `exit` would close that terminal. With -File, throwing gives exit code 1.
& {
    Set-StrictMode -Version 3
    $ErrorActionPreference = 'Stop'

    $version = '@VERSION@' # each release has its own version here
    if ($env:MD_EXPORT_VERSION) { $version = $env:MD_EXPORT_VERSION }
    $releases = 'https://github.com/jdc-projects/md-export/releases'
    if ($env:MD_EXPORT_RELEASES) { $releases = $env:MD_EXPORT_RELEASES }
    $root = "$env:LOCALAPPDATA\Programs\md-export"
    $folder = "$root\$version"
    $current = "$root\current"
    $temporary = "$root\.new-$([guid]::NewGuid())"
    $system = [Environment]::SystemDirectory

    function Get-Target {
        # Unlike the environment, this gives the real processor to an emulated PowerShell too.
        $key = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
        $processor = (Get-ItemProperty -LiteralPath $key).PROCESSOR_ARCHITECTURE
        switch ($processor) {
            'AMD64' { 'x86_64-pc-windows-msvc' }
            'ARM64' { 'aarch64-pc-windows-msvc' }
            default { throw "md-export does not support this processor, $processor" }
        }
    }

    function Find-OtherInstall {
        # The terminal's own PATH may be older than an install made since it opened.
        $paths = @($env:Path) + @('User', 'Machine' | ForEach-Object { [Environment]::GetEnvironmentVariable('Path', $_) })
        $ours = "^$([regex]::Escape($root))\\(current|[0-9][^\\]*)$"
        foreach ($place in ($paths -join ';') -split ';') {
            $place = $place.Trim().Trim('"').TrimEnd('\')
            if ($place -and $place -notmatch $ours -and [IO.File]::Exists("$place\md-export.exe")) {
                return "$place\md-export.exe"
            }
        }
    }

    function Test-Program($Path) {
        $program = "$Path\md-export.exe"
        if (-not [IO.File]::Exists($program)) { return $false }
        try { "$(& $program --version)" -eq "md-export $version" }
        catch { Write-Warning "$_"; $false }
    }

    function Receive-File($Name) {
        $url = "$releases/download/v$version/$Name"
        & "$system\curl.exe" --fail --location --silent --show-error `
            --proto '=https,file' --proto-redir '=https' --connect-timeout 30 --speed-limit 1 --speed-time 60 `
            --retry 3 --globoff --output $Name $url
        if ($LASTEXITCODE -ne 0) { throw "Cannot download $url" }
    }

    function Get-Sha256($Path) {
        # Windows PowerShell started by a program that PowerShell 7 started cannot find Get-FileHash.
        $stream = [IO.File]::OpenRead($Path)
        try { [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($stream)) -replace '-' }
        finally { $stream.Dispose() }
    }

    function Move-Folder($From, $To) {
        # A virus scanner may hold the new programs open for a moment.
        for ($attempt = 1; ; $attempt++) {
            try { [IO.Directory]::Move($From, $To); return }
            catch { if ($attempt -eq 20) { throw } }
            Start-Sleep -Milliseconds 500
        }
    }

    function Get-Release {
        $name = "md-export-$version-$target"
        # The tools below work in this folder, as they may not understand every character of its path.
        Push-Location -LiteralPath $temporary
        try {
            Receive-File 'SHA256SUMS'
            $expected = $null
            foreach ($line in [IO.File]::ReadAllLines("$temporary\SHA256SUMS")) {
                $sum, $file = $line -split '\s+', 2
                if ($file -eq "$name.zip") { $expected = $sum }
            }
            if (-not $expected) { throw "Release $version has no $name.zip" }

            Write-Output "Downloading $name.zip"
            Receive-File "$name.zip"
            if ((Get-Sha256 "$temporary\$name.zip") -ne $expected) {
                throw "The checksum of $name.zip is wrong, so nothing was installed. Try again"
            }
            & "$system\tar.exe" -xf "$name.zip"
            if ($LASTEXITCODE -ne 0) { throw "Cannot unpack $name.zip" }
        }
        finally { Pop-Location }
        if (-not (Test-Program "$temporary\$name")) {
            throw 'The new md-export does not run here, so nothing was installed'
        }
        if (Test-Path -LiteralPath $folder) { Move-Folder $folder "$temporary\broken" }
        Move-Folder "$temporary\$name" $folder
    }

    function Switch-Current {
        $old = $null
        if (Test-Path -LiteralPath $current) {
            $old = @((Get-Item -LiteralPath $current -Force).Target)[0]
            if ($old -eq $folder) { return }
            [IO.Directory]::Delete($current) # the junction only
        }
        try { $null = New-Item -ItemType Junction -Path $current -Target $folder }
        catch {
            if ($old) { $null = New-Item -ItemType Junction -Path $current -Target $old }
            throw
        }
    }

    function Add-ToPath($Key) {
        # Unexpanded, to keep the %VARIABLES% of the others.
        $old = [string]$Key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($old -split ';').TrimEnd('\') -notcontains $current) {
            $kind = 'ExpandString'
            if ($old) { $kind = $Key.GetValueKind('Path') }
            $Key.SetValue('Path', (@($old.TrimEnd(';'), $current) -ne '' -join ';'), $kind)
            # Windows tells running programs of a change only when it is made this way, even to nothing.
            [Environment]::SetEnvironmentVariable('MD_EXPORT_NOTHING', $null, 'User')
            Write-Output "Added $current to your PATH. Terminals that are already open may need opening again"
        }
        if (($env:Path -split ';').TrimEnd('\') -notcontains $current) { $env:Path = "$($env:Path.TrimEnd(';'));$current" }
    }

    if ($version -like '@*') { throw "This copy belongs to no release. Set MD_EXPORT_VERSION to a version from $releases" }
    if ($version -notmatch '^[0-9][0-9A-Za-z.+-]*$') { throw "'$version' is not a version, such as 1.2.0" }
    if ($releases -notmatch '^(https|file)://') { throw 'MD_EXPORT_RELEASES must start with https:// or file://' }
    if (-not $env:LOCALAPPDATA) { throw 'LOCALAPPDATA is not set' }
    $target = Get-Target
    foreach ($tool in 'curl.exe', 'tar.exe') {
        if (-not [IO.File]::Exists("$system\$tool")) { throw "This needs $tool, which Windows 10 version 1803 and later have" }
    }
    $other = Find-OtherInstall
    if ($other) {
        throw "md-export is already installed another way, at $other. Update it that way, or remove it first"
    }

    $environment = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $lock = $null
    try {
        try {
            $null = New-Item -ItemType Directory -Force -Path $root
            # Windows deletes it when this ends, however it ends.
            $lock = New-Object IO.FileStream "$root\.lock", 'OpenOrCreate', 'ReadWrite', 'None', 1, 'DeleteOnClose'
            $null = New-Item -ItemType Directory -Path $temporary
        }
        catch { throw "Cannot write to $root, or another install is running: $_" }

        if (Test-Program $folder) { Write-Output "md-export $version is already installed" }
        else {
            Get-Release
            Write-Output "Installed md-export $version in $folder"
        }
        # For `md-export update`; the number is the version of this layout.
        [IO.File]::WriteAllText("$root\installed-by-script", "1`n")
        Switch-Current
        Add-ToPath $environment

        # Windows moves no folder with a running program in it, so that one stays whole until the next time.
        foreach ($old in [IO.Directory]::GetDirectories($root)) {
            $name = Split-Path $old -Leaf
            if ($name -match '^([0-9]|\.new-)' -and $old -ne $folder -and $old -ne $temporary) {
                try { [IO.Directory]::Move($old, "$temporary\old-$name") } catch { Write-Verbose "$_" }
            }
        }
    }
    finally {
        $environment.Dispose()
        Remove-Item -LiteralPath $temporary -Recurse -Force -ErrorAction SilentlyContinue
        if ($lock) { $lock.Dispose() }
        if ((Test-Path -LiteralPath $root) -and -not [IO.Directory]::GetFileSystemEntries($root)) {
            [IO.Directory]::Delete($root)
        }
    }
}
