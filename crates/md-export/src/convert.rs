use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use clap::ValueEnum;
use filedescriptor::{FileDescriptor, StdioDescriptor};
use jiff::Timestamp;
use md_export_core::{Directory, Error, convert};
use tempfile::NamedTempFile;
use tracing::warn;

use crate::{Failure, config::Source};

/// Converts one document
#[derive(clap::Args)]
pub(crate) struct Args {
    /// Markdown file, or `-` for stdin
    input: PathBuf,

    /// Where to write, or `-` for stdout; beside the input by default
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Output format; by default from the output's extension
    #[arg(long, value_enum)]
    format: Option<Format>,

    /// Directory that images may come from; the document's own by default
    #[arg(long, value_name = "DIRECTORY")]
    image_root: Option<PathBuf>,

    /// Fail if there is any warning
    #[arg(long)]
    strict: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Pdf,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
        }
    }
}

impl From<Format> for md_export_core::Format {
    fn from(format: Format) -> Self {
        match format {
            Format::Pdf => Self::Pdf,
        }
    }
}

pub(crate) fn run(args: &Args, config: Option<&Path>) -> Result<(), Failure> {
    let from_stdin = is_dash(&args.input);
    let name = if from_stdin {
        "stdin".into()
    } else {
        args.input.display().to_string()
    };
    let document = |cause: &dyn std::fmt::Display| Failure::Document(format!("{name}: {cause}"));

    let format = format(args)?;
    let output = match &args.output {
        Some(path) => path.clone(),
        None if from_stdin => "-".into(),
        None => args.input.with_extension(format.extension()),
    };
    if !from_stdin && !is_dash(&output) && is_same(&output, &args.input) {
        return Err(Failure::Usage(format!("{name} would overwrite itself")));
    }
    let date = creation_date()?;
    let config = Source::find(config)?;
    let settings = config.read()?;

    let base = match args.input.parent() {
        Some(parent) if !from_stdin && parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    let markdown = read(&args.input).map_err(|error| document(&error))?;
    let root = args.image_root.as_deref().unwrap_or(base);
    let files = Directory::new(root, base)
        .map_err(|error| Failure::Usage(format!("image root {}: {error}", root.display())))?;

    let converted = quietly(|| convert(&markdown, format.into(), date, &files, &settings))
        .map_err(|error| match error {
            Error::Plugin { .. } => Failure::Plugin(format!("{name}: {error}")),
            Error::Config { .. } => config.failure(&error),
            _ => document(&error),
        })?;
    for warning in &converted.warnings {
        warn!("{name}: {warning}");
    }
    if args.strict && !converted.warnings.is_empty() {
        return Err(document(&"has warnings, which --strict does not allow"));
    }
    write(&output, &converted.data)
        .map_err(|error| Failure::Document(format!("{}: {error}", output.display())))
}

/// Whether both lead to one file, however they are written.
fn is_same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn is_dash(path: &Path) -> bool {
    path == Path::new("-")
}

fn format(args: &Args) -> Result<Format, Failure> {
    if let Some(format) = args.format {
        return Ok(format);
    }
    let Some(extension) = args.output.as_ref().and_then(|path| path.extension()) else {
        return Ok(Format::Pdf);
    };
    let extension = extension.to_string_lossy();
    Format::from_str(&extension, true).map_err(|_| {
        Failure::Usage(format!(
            "cannot write .{extension}; use --format, or an extension such as .pdf"
        ))
    })
}

fn creation_date() -> Result<Timestamp, Failure> {
    let Some(value) = env::var_os("SOURCE_DATE_EPOCH") else {
        return Ok(Timestamp::now());
    };
    let seconds = value.to_str().and_then(|text| text.parse().ok());
    seconds
        .and_then(|seconds| Timestamp::from_second(seconds).ok())
        .ok_or_else(|| {
            Failure::Usage(format!(
                "SOURCE_DATE_EPOCH is not a number of seconds: {}",
                value.display()
            ))
        })
}

fn read(input: &Path) -> io::Result<String> {
    if is_dash(input) {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    fs::read_to_string(input)
}

/// Discards what `work` prints, as Typst's SVG library does for some emoji, which would damage the output.
fn quietly<T>(work: impl FnOnce() -> T) -> T {
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let redirect = |to: &File| FileDescriptor::redirect_stdio(to, StdioDescriptor::Stdout);
    let stdout = OpenOptions::new()
        .write(true)
        .open(nowhere)
        .map(|to| redirect(&to));
    let result = work();
    if let Ok(Ok(stdout)) = stdout {
        // If this fails, so does writing to it, which is reported.
        let _ = FileDescriptor::redirect_stdio(&stdout, StdioDescriptor::Stdout);
    }
    result
}

fn write(output: &Path, data: &[u8]) -> io::Result<()> {
    if is_dash(output) {
        let mut stdout = io::stdout().lock();
        stdout.write_all(data)?;
        return stdout.flush();
    }
    let output = output.canonicalize().unwrap_or_else(|_| output.into());
    let existing = fs::metadata(&output).ok();
    if existing
        .as_ref()
        .is_some_and(|existing| !existing.is_file())
    {
        return fs::write(output, data);
    }
    // Written beside it first, so that a full disk does not cost the previous version.
    let folder = output.parent().filter(|folder| *folder != Path::new(""));
    let mut file = new_file(folder.unwrap_or(Path::new(".")))?;
    file.write_all(data)?;
    if let Some(existing) = existing {
        file.as_file().set_permissions(existing.permissions())?;
    }
    file.persist(output)?;
    Ok(())
}

#[cfg(unix)]
fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;

    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666)) // less the user's umask
        .tempfile_in(folder)
}

#[cfg(not(unix))]
fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    NamedTempFile::new_in(folder)
}
