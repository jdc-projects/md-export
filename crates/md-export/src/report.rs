//! Says what was converted, where it is and how long it took.

use std::{
    env,
    io::Write,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Instant,
};

use tracing::info;

use crate::{config::shown, progress::Above};

/// What its messages are called in the logs, where they are not warnings.
pub(crate) const TARGET: &str = "md_export::converted";

#[derive(Clone, Copy)]
pub(crate) enum Style {
    Text,
    Json,
}

static STYLE: OnceLock<Style> = OnceLock::new();

/// Lets it be said, which would only disturb a script.
pub(crate) fn allow(style: Style) {
    let _ = STYLE.set(style);
}

/// Whether somebody reads what it says as it runs.
pub(crate) fn is_for_people() -> bool {
    matches!(STYLE.get(), Some(Style::Text))
}

/// Says that `--watch` goes on.
pub(crate) fn say_waiting() {
    if let Some(Style::Text) = STYLE.get() {
        let _ = Above.write_all(b"Waiting for changes; Ctrl-C ends it\n");
    }
}

/// What a job, or `convert`, made.
pub(crate) struct Made {
    /// The job, or nothing.
    pub(crate) name: String,
    /// Its first document.
    pub(crate) first: PathBuf,
    /// Of how many documents.
    pub(crate) files: usize,
    pub(crate) outputs: Outputs,
    pub(crate) warnings: usize,
}

pub(crate) enum Outputs {
    File(PathBuf),
    Folder(PathBuf),
}

impl Outputs {
    /// Of these files, which `folder` has if there are several.
    pub(crate) fn of(files: &[PathBuf], folder: &Path) -> Self {
        match files {
            [file] => Self::File(file.clone()),
            _ => Self::Folder(folder.into()),
        }
    }

    fn folder(&self) -> &Path {
        match self {
            Self::File(file) => file.parent().unwrap_or(Path::new("")),
            Self::Folder(folder) => folder,
        }
    }

    fn place(&self) -> String {
        match self {
            Self::File(file) => format!("to {}", from_here(file)),
            Self::Folder(folder) => format!("in {}", as_folder(folder)),
        }
    }
}

fn from_here(path: &Path) -> String {
    let here = env::current_dir().unwrap_or_default();
    let path = path.strip_prefix(here).unwrap_or(path);
    shown(path.strip_prefix(".").unwrap_or(path))
}

fn as_folder(folder: &Path) -> String {
    let folder = from_here(folder);
    if folder.is_empty() {
        "this folder".into()
    } else if folder.ends_with(std::path::is_separator) {
        folder
    } else {
        format!("{folder}{}", std::path::MAIN_SEPARATOR)
    }
}

pub(crate) struct Report {
    since: Instant,
    made: Vec<Made>,
}

impl Report {
    /// Of work that starts now.
    pub(crate) fn new() -> Self {
        Self {
            since: Instant::now(),
            made: vec![],
        }
    }

    pub(crate) fn add(&mut self, made: Made) {
        self.made.push(made);
    }

    /// Says it, unless nothing was made. There were `files` documents in `jobs` jobs, some of which may have failed.
    pub(crate) fn say(&self, files: usize, jobs: usize) {
        let Some(style) = STYLE.get().filter(|_| !self.made.is_empty()) else {
            return;
        };
        let seconds = self.since.elapsed().as_secs_f64();
        let text = self.text(files, jobs, seconds);
        match style {
            Style::Text => {
                let _ = Above.write_all(format!("{text}\n").as_bytes());
            }
            Style::Json => info!(
                target: TARGET,
                files = self.files(),
                jobs = self.made.len(),
                seconds,
                warnings = self.warnings(),
                "{text}"
            ),
        }
    }

    fn files(&self) -> usize {
        self.made.iter().map(|made| made.files).sum()
    }

    fn warnings(&self) -> usize {
        self.made.iter().map(|made| made.warnings).sum()
    }

    fn text(&self, files: usize, jobs: usize, seconds: f64) -> String {
        let of = |some: usize, all: usize, what: &str| {
            let of = if some == all {
                String::new()
            } else {
                format!(" of {all}")
            };
            let s = if all == 1 { "" } else { "s" };
            format!("{some}{of} {what}{s}")
        };
        let time = format!("in {:.1} s", seconds.max(0.1));
        let warnings = match self.warnings() {
            0 => String::new(),
            1 => ", with 1 warning".into(),
            count => format!(", with {count} warnings"),
        };
        if let ([made], 1) = (&self.made[..], jobs) {
            let what = if made.files == 1 {
                from_here(&made.first)
            } else {
                format!("{} files", made.files)
            };
            return match &made.outputs {
                Outputs::File(_) => {
                    format!("Converted {what} {} {time}{warnings}", made.outputs.place())
                }
                Outputs::Folder(_) => {
                    format!(
                        "Converted {what} {time}, {}{warnings}",
                        made.outputs.place()
                    )
                }
            };
        }
        let all = format!(
            "Converted {} in {} {time}",
            of(self.files(), files, "file"),
            of(self.made.len(), jobs, "job")
        );
        let mut folders = self.made.iter().map(|made| made.outputs.folder());
        let first = folders.next().unwrap_or(Path::new(""));
        if folders.all(|folder| folder == first) {
            return format!("{all}, in {}{warnings}", as_folder(first));
        }
        let lines = self.made.iter().map(|made| {
            let files = if made.files == 1 { "file" } else { "files" };
            format!(
                "  {}: {} {files} {}\n",
                made.name,
                made.files,
                made.outputs.place()
            )
        });
        format!("{}{all}{warnings}", lines.collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(name: &str, files: usize, outputs: Outputs, warnings: usize) -> Made {
        Made {
            name: name.into(),
            first: "a.md".into(),
            files,
            outputs,
            warnings,
        }
    }

    fn text(made: Vec<Made>, files: usize, jobs: usize) -> String {
        let since = Instant::now();
        let text = Report { since, made }.text(files, jobs, 3.92);
        text.replace(std::path::MAIN_SEPARATOR, "/")
    }

    #[test]
    fn it_says_where_everything_is() {
        let file = |path: &str| Outputs::File(path.into());
        let folder = |path: &str| Outputs::Folder(path.into());
        let cases = [
            (
                vec![made("a.md", 1, file("a.pdf"), 0)],
                (1, 1),
                "Converted a.md to a.pdf in 3.9 s",
            ),
            (
                vec![made("a.md", 1, folder(""), 1)],
                (1, 1),
                "Converted a.md in 3.9 s, in this folder, with 1 warning",
            ),
            (
                vec![made("book", 5, file("out/book.pdf"), 2)],
                (5, 1),
                "Converted 5 files to out/book.pdf in 3.9 s, with 2 warnings",
            ),
            (
                vec![
                    made("a", 3, folder("out"), 0),
                    made("b", 2, file("out/b.pdf"), 0),
                ],
                (5, 2),
                "Converted 5 files in 2 jobs in 3.9 s, in out/",
            ),
            (
                vec![made("a", 1, file("a.pdf"), 0)],
                (1, 2),
                "Converted 1 file in 1 of 2 jobs in 3.9 s, in this folder",
            ),
            (
                vec![
                    made("a", 3, folder("out"), 1),
                    made("b", 1, file("b.pdf"), 1),
                ],
                (9, 3),
                "  a: 3 files in out/\n  b: 1 file to b.pdf\nConverted 4 of 9 files in 2 of 3 jobs in 3.9 s, with 2 warnings",
            ),
        ];
        for (made, (files, jobs), expected) in cases {
            assert_eq!(text(made, files, jobs), expected);
        }
    }
}
