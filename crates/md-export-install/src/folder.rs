use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

/// The most that a repository or archive may unpack to.
const LARGEST: u64 = 2 << 30;

/// A new directory that files from elsewhere go into, and never out of. It holds no links.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self(root)
    }

    pub(crate) fn root(&self) -> &Path {
        &self.0
    }

    pub(crate) fn inside(&self, path: &str) -> Self {
        Self(self.0.join(path))
    }

    /// Writes a file, in place of any that is there. `used` counts all of them.
    pub(crate) fn write(
        &self,
        path: &str,
        data: impl Read,
        is_program: bool,
        used: &mut u64,
    ) -> Result<(), String> {
        let path = inside(path)?;
        let failed = |error: io::Error| format!("{path}: {error}");
        let to = self.0.join(&path);
        if let Some(around) = to.parent() {
            fs::create_dir_all(around).map_err(failed)?;
        }
        let mut file = File::create(&to).map_err(failed)?;
        let left = LARGEST.saturating_sub(*used);
        *used += io::copy(&mut data.take(left + 1), &mut file).map_err(failed)?;
        if *used > LARGEST {
            return Err("holds more than 2 GB".into());
        }
        if is_program {
            allow_running(&to).map_err(failed)?;
        }
        Ok(())
    }

    /// For archives made on Windows, or by tools that forget who may run what.
    pub(crate) fn allow_running(&self, program: &str) -> Result<(), String> {
        let path = self.0.join(program);
        if !path.is_file() {
            return Ok(()); // the plugin's own check says so, by name
        }
        allow_running(&path).map_err(|error| format!("{program}: {error}"))
    }
}

#[cfg(unix)]
fn allow_running(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path)?.permissions();
    permissions.set_mode(permissions.mode() | 0o111);
    fs::set_permissions(path, permissions)
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "as on Unix")]
fn allow_running(_: &Path) -> io::Result<()> {
    Ok(())
}

/// A path with `/`, without the parts that change nothing, if it stays inside a directory on every system.
pub(crate) fn inside(path: &str) -> Result<String, String> {
    let parts: Vec<_> = path
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    // Windows leaves out dots and spaces at the end, so two names could be the same file.
    let is_changed = |part: &str| cfg!(windows) && part.ends_with(['.', ' ']);
    let is_unsafe =
        |part: &&str| *part == ".." || part.contains(['\\', ':', '\0']) || is_changed(part);
    if path.starts_with('/') || parts.iter().any(is_unsafe) {
        return Err(format!(
            "{path:?} is not a path that stays inside its folder"
        ));
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_inside() {
        assert_eq!(inside("./a//b c/").unwrap(), "a/b c");
        assert_eq!(inside("").unwrap(), "");
        for path in ["/a", "..", "a/../b", "a\\..\\b", "C:/a", "a:b", "a\0"] {
            assert!(inside(path).is_err(), "{path:?}");
        }
    }
}
