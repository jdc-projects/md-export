//! What the install scripts lay out: a folder for each version, and a way to the one in use. The rules are theirs too.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use semver::Version;

#[cfg(unix)]
use unix as system;
#[cfg(windows)]
use windows as system;

use crate::config::shown;

pub(super) const PROGRAM: &str = if cfg!(windows) {
    "md-export.exe"
} else {
    "md-export"
};

fn wrong(path: &Path, error: &dyn std::fmt::Display) -> String {
    format!("{}: {error}", shown(path))
}

/// A folder to work in, inside the root. While it exists, no other run or install script changes anything there.
pub(super) struct Work {
    folder: PathBuf,
    lock: system::Lock,
}

impl Work {
    pub(super) fn start(root: &Path) -> Result<Self, String> {
        let folder = folder(root);
        let lock = system::Lock::take(root, &folder)?;
        let _ = fs::remove_dir_all(&folder); // from a run that was cut short
        fs::create_dir(&folder).map_err(|error| wrong(&folder, &error))?;
        Ok(Self { folder, lock })
    }

    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// Does all of `task`, even if a signal comes. That then stops this program afterwards.
    pub(super) fn whole<T>(&self, task: impl FnOnce() -> T) -> T {
        self.lock.whole(task)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn folder(root: &Path) -> PathBuf {
    root.join(".new")
}

/// Moves a folder, in one step.
pub(super) fn rename(from: &Path, to: &Path) -> Result<(), String> {
    system::rename(from, to).map_err(|error| wrong(to, &error))
}

/// Whether the way to the version in use leads into `root`, so that it can be changed.
pub(super) fn check_way(root: &Path) -> Result<(), String> {
    let way = system::way(root)?;
    let real = way.canonicalize().map_err(|error| wrong(&way, &error))?;
    if crate::config::without_prefix(real).starts_with(root) {
        return Ok(());
    }
    Err(wrong(&way, &format!("does not lead to {}", shown(root))))
}

/// Makes the version in `folder` the one in use, or changes nothing.
pub(super) fn switch(root: &Path, folder: &Path) -> Result<(), String> {
    check_way(root)?;
    let way = system::way(root)?;
    system::switch(&way, folder).map_err(|error| wrong(&way, &error))
}

/// Deletes every other version, but one that Windows is running. That stays whole until the next time.
pub(super) fn remove_others(root: &Path, used: &Path) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let is_version = name
            .to_str()
            .is_some_and(|name| Version::parse(name).is_ok());
        if is_version && path != used && path.join(PROGRAM).is_file() && !system::is_running(&path)
        {
            let to = folder(root).join(Path::new("old").with_extension(&name));
            // First out of the way, so that none is ever there in part.
            if fs::rename(&path, &to).is_ok() {
                let _ = fs::remove_dir_all(to);
            }
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::{
        fs::File,
        os::unix::fs::symlink,
        process::exit,
        sync::{
            Arc, Mutex,
            atomic::{AtomicBool, Ordering},
        },
        thread,
    };

    use signal_hook::{
        consts::{SIGHUP, SIGINT, SIGTERM},
        iterator::Signals,
    };

    use super::{Path, PathBuf, fs, io, wrong};
    use crate::config::home_folder;

    pub(super) struct Lock {
        path: PathBuf,
        busy: Arc<Mutex<()>>,
        is_stopped: Arc<AtomicBool>,
    }

    impl Lock {
        pub(super) fn take(root: &Path, work: &Path) -> Result<Self, String> {
            let path = root.join(".lock");
            // Before there is anything to leave behind.
            let signals = Signals::new([SIGHUP, SIGINT, SIGTERM]);
            let mut signals = signals.map_err(|error| error.to_string())?;
            File::create_new(&path).map_err(|error| match error.kind() {
                io::ErrorKind::AlreadyExists => format!(
                    "another install is running. If not, one was cut short: delete {} and try again",
                    super::shown(&path)
                ),
                _ => wrong(&path, &error),
            })?;
            let lock = Self {
                path: path.clone(),
                busy: Arc::default(),
                is_stopped: Arc::default(),
            };
            let (busy, is_stopped) = (Arc::clone(&lock.busy), Arc::clone(&lock.is_stopped));
            let work = work.to_owned();
            thread::spawn(move || {
                let signal = signals.forever().next().unwrap_or_default();
                is_stopped.store(true, Ordering::SeqCst);
                let _busy = busy.lock();
                let _ = fs::remove_dir_all(work);
                let _ = fs::remove_file(path);
                exit(128 + signal);
            });
            Ok(lock)
        }

        pub(super) fn whole<T>(&self, task: impl FnOnce() -> T) -> T {
            let busy = self.busy.lock();
            if self.is_stopped.load(Ordering::SeqCst) {
                drop(busy);
                wait_for_the_end();
            }
            task()
        }
    }

    /// The other thread ends this program.
    fn wait_for_the_end() -> ! {
        loop {
            thread::park();
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    pub(super) fn way(_: &Path) -> Result<PathBuf, String> {
        let home = home_folder().ok_or("HOME is not set to a folder")?;
        Ok(home.join(".local/bin/md-export"))
    }

    pub(super) fn switch(way: &Path, folder: &Path) -> io::Result<()> {
        let new = way.with_file_name(".md-export-new");
        if new.is_symlink() {
            fs::remove_file(&new)?; // from a run that was cut short
        }
        symlink(folder.join(super::PROGRAM), &new)?;
        fs::rename(&new, way).inspect_err(|_| drop(fs::remove_file(&new)))
    }

    /// It goes on without its files.
    pub(super) fn is_running(_: &Path) -> bool {
        false
    }
}

#[cfg(windows)]
mod windows {
    use std::{
        fs::{File, OpenOptions},
        os::windows::fs::OpenOptionsExt,
        thread,
        time::Duration,
    };

    use super::{Path, PathBuf, fs, io, wrong};

    const READ_WRITE_DELETE: u32 = 0xC001_0000;
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    const IS_OPEN_ELSEWHERE: i32 = 32;

    /// Windows deletes it when this ends, however it ends.
    pub(super) struct Lock(#[expect(dead_code, reason = "only kept open")] File);

    impl Lock {
        pub(super) fn take(root: &Path, _: &Path) -> Result<Self, String> {
            let path = root.join(".lock");
            let file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .access_mode(READ_WRITE_DELETE)
                .share_mode(0)
                .custom_flags(DELETE_ON_CLOSE)
                .open(&path);
            file.map(Self).map_err(|error| {
                if error.raw_os_error() == Some(IS_OPEN_ELSEWHERE) {
                    "another install is running".into()
                } else {
                    wrong(&path, &error)
                }
            })
        }

        #[expect(clippy::unused_self, reason = "as on Unix")]
        pub(super) fn whole<T>(&self, task: impl FnOnce() -> T) -> T {
            task()
        }
    }

    /// A virus scanner may hold new programs open for a moment.
    pub(super) fn rename(from: &Path, to: &Path) -> io::Result<()> {
        for _ in 0..20 {
            if fs::rename(from, to).is_ok() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(500));
        }
        fs::rename(from, to)
    }

    #[expect(clippy::unnecessary_wraps, reason = "as on Unix")]
    pub(super) fn way(root: &Path) -> Result<PathBuf, String> {
        Ok(root.join("current"))
    }

    pub(super) fn switch(way: &Path, folder: &Path) -> io::Result<()> {
        let old = junction::get_target(way)?;
        fs::remove_dir(way)?; // the junction only
        junction::create(folder, way).inspect_err(|_| {
            let _ = fs::remove_dir(way);
            let _ = junction::create(old, way);
        })
    }

    /// Windows lets nobody write to a program while it runs.
    pub(super) fn is_running(folder: &Path) -> bool {
        fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                let path = entry.path();
                if path.is_dir() {
                    return is_running(&path);
                }
                let is_program = path
                    .extension()
                    .is_some_and(|ending| ending.eq_ignore_ascii_case("exe"));
                let mut options = OpenOptions::new();
                is_program && options.write(true).share_mode(0).open(&path).is_err()
            })
    }
}
