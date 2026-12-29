//! Shows how far a conversion is, in the last line of the terminal, while it works.

use std::{
    io::{self, Write, stderr},
    sync::{Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

/// Shorter work shows nothing.
const SHORT: Duration = Duration::from_millis(500);
const PAUSE: Duration = Duration::from_millis(100);
const BAR: usize = 20;
/// Of a terminal that does not say how wide it is.
const USUAL: usize = 80;

/// What the terminal shows, which whoever else writes to it must hold.
struct Line {
    is_allowed: bool,
    /// What is in it.
    shown: String,
    work: Option<Work>,
}

struct Work {
    since: Instant,
    /// How many files there are, if there can be several.
    all: Option<usize>,
    done: usize,
    /// What it is at, and since when that is: the first has taken the longest.
    at: Vec<(usize, String)>,
    next: usize,
}

static LINE: Mutex<Line> = Mutex::new(Line {
    is_allowed: false,
    shown: String::new(),
    work: None,
});
/// Tells the thread that draws that there is nothing more to draw.
static ENDED: Condvar = Condvar::new();

fn line() -> MutexGuard<'static, Line> {
    LINE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Lets it be shown, which only suits a terminal.
pub(crate) fn allow() {
    line().is_allowed = true;
}

/// Shows progress until it is dropped.
pub(crate) struct Progress(());

impl Progress {
    /// `all` is how many files there are, if there can be several. If there is one already, it gets more to do.
    pub(crate) fn start(all: Option<usize>) -> Option<Self> {
        let mut line = line();
        if let Some(work) = &mut line.work {
            work.all = work.all.map(|before| before + all.unwrap_or(0));
            return None;
        }
        if !line.is_allowed {
            return None;
        }
        line.work = Some(Work {
            since: Instant::now(),
            all,
            done: 0,
            at: vec![],
            next: 0,
        });
        drop(line);
        thread::spawn(draw);
        Some(Self(()))
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        let mut line = line();
        line.erase();
        line.work = None;
        ENDED.notify_all();
    }
}

/// One of the things that are being done, until it is dropped.
pub(crate) struct At {
    number: Option<usize>,
    /// Whether it is a file, and so counts.
    counts: bool,
}

impl At {
    pub(crate) fn file(name: &str) -> Self {
        Self::new(name.into(), true)
    }

    pub(crate) fn other(what: String) -> Self {
        Self::new(what, false)
    }

    fn new(what: String, counts: bool) -> Self {
        let mut line = line();
        let number = line.work.as_mut().map(|work| {
            work.next += 1;
            work.at.push((work.next, what));
            work.next
        });
        Self { number, counts }
    }
}

impl Drop for At {
    fn drop(&mut self) {
        let mut line = line();
        let (Some(work), Some(own)) = (&mut line.work, self.number) else {
            return;
        };
        work.at.retain(|(number, _)| *number != own);
        work.done += usize::from(self.counts);
    }
}

/// Draws the line again and again, until there is no more work.
fn draw() {
    let mut line = line();
    let mut is_first = true;
    let mut wait = SHORT;
    loop {
        line = ENDED
            .wait_timeout(line, wait)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
        wait = PAUSE;
        let columns = columns();
        let Some(text) = line.work.as_ref().map(|work| work.text(columns)) else {
            return;
        };
        if is_first {
            erase_when_stopped();
            is_first = false;
        }
        line.show(&text);
    }
}

impl Line {
    fn show(&mut self, text: &str) {
        if text == self.shown {
            return;
        }
        // All of it, as nobody knows how wide exactly either of them is.
        let blank = " ".repeat(width(&self.shown));
        self.shown = text.into();
        let mut stderr = stderr().lock();
        let _ = write!(stderr, "\r{blank}\r{text}").and_then(|()| stderr.flush());
    }

    fn erase(&mut self) {
        if !self.shown.is_empty() {
            self.show("");
        }
    }
}

impl Work {
    fn text(&self, columns: usize) -> String {
        // Some terminals go on in the next line once the last column has something.
        let room = columns.saturating_sub(1);
        let at = self.at.first().map_or("", |(_, what)| what);
        let start = match self.all {
            Some(all) if all > 1 => {
                let done = self.done.min(all);
                let full = done * BAR / all;
                let bar = format!("{}{}", "█".repeat(full), "░".repeat(BAR - full));
                let long = format!("Converting  {bar}  {done} of {all}  ");
                let has_room = width(&long) + BAR <= room;
                if has_room {
                    long
                } else {
                    format!("Converting {done} of {all}  ")
                }
            }
            _ => format!("Converting for {} s  ", self.since.elapsed().as_secs()),
        };
        let start: String = start.chars().take(room).collect();
        let end = end_of(at, room - width(&start));
        start + &end
    }
}

/// How many columns the text takes at most, as many of what is not ASCII take two.
fn width(text: &str) -> usize {
    text.chars().map(column).sum()
}

fn column(character: char) -> usize {
    match character {
        '█' | '░' | '…' | '\0'..='\x7f' => 1,
        _ => 2,
    }
}

/// The text, or if it is too long, its end, which says more of a path.
fn end_of(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.into();
    }
    let mut used = 1;
    let fits = |character: &char| {
        used += column(*character);
        used <= room
    };
    let end: Vec<_> = text.chars().rev().take_while(fits).collect();
    if end.is_empty() {
        return String::new();
    }
    format!("…{}", end.into_iter().rev().collect::<String>())
}

#[cfg(unix)]
fn columns() -> usize {
    let size = rustix::termios::tcgetwinsize(stderr());
    let columns = size.map_or(0, |size| usize::from(size.ws_col));
    if columns == 0 { USUAL } else { columns }
}

#[cfg(not(unix))]
fn columns() -> usize {
    USUAL
}

/// Leaves the terminal as it was, also after Ctrl-C, unless whoever started this program had it ignore that.
fn erase_when_stopped() {
    let _ = ctrlc::try_set_handler(|| {
        let mut line = line();
        line.erase();
        stop();
    });
}

/// Ends as Ctrl-C does, which the shell must know.
#[cfg(unix)]
fn stop() {
    use signal_hook::{consts::SIGINT, low_level::emulate_default_handler};
    let _ = emulate_default_handler(SIGINT);
}

#[cfg(not(unix))]
fn stop() {
    const STATUS_CONTROL_C_EXIT: u32 = 0xC000_013A;
    std::process::exit(STATUS_CONTROL_C_EXIT.cast_signed());
}

/// Where warnings and errors go: above the line, which comes back after them.
pub(crate) struct Above;

impl Write for Above {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.write_all(data)?;
        Ok(data.len())
    }

    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        let mut line = line();
        line.erase();
        stderr().write_all(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        stderr().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(all: Option<usize>, done: usize, at: &str, columns: usize) -> String {
        let work = Work {
            since: Instant::now(),
            all,
            done,
            at: vec![(1, at.into()), (2, "later.md".into())],
            next: 2,
        };
        work.text(columns)
    }

    #[test]
    fn it_fits_the_terminal() {
        let full = "Converting  ██████████░░░░░░░░░░  7 of 14  handbook/baking.md";
        assert_eq!(text(Some(14), 7, "handbook/baking.md", 80), full);
        assert_eq!(text(None, 0, "a.md", 80), "Converting for 0 s  a.md");
        assert_eq!(text(Some(1), 0, "a.md", 80), "Converting for 0 s  a.md");
        assert_eq!(
            text(Some(14), 7, "handbook/baking.md", 40),
            "Converting 7 of 14  handbook/baking.md"
        );
        assert_eq!(
            text(Some(14), 7, "handbook/baking.md", 30),
            "Converting 7 of 14  …aking.md"
        );
        for columns in 1..90 {
            for name in [
                "handbook/bread and cakes/baking.md",
                "手册/烘焙面包和蛋糕的方法.md",
            ] {
                let text = text(Some(1400), 700, name, columns);
                assert!(width(&text) < columns, "{columns}: {text}");
            }
        }
    }
}
