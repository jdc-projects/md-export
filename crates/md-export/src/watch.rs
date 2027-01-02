//! Converts again whenever something changes that the last conversion looked at.
//!
//! It asks the file system for the time and size of each, a few times a second. Being told of changes instead would not work
//! on every disk, such as one of another computer, or a folder that a container shares.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant, SystemTime},
};

use md_export_core::{Directory, Error, FileError, Files, Job, JobDocument};
use tracing::error;

use crate::{Failure, report, upgrade::newer};

/// Between looks, so that it seems to happen at once.
const PAUSE: Duration = Duration::from_millis(250);
/// How many times longer it waits than it looks, so that many files do not keep a processor busy.
const IDLE: u32 = 50;
/// The longest that this makes it wait.
const LONGEST: Duration = Duration::from_secs(3);
/// Many programs save a file in several steps.
const SETTLED: Duration = Duration::from_millis(100);
/// A file that never stops changing must not hold up all others.
const NEVER_SETTLED: Duration = Duration::from_secs(2);

/// What a change to a file changes, if it is there. Of a folder only that it is, as outputs may go there.
type Stamp = Option<(SystemTime, u64, [u64; 2])>;

/// What the running conversion has looked at, and how that was just before.
#[derive(Default)]
struct Seen {
    files: HashMap<PathBuf, Stamp>,
    /// What it wrote itself, by real path, and how that was right after.
    written: HashMap<PathBuf, Stamp>,
    /// The documents of each job, by its name.
    jobs: HashMap<String, (Job, PathBuf, Vec<PathBuf>)>,
}

/// Nothing if nobody waits for changes.
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn seen() -> MutexGuard<'static, Option<Seen>> {
    SEEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Must come before the file is read, or a change right after that would be missed. If it is read again, the first time counts,
/// as another document may have what was there then.
pub(crate) fn note(path: &Path) {
    if let Some(seen) = &mut *seen() {
        let files = &mut seen.files;
        files.entry(path.into()).or_insert_with(|| stamp(path));
    }
}

/// Must come after an output is there, as that is no reason to convert again.
pub(crate) fn note_written(path: &Path) {
    if let Some(seen) = &mut *seen()
        && let Ok(real) = path.canonicalize()
    {
        seen.written.insert(real, stamp(path));
    }
}

/// The documents that a job has now, which start in `base`.
pub(crate) fn note_job(job: &Job, base: &Path, documents: &Result<Vec<JobDocument>, Error>) {
    if let Some(seen) = &mut *seen() {
        let known = (job.clone(), base.into(), paths(documents));
        seen.jobs.insert(job.name.clone(), known);
    }
}

fn stamp(path: &Path) -> Stamp {
    let file = fs::metadata(path).ok()?;
    if file.is_dir() {
        return Some((SystemTime::UNIX_EPOCH, 0, [0; 2]));
    }
    #[cfg(unix)]
    let identity = identity(&file);
    #[cfg(not(unix))]
    let identity = [0; 2];
    Some((file.modified().ok()?, file.len(), identity))
}

/// Which file it is, and who may read it.
#[cfg(unix)]
fn identity(file: &fs::Metadata) -> [u64; 2] {
    use std::os::unix::fs::MetadataExt;
    [file.ino(), file.mode().into()]
}

/// Converts, and again after each change, until somebody stops it.
pub(crate) fn run(convert: impl Fn() -> Result<(), Failure>) -> ! {
    let mut is_first = true;
    let mut before = Seen::default();
    loop {
        *seen() = Some(Seen::default());
        let result = convert();
        let mut now = seen().take().unwrap_or_default();
        if let Err(failure) = result {
            error!("{}", failure.message());
            now.add(before);
        }
        now.leave_out_written();
        newer::say(); // which the first may have been too early for
        if is_first {
            report::say_waiting();
            is_first = false;
        }
        now.wait();
        before = now;
    }
}

impl Seen {
    /// Adds what was looked at before a failure, which may come too early to look at everything.
    fn add(&mut self, before: Self) {
        for path in before.files.into_keys() {
            self.files
                .entry(path)
                .or_insert_with_key(|path| stamp(path));
        }
        for (name, job) in before.jobs {
            self.jobs.entry(name).or_insert_with(|| {
                let (job, base, _) = job;
                let documents = paths(&job.find(&base));
                (job, base, documents)
            });
        }
    }

    fn leave_out_written(&mut self) {
        if self.written.is_empty() {
            return;
        }
        for (path, known) in &mut self.files {
            let real = path.canonicalize().ok();
            if let Some(own) = real.and_then(|real| self.written.get(&real)) {
                *known = *own;
            }
        }
    }

    /// Looks at the files more often than for new ones, as that can take much longer.
    fn wait(&self) {
        let (mut next_files, mut next_jobs) = (Instant::now(), Instant::now());
        loop {
            if next_files <= Instant::now() && next_look(&mut next_files, || self.has_changed()) {
                break;
            }
            if next_jobs <= Instant::now() && next_look(&mut next_jobs, || self.has_others()) {
                break;
            }
            thread::sleep(
                next_files
                    .min(next_jobs)
                    .saturating_duration_since(Instant::now()),
            );
        }
        let start = Instant::now();
        let mut last = self.stamps();
        while start.elapsed() < NEVER_SETTLED {
            thread::sleep(SETTLED);
            let now = self.stamps();
            if now == last {
                return;
            }
            last = now;
        }
    }

    fn has_changed(&self) -> bool {
        self.files.iter().any(|(path, known)| stamp(path) != *known)
    }

    /// Whether a job has other documents now.
    fn has_others(&self) -> bool {
        let mut jobs = self.jobs.values();
        jobs.any(|(job, base, known)| paths(&job.find(base)) != *known)
    }

    fn stamps(&self) -> Vec<Stamp> {
        self.files.keys().map(|path| stamp(path)).collect()
    }
}

/// Looks, and sets when to do so `next`.
fn next_look(next: &mut Instant, look: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    let found = look();
    *next = Instant::now() + (start.elapsed() * IDLE).clamp(PAUSE, LONGEST);
    found
}

/// Where the documents of a job are. None if they cannot be found.
pub(crate) fn paths(documents: &Result<Vec<JobDocument>, Error>) -> Vec<PathBuf> {
    let documents = documents.iter().flatten();
    documents.map(|document| document.path.clone()).collect()
}

/// The files of a document, each of which is noted.
pub(crate) struct Noted(pub(crate) Directory);

impl Files for Noted {
    fn read(&self, path: &str) -> Result<Vec<u8>, FileError> {
        if let Some(place) = self.0.place(path) {
            note(&place);
        }
        self.0.read(path)
    }
}
