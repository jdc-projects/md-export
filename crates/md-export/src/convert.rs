use std::{
    collections::HashSet,
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use jiff::Timestamp;
use md_export_core::{Config, Directory, Drawn, Error, Warning, convert, page_name, page_names};
use tempfile::{NamedTempFile, TempPath};
use tracing::warn;

use crate::{
    Failure,
    config::{Source, Variables, shown},
    outputs::{check_outputs, write_all},
    progress::{At, Progress},
    report::{Made, Outputs, Report},
    watch::{self, Noted},
};

/// Of a page's number, so up to a million pages.
const MOST_DIGITS: usize = 6;

/// Converts one document
#[derive(clap::Args)]
pub(crate) struct Args {
    /// Markdown file, or `-` for stdin
    input: PathBuf,

    /// Where to write, or `-` for stdout; beside the input by default
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Output format; by default from the output's extension
    #[arg(long)]
    format: Option<String>,

    /// How it looks: the name of a design, or the directory of one. Replaces that in the config
    #[arg(long, value_name = "NAME")]
    design: Option<String>,

    #[command(flatten)]
    pub(crate) variables: Variables,

    /// Directory that images may come from; the document's own by default
    #[arg(long, value_name = "DIRECTORY")]
    image_root: Option<PathBuf>,

    /// Fail if there is any warning
    #[arg(long)]
    strict: bool,

    /// Convert again whenever the document, or anything that it uses, changes, until Ctrl-C
    #[arg(long)]
    watch: bool,
}

pub(crate) fn run(args: &Args, config: Option<&Path>) -> Result<(), Failure> {
    if !args.watch {
        return convert_once(args, config);
    }
    if is_dash(&args.input) || args.output.as_deref().is_some_and(is_dash) {
        return Err(Failure::Usage(
            "--watch needs files, not stdin or stdout".into(),
        ));
    }
    // What a pipe has can be read only once. A file may still come.
    if args.input.exists() && !args.input.is_file() {
        let message = format!(
            "--watch needs a file, which {} is not",
            args.input.display()
        );
        return Err(Failure::Usage(message));
    }
    watch::run(|| {
        // Also if something else fails before it is read. The folder may still have to be made.
        watch::note(&args.input);
        if let Some(folder) = args.output.as_deref().and_then(Path::parent) {
            watch::note(folder);
        }
        convert_once(args, config)
    })
}

fn convert_once(args: &Args, config: Option<&Path>) -> Result<(), Failure> {
    let from_stdin = is_dash(&args.input);
    let name = if from_stdin {
        "stdin".into()
    } else {
        args.input.display().to_string()
    };
    let document = |cause: &dyn std::fmt::Display| Failure::Document(format!("{name}: {cause}"));

    let mut report = Report::new();
    let mut config = Source::find(config)?.with_variables(&args.variables.set);
    let design = args.design.as_deref().map(serde_json::Value::from);
    let settings = config.read_to_convert(design.as_ref())?;
    let format = format(args, &settings)?;
    let output = match &args.output {
        Some(path) => path.clone(),
        None if from_stdin => "-".into(),
        None => args.input.with_extension(&format),
    };
    if !from_stdin && !is_dash(&output) && is_same(&output, &args.input) {
        return Err(Failure::Usage(format!("{name} would overwrite itself")));
    }
    let date = creation_date()?;

    let base = match args.input.parent() {
        Some(parent) if !from_stdin && parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    let markdown = read(&args.input).map_err(|error| document(&error))?;
    let files = files(args.image_root.as_deref(), base)?;

    let progress = Progress::start(None);
    let at = At::file(&shown(Path::new(&name)));
    let converted = convert(&markdown, &format, date, &files, &settings);
    drop((at, progress));
    let converted = converted.map_err(|error| failed(&name, &error, &config))?;
    warn_of(&name, &converted.warnings);
    if args.strict && !converted.warnings.is_empty() {
        return Err(document(&"has warnings, which --strict does not allow"));
    }
    if is_dash(&output) {
        return match converted.data {
            Drawn::File(file) => write(&output, &file)
                .map_err(|error| Failure::Document(format!("{}: {error}", output.display()))),
            Drawn::Pages(_) => Err(Failure::Usage(format!(
                "{name}: stdout cannot take a file for each page: use --output"
            ))),
        };
    }
    let input = args.input.canonicalize().ok().filter(|_| !from_stdin);
    let (outputs, more) = write_drawn(&output, &converted.data, input)?;
    report.add(Made {
        name: String::new(),
        first: name.into(),
        files: 1,
        outputs,
        warnings: converted.warnings.len() + more,
    });
    report.say(1, 1);
    Ok(())
}

/// What the document can use.
fn files(root: Option<&Path>, base: &Path) -> Result<Noted, Failure> {
    let root = root.unwrap_or(base);
    watch::note(root);
    let files = Directory::new(root, base).map(Noted);
    files.map_err(|error| Failure::Usage(format!("image root {}: {error}", root.display())))
}

/// Where it is now, and how many warnings there were.
fn write_drawn(
    output: &Path,
    drawn: &Drawn,
    input: Option<PathBuf>,
) -> Result<(Outputs, usize), Failure> {
    let (files, warnings) = match drawn {
        Drawn::File(file) => {
            write(output, file)
                .map_err(|error| Failure::Document(format!("{}: {error}", output.display())))?;
            (vec![output.into()], 0)
        }
        Drawn::Pages(pages) => write_pages(output, pages, &input.into_iter().collect())?,
    };
    let folder = output.parent().unwrap_or(Path::new(""));
    Ok((Outputs::of(&files, folder), warnings))
}

fn write_pages(
    output: &Path,
    pages: &[Vec<u8>],
    inputs: &HashSet<PathBuf>,
) -> Result<(Vec<PathBuf>, usize), Failure> {
    let folder = if output.is_dir() {
        Err(io::ErrorKind::IsADirectory.into())
    } else {
        folder_of(output)
    };
    if let Err(error) = folder {
        return Err(Failure::Document(format!("{}: {error}", output.display())));
    }
    let outputs = page_names(output, pages.len());
    check_outputs(inputs, &HashSet::new(), &outputs).map_err(Failure::Usage)?;
    write_all(&outputs, pages)?;
    let is_ours = |other: &Path| outputs.iter().any(|name| name == other);
    let warnings = usize::from(warn_of_others(output, pages.len(), is_ours));
    Ok((outputs, warnings))
}

/// Says if there is a page that an earlier, longer version may have left, as it could be anything else too.
pub(crate) fn warn_of_others(output: &Path, count: usize, is_ours: impl Fn(&Path) -> bool) -> bool {
    let other = (1..=MOST_DIGITS)
        .flat_map(|digits| [1, count + 1].map(|page| page_name(output, page, digits)))
        .find(|name| name.exists() && !is_ours(name));
    if let Some(other) = &other {
        warn!(
            "{} was already there, and is not a page of this document: delete it if an earlier version left it",
            other.display()
        );
    }
    other.is_some()
}

/// Why the document `name` could not be converted.
pub(crate) fn failed(name: &str, error: &Error, config: &Source) -> Failure {
    match error {
        Error::Plugin { .. } => Failure::Plugin(format!("{name}: {error}")),
        Error::Config { .. } => config.failure(error),
        _ => Failure::Document(format!("{name}: {error}")),
    }
}

pub(crate) fn warn_of(name: &str, warnings: &[Warning]) {
    for warning in warnings {
        warn!("{name}: {warning}");
    }
}

/// Whether both lead to one file, however they are written.
fn is_same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

pub(crate) fn is_dash(path: &Path) -> bool {
    path == Path::new("-")
}

fn format(args: &Args, config: &Config) -> Result<String, Failure> {
    if let Some(format) = &args.format {
        let known = config.format(format).map_err(Failure::Usage)?;
        return Ok(known.into());
    }
    let extension = args.output.as_ref().and_then(|path| path.extension());
    if let Some(extension) = extension {
        let extension = extension.to_string_lossy();
        let known = config.format(&extension).map_err(|_| {
            Failure::Usage(format!(
                "cannot write .{extension}; use --format, or an extension such as .pdf"
            ))
        })?;
        return Ok(known.into());
    }
    let format = config.default_format();
    let format = format.ok_or_else(|| Failure::Usage("no plugin writes any format".into()))?;
    Ok(format.into())
}

pub(crate) fn creation_date() -> Result<Timestamp, Failure> {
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

pub(crate) fn read(input: &Path) -> io::Result<String> {
    let mut data = vec![];
    if is_dash(input) {
        io::stdin().read_to_end(&mut data)?;
    } else {
        watch::note(input);
        data = fs::read(input)?;
    }
    String::from_utf8(data).map_err(|_| {
        let message = "not text in UTF-8; save it with that encoding";
        io::Error::new(io::ErrorKind::InvalidData, message)
    })
}

/// Where `output` goes, which must be there already.
fn folder_of(output: &Path) -> io::Result<&Path> {
    let folder = output.parent().filter(|folder| *folder != Path::new(""));
    let folder = folder.unwrap_or(Path::new("."));
    if folder.is_dir() {
        return Ok(folder);
    }
    let message = format!("there is no directory {}", folder.display());
    Err(io::Error::new(io::ErrorKind::NotFound, message))
}

pub(crate) fn write(output: &Path, data: &[u8]) -> io::Result<()> {
    if is_dash(output) {
        let mut stdout = io::stdout().lock();
        stdout.write_all(data)?;
        return stdout.flush();
    }
    Written::new(output, data)?.finish()
}

/// An output that has yet to replace what was there, so that a full disk does not cost the previous version.
pub(crate) enum Written<'a> {
    Beside(TempPath, PathBuf),
    /// What cannot be replaced, such as a pipe.
    Device(PathBuf, &'a [u8]),
}

impl<'a> Written<'a> {
    pub(crate) fn new(output: &Path, data: &'a [u8]) -> io::Result<Self> {
        let output = output.canonicalize().unwrap_or_else(|_| output.into());
        let existing = fs::metadata(&output).ok();
        match &existing {
            Some(existing) if existing.is_dir() => return Err(io::ErrorKind::IsADirectory.into()),
            Some(existing) if !existing.is_file() => return Ok(Self::Device(output, data)),
            _ => {}
        }
        let mut file = new_file(folder_of(&output)?)?;
        file.write_all(data)?;
        if let Some(existing) = existing {
            file.as_file().set_permissions(existing.permissions())?;
        }
        // Closed, as a job may have more of them than may be open at once.
        Ok(Self::Beside(file.into_temp_path(), output))
    }

    /// What it would replace, kept under another name.
    pub(crate) fn earlier(&self) -> io::Result<Option<Earlier>> {
        let Self::Beside(new, output) = self else {
            return Ok(None);
        };
        let folder = new.parent().unwrap_or(Path::new("."));
        let keep = |path: &Path| {
            // Not every file system has links. A copy must not be locked as the file may be, as `fs::copy` makes it.
            fs::hard_link(output, path)
                .or_else(|_| {
                    io::copy(
                        &mut fs::File::open(output)?,
                        &mut fs::File::create_new(path)?,
                    )?;
                    fs::set_permissions(path, fs::metadata(output)?.permissions())
                })
                .inspect_err(|_| drop(fs::remove_file(path)))
        };
        let kept = output.exists().then(|| {
            let kept = tempfile::Builder::new().make_in(folder, keep);
            kept.map(NamedTempFile::into_temp_path)
        });
        Ok(Some(Earlier {
            output: output.clone(),
            kept: kept.transpose()?,
        }))
    }

    pub(crate) fn finish(self) -> io::Result<()> {
        match self {
            Self::Beside(file, output) => {
                file.persist(&output)?;
                watch::note_written(&output);
            }
            Self::Device(output, data) => fs::write(output, data)?,
        }
        Ok(())
    }
}

/// What was in the place of an output.
pub(crate) struct Earlier {
    output: PathBuf,
    kept: Option<TempPath>,
}

impl Earlier {
    pub(crate) fn restore(self) {
        let output = self.output.display();
        match self.kept.map(|kept| kept.persist(&self.output)) {
            Some(Err(failed)) => {
                let error = failed.error;
                let kept = failed.path.keep();
                let kept = kept.unwrap_or_else(|failed| failed.path.to_path_buf());
                warn!(
                    "{output}: {error}; its earlier version is {}",
                    kept.display()
                );
            }
            Some(Ok(())) => watch::note_written(&self.output),
            None => drop(fs::remove_file(&self.output)),
        }
    }
}

#[cfg(unix)]
pub(crate) fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;

    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666)) // less the user's umask
        .tempfile_in(folder)
}

#[cfg(not(unix))]
pub(crate) fn new_file(folder: &Path) -> io::Result<NamedTempFile> {
    NamedTempFile::new_in(folder)
}
