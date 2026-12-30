//! Work on several documents at the same time.

use std::{
    env,
    sync::{
        Condvar, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Sender},
    },
    thread,
};

use tracing::Span;

/// How many bytes of Markdown a processor has to itself, as long documents need memory that computers do not have for one on
/// each processor.
const SHARE: u64 = 100_000;
/// More would hardly be faster, and need more open files than some systems allow.
const MOST: usize = 16;
/// A number of processors to go by, for tests.
const AT_ONCE: &str = "MD_EXPORT_AT_ONCE";

/// Those that this program may keep busy, whatever it does with them.
pub(crate) struct Processors {
    all: usize,
    free: Mutex<usize>,
    changed: Condvar,
}

impl Processors {
    pub(crate) fn new() -> Self {
        let wanted = env::var(AT_ONCE).ok().and_then(|count| count.parse().ok());
        let all = wanted.unwrap_or_else(|| thread::available_parallelism().map_or(1, usize::from));
        let all = all.clamp(1, MOST);
        Self {
            all,
            free: Mutex::new(all),
            changed: Condvar::new(),
        }
    }

    /// Waits until as many are free as a document of this size needs, and keeps them until the result is dropped.
    fn take(&self, size: u64) -> Taken<'_> {
        let share = usize::try_from(size / SHARE).unwrap_or(usize::MAX);
        let count = share.saturating_add(1).min(self.all);
        let free = lock(&self.free);
        let free = self.changed.wait_while(free, |free| *free < count);
        *free.unwrap_or_else(PoisonError::into_inner) -= count;
        Taken {
            processors: self,
            count,
        }
    }

    /// Does `work` for documents of these sizes, starting in their order, as many at a time as suit the computer. `take` gets the
    /// results in that order too.
    pub(crate) fn each<T: Send>(
        &self,
        sizes: &[u64],
        work: impl Fn(usize) -> T + Sync,
        mut take: impl FnMut(T),
    ) {
        let waiting = Mutex::new(sizes.iter().enumerate());
        let next = || {
            // Held while it waits, so that they start in order.
            let mut waiting = lock(&waiting);
            let (index, size) = waiting.next()?;
            Some((index, self.take(*size)))
        };
        let run = |sender: &Sender<(usize, T)>| {
            while let Some((index, taken)) = next() {
                let result = work(index);
                drop(taken);
                // Nobody takes it only if that has failed, which ends it all.
                let _ = sender.send((index, result));
            }
        };
        let (sender, done) = mpsc::channel();
        let span = Span::current();
        thread::scope(|scope| {
            for _ in 0..self.all.min(sizes.len()) {
                let sender = sender.clone();
                let (run, span) = (&run, &span);
                scope.spawn(move || span.in_scope(|| run(&sender)));
            }
            drop(sender);
            let mut early: Vec<Option<T>> = sizes.iter().map(|_| None).collect();
            let mut next = 0;
            for (index, result) in done {
                early[index] = Some(result);
                let ready = early[next..].iter_mut().map_while(Option::take);
                next += ready.map(&mut take).count();
            }
        });
    }
}

struct Taken<'a> {
    processors: &'a Processors,
    count: usize,
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        *lock(&self.processors.free) += self.count;
        self.processors.changed.notify_all();
    }
}

pub(crate) fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}
