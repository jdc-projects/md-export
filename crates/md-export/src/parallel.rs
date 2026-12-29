//! Work on several documents at the same time.

use std::{
    ops::ControlFlow,
    sync::{Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
};

use tracing::Span;

/// How many bytes of Markdown a processor has to itself, as long documents need memory that computers do not have for one on
/// each processor.
const SHARE: u64 = 100_000;
/// More would hardly be faster, and need more open files than some systems allow.
const MOST: usize = 16;

/// What is still to do, and how many processors are free for it.
struct Queue<'a> {
    state: Mutex<State>,
    changed: Condvar,
    processors: usize,
    /// The bytes of each document.
    sizes: &'a [u64],
}

struct State {
    next: usize,
    free: usize,
}

impl Queue<'_> {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until there is room for the next document. Gives its number, and what holds that room.
    fn next(&self) -> Option<(usize, Room<'_>)> {
        let mut state = self.lock();
        loop {
            let index = state.next;
            let size = self.sizes.get(index)?;
            let share = usize::try_from(size / SHARE).unwrap_or(usize::MAX);
            let needed = share.saturating_add(1).min(self.processors);
            if state.free >= needed {
                state.free -= needed;
                state.next += 1;
                let room = Room {
                    queue: self,
                    processors: needed,
                };
                return Some((index, room));
            }
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Does work until none is left, or nobody wants it any more.
    fn work<T>(&self, work: impl Fn(usize) -> T, done: &mpsc::Sender<(usize, T)>) {
        while let Some((index, room)) = self.next() {
            let result = work(index);
            drop(room);
            if done.send((index, result)).is_err() {
                break;
            }
        }
    }

    fn stop(&self) {
        self.lock().next = self.sizes.len();
        self.changed.notify_all();
    }
}

struct Room<'a> {
    queue: &'a Queue<'a>,
    processors: usize,
}

impl Drop for Room<'_> {
    fn drop(&mut self) {
        self.queue.lock().free += self.processors;
        self.queue.changed.notify_all();
    }
}

/// Does `work` for documents of these sizes, as many at a time as suit the computer. `take` gets the results in the order of the
/// documents, and can end it all.
pub(crate) fn each<T: Send>(
    sizes: &[u64],
    work: impl Fn(usize) -> T + Sync,
    mut take: impl FnMut(T) -> ControlFlow<()>,
) {
    let processors = thread::available_parallelism().map_or(1, usize::from);
    let processors = processors.min(MOST);
    let queue = Queue {
        state: Mutex::new(State {
            next: 0,
            free: processors,
        }),
        changed: Condvar::new(),
        processors,
        sizes,
    };
    let (sender, done) = mpsc::channel();
    let span = Span::current();
    thread::scope(|scope| {
        for _ in 0..processors.min(sizes.len()) {
            let sender = sender.clone();
            let (queue, span, work) = (&queue, &span, &work);
            scope.spawn(move || span.in_scope(|| queue.work(work, &sender)));
        }
        drop(sender);
        let mut early: Vec<Option<T>> = sizes.iter().map(|_| None).collect();
        let mut next = 0;
        let ended = done.into_iter().try_for_each(|(index, result)| {
            early[index] = Some(result);
            while let Some(result) = early.get_mut(next).and_then(Option::take) {
                next += 1;
                take(result)?;
            }
            ControlFlow::Continue(())
        });
        if ended.is_break() {
            queue.stop();
        }
    });
}
