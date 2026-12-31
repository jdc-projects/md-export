//! Says in a terminal that there is a newer version. It is only information: nothing fails because of it, and only one run a
//! day asks, which waits no longer than a moment for the answer.

use std::{
    env, fs,
    io::{IsTerminal, Read, Write, stdout},
    path::{Path, PathBuf},
    sync::{
        Mutex, Once, PoisonError,
        mpsc::{Receiver, channel},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use md_export_install::{Answer, first_answer};
use semver::Version;
use serde::{Deserialize, Serialize};

use super::{Install, Releases, SUMS, newest};
use crate::{
    config::{Source, cache_folder, program_folder},
    convert::write,
    progress::Above,
    report::is_for_people,
};

const OFF: &str = "MD_EXPORT_NO_UPGRADE_CHECK";
const FILE: &str = "newest-version.json";
/// More than it ever needs.
const LARGEST: u64 = 1 << 10;
const DAY: u64 = 24 * 60 * 60;
/// Package managers get a version some minutes after its release.
const HOUR: u64 = 60 * 60;
/// In characters. No version of ours comes near.
const LONGEST: usize = 50;
/// How long a run waits for the answer, from when it asked. Most take a fifth of it.
const PATIENCE: Duration = Duration::from_secs(1);

/// What this run will say at its end.
static LOOK: Mutex<Option<Look>> = Mutex::new(None);
static ONCE: Once = Once::new();

struct Look {
    install: Install,
    file: PathBuf,
    known: Known,
    asked: Option<Asked>,
}

struct Asked {
    since: Instant,
    answer: Receiver<Version>,
}

/// What the file holds, with times in seconds since 1970.
#[derive(Clone, Default, Deserialize, Serialize)]
struct Known {
    /// When it was last asked, answer or not.
    asked: u64,
    newest: Option<Version>,
    /// Since when that is known.
    since: u64,
}

/// Looks while the rest of the program works, unless `config`, which is in use, or another says not to.
pub(crate) fn look(config: &Source) {
    let is_set = |name| env::var_os(name).is_some_and(|value| !value.is_empty());
    let is_for_people = is_for_people() && stdout().is_terminal() && !is_set("CI");
    // With `--watch`, only the first time.
    ONCE.call_once(|| {
        if is_for_people && !is_set(OFF) && !config.forbids_upgrade_check() {
            *LOOK.lock().unwrap_or_else(PoisonError::into_inner) = Look::start();
        }
    });
}

/// Says it if there is one, once.
pub(crate) fn say() {
    let look = LOOK.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(text) = look.and_then(Look::end) {
        let _ = Above.write_all(text.as_bytes());
    }
}

impl Look {
    fn start() -> Option<Self> {
        let install = Install::of(&program_folder().ok()?);
        if matches!(install, Install::Image) {
            return None;
        }
        let file = cache_folder()?.join(FILE);
        let mut known = Known::read(&file)?;
        let mut asked = None;
        // A time that is still to come is that of a wrong clock.
        if !is_past(known.asked, 0) || is_past(known.asked, DAY) {
            known.asked = now();
            // First, so that a run that is stopped counts, and none asks where nothing can be kept.
            known.save(&file)?;
            asked = Some(ask()?);
        }
        Some(Self {
            install,
            file,
            known,
            asked,
        })
    }

    fn end(self) -> Option<String> {
        let mut known = self.known;
        if let Some(asked) = self.asked {
            let left = PATIENCE.saturating_sub(asked.since.elapsed());
            if let Ok(newest) = asked.answer.recv_timeout(left)
                && known.newest.as_ref() != Some(&newest)
                && newest.to_string().len() <= LONGEST
            {
                known.newest = Some(newest);
                known.since = now();
                known.save(&self.file);
            }
        }
        let is_there_yet = match self.install {
            Install::Script(_) | Install::Other => true,
            _ => !is_past(known.since, 0) || is_past(known.since, HOUR),
        };
        let current = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
        let newest = known.newest?;
        let is_newer = newest.cmp_precedence(&current).is_gt();
        (is_newer && is_there_yet).then(|| self.install.about(&newest, &current))
    }
}

impl Known {
    /// Nothing if it is there but no ordinary file, which could take for ever to read.
    fn read(file: &Path) -> Option<Self> {
        let mut text = vec![];
        if let Ok(about) = fs::metadata(file) {
            if !about.is_file() {
                return None;
            }
            let file = fs::File::open(file).ok()?;
            file.take(LARGEST).read_to_end(&mut text).ok()?;
        }
        Some(serde_json::from_slice(&text).unwrap_or_default())
    }

    fn save(&self, file: &Path) -> Option<()> {
        fs::create_dir_all(file.parent()?).ok()?;
        write(file, &serde_json::to_vec(self).ok()?).ok()
    }
}

fn ask() -> Option<Asked> {
    let address = Releases::find().ok()?.address(SUMS);
    let (sender, answer) = channel();
    // It ends with the program at the latest.
    thread::spawn(move || {
        let version = match first_answer(&address).ok()? {
            // GitHub says where the file of the newest release is, which has the version in it.
            Answer::Elsewhere(place) => {
                let (_, rest) = place.split_once("/download/v")?;
                Version::parse(rest.split('/').next()?).ok()?
            }
            Answer::Found(sums) => newest(&String::from_utf8_lossy(&sums)).ok()?,
        };
        sender.send(version).ok()
    });
    Some(Asked {
        since: Instant::now(),
        answer,
    })
}

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

/// Whether that time is at least so many seconds ago.
fn is_past(time: u64, seconds: u64) -> bool {
    now().checked_sub(time).is_some_and(|ago| ago >= seconds)
}
