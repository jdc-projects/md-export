use std::{
    fmt::Write,
    fs, io,
    path::{Path, PathBuf},
};

use md_export_core::{
    Directory, Drawn, NamedDesign, SettingsFormat, convert, is_design_path, page_names,
};
use serde_json::{Map, Value};

use crate::{
    Failure,
    config::{Source, designs_folder, shown, without_prefix},
    convert::{creation_date, failed, is_dash, warn_of, write},
    outputs::write_all,
    plugins::{plain, print},
};

/// Has something of all that a design changes.
const SAMPLE: &str = include_str!("sample.md");

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Lists every design with a name, where it is, and what can be changed in it
    List,
    /// Makes a design of your own to change, which starts as another looks
    New {
        /// What it is called, for one to use everywhere, or where to put it, such as ./acme
        name: String,
        /// The design it starts from
        #[arg(long, value_name = "NAME", default_value = "plain")]
        from: String,
    },
    /// Converts a sample document, to see what a design looks like
    Preview {
        /// Its name, or its directory
        name: String,
        /// Where to write; by default NAME-preview.pdf, or so, in the current directory
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Output format; by default from the output's extension, or else PDF
        #[arg(long)]
        format: Option<String>,
        /// Something to change in it, such as `primary=#0f4c5c`. Can be given more than once
        #[arg(long = "set", value_name = "OPTION=VALUE")]
        changes: Vec<String>,
    },
    /// Says what is wrong with a design, if anything
    Check {
        /// Its name, or its directory
        name: String,
    },
}

pub(crate) fn run(command: &Command, config: Option<&Path>) -> Result<(), Failure> {
    match command {
        Command::List => {
            let installed = Source::find(config)?.installed()?;
            let designs = installed.designs().map_err(Failure::Usage)?;
            print(&list(&designs))
        }
        Command::New { name, from } => start(name, from, config),
        Command::Preview {
            name,
            output,
            format,
            changes,
        } => {
            let design = changed(name, changes)?;
            preview(name, &design, output.as_deref(), format.as_deref(), config)
        }
        Command::Check { name } => {
            let installed = Source::find(config)?.installed()?;
            let options = installed.check_design(name).map_err(Failure::Usage)?;
            print(&format!("{}: ok. {}\n", plain(name), offer(&options)))
        }
    }
}

fn offer(options: &[&str]) -> String {
    if options.is_empty() {
        "It offers nothing to change".into()
    } else {
        format!("You can change: {}", options.join(", "))
    }
}

fn list(designs: &[NamedDesign]) -> String {
    let mut text = String::new();
    for (is_ours, heading) in [(true, "Designs of md-export"), (false, "Your own designs")] {
        let these = designs.iter().filter(|design| design.is_ours == is_ours);
        let lines: String = these.map(|design| entry(design, is_ours)).collect();
        if !lines.is_empty() {
            let _ = writeln!(text, "{heading}\n\n{lines}");
        }
    }
    if let Some(folder) = designs_folder() {
        let _ = writeln!(text, "Your own are in {}", shown(&folder));
    }
    text
}

fn entry(design: &NamedDesign, is_ours: bool) -> String {
    let what = match &design.options {
        Ok(options) => offer(options),
        Err(message) => format!("Does not work: {}", plain(message)),
    };
    let place = if is_ours {
        String::new()
    } else {
        format!("    {}\n", shown(&design.folder))
    };
    format!("  {}\n{place}    {what}\n", plain(&design.name))
}

fn start(name: &str, from: &str, config: Option<&Path>) -> Result<(), Failure> {
    let installed = Source::find(config)?.installed()?;
    let is_path = is_design_path(name);
    let folder = if is_path {
        PathBuf::from(name)
    } else {
        check_name(name).map_err(Failure::Usage)?;
        if installed.has_design(name) {
            let message = format!("{name} is a design of md-export; choose another name");
            return Err(Failure::Usage(message));
        }
        let place = designs_folder().ok_or_else(|| {
            let message = "there is no user config directory to keep designs in; give a path";
            Failure::Usage(message.into())
        })?;
        place.join(name)
    };
    if folder.symlink_metadata().is_ok() {
        return Err(Failure::Usage(format!(
            "{} is already there",
            shown(&folder)
        )));
    }
    installed.check_design(from).map_err(Failure::Usage)?;
    let fail = |error| Failure::Document(format!("{}: {error}", shown(&folder)));
    let made = Made::new(&folder).map_err(fail)?;
    let base = if is_design_path(from) {
        path_from(&folder, Path::new(from), is_path).map_err(fail)?
    } else {
        from.into()
    };
    let text = installed.start_design(from, &base);
    let text = text.map_err(Failure::Usage)?;
    let file = folder.join("design.yaml");
    fs::write(&file, text).map_err(fail)?;
    made.keep();
    let own = if is_path && !is_design_path(from) && !installed.has_design(from) {
        format!("It extends {from}, which is only on this computer\n")
    } else {
        String::new()
    };
    let named = if name.contains(char::is_whitespace) {
        format!("\"{name}\"")
    } else {
        name.into()
    };
    print(&format!(
        "Made {}\n{own}Change it, look at it with `md-export designs preview {named}`, and use it with `design: {named}` in a config\n",
        shown(&file)
    ))
}

/// A folder that goes away again if nothing comes to be in it.
struct Made<'a>(Option<&'a Path>);

impl<'a> Made<'a> {
    fn new(folder: &'a Path) -> io::Result<Self> {
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::create_dir(folder)?;
        Ok(Self(Some(folder)))
    }

    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Made<'_> {
    fn drop(&mut self) {
        if let Some(folder) = self.0 {
            let _ = fs::remove_file(folder.join("design.yaml"));
            let _ = fs::remove_dir(folder);
        }
    }
}

/// Fails for what a config would read as something else, or Windows cannot have as a folder.
fn check_name(name: &str) -> Result<(), String> {
    let is_word = name.starts_with(char::is_alphabetic)
        && name
            .chars()
            .all(|it| it.is_alphanumeric() || "-_".contains(it));
    if !is_word {
        return Err(format!(
            "{name:?} cannot be the name of a design: it must start with a letter, and have only letters, digits, - and _"
        ));
    }
    let lower = name.to_lowercase();
    let is_value = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"];
    let is_device = ["con", "prn", "aux", "nul"].contains(&lower.as_str())
        || ["com", "lpt"].iter().any(|start| {
            let end = lower.strip_prefix(start);
            end.is_some_and(|end| end.len() == 1 && end.as_bytes()[0].is_ascii_digit())
        });
    if is_value.contains(&lower.as_str()) || is_device {
        return Err(format!(
            "{name:?} cannot be the name of a design, as it means something else"
        ));
    }
    Ok(())
}

/// The path to `base` from a design in `folder`: a relative one if they can move together, as in a project.
fn path_from(folder: &Path, base: &Path, is_together: bool) -> io::Result<String> {
    let real = |path: &Path| Ok::<_, io::Error>(without_prefix(path.canonicalize()?));
    let (folder, base) = (real(folder)?, real(base)?);
    let same = folder.components().zip(base.components());
    let same = same.take_while(|(one, other)| one == other).count();
    if !is_together || same == 0 {
        return Ok(base.display().to_string());
    }
    let up = folder.components().skip(same).map(|_| "..".into());
    let down = base.components().skip(same);
    let down = down.map(|part| part.as_os_str().to_string_lossy());
    let path: Vec<_> = up.chain(down).collect();
    // In a folder inside it, it would be a name.
    let start = if path.first().is_some_and(|first| first == "..") {
        ""
    } else {
        "./"
    };
    Ok(format!("{start}{}", path.join("/")))
}

/// The design as a config would name and change it.
fn changed(name: &str, changes: &[String]) -> Result<Value, Failure> {
    let mut table = Map::from_iter([("extends".into(), name.into())]);
    for change in changes {
        let wrong = |message: &str| Failure::Usage(format!("--set {change}: {message}"));
        let (option, value) = change
            .split_once('=')
            .filter(|(_, value)| !value.trim().is_empty() && !value.contains('\n'))
            .ok_or_else(|| wrong("must be like primary=#0f4c5c"))?;
        let option = option.trim();
        if option == "extends" {
            return Err(wrong(
                "is not something to change; preview that design instead",
            ));
        }
        let value = read_value(value).map_err(|message| wrong(&message))?;
        table.insert(option.into(), value);
    }
    Ok(table.into())
}

/// As in a config, but that a colour alone needs no quotes.
fn read_value(text: &str) -> Result<Value, String> {
    if text.starts_with('#') {
        return Ok(text.into());
    }
    let read = SettingsFormat::Yaml.read(&format!("value: {text}"));
    let hint = if text.contains('#') {
        "; put each colour in quotes"
    } else {
        ""
    };
    let mut read = read.map_err(|error| format!("{error}{hint}"))?;
    Ok(read.shift_remove("value").unwrap_or_default())
}

fn preview(
    name: &str,
    design: &Value,
    output: Option<&Path>,
    format: Option<&str>,
    config: Option<&Path>,
) -> Result<(), Failure> {
    let source = Source::find(config)?;
    let fonts = Value::from(source.fonts()?);
    let on = ["callouts", "charts", "contents", "maths"]
        .map(|name| format!("{name}: {{ enabled: true }}"));
    let text = format!(
        "version: 1\nfonts: {fonts}\nplugins: {{ {} }}\n",
        on.join(", ")
    );
    let mut source = source.with_text(text);
    let settings = source.read_to_convert(Some(design));
    let settings = settings.map_err(|failure| {
        let message = failure.message();
        let change = message.strip_prefix("--design.");
        let change = change.map(|change| format!("--set {change}"));
        let whole = || message.trim_start_matches("--design: ").to_owned();
        failure.with(change.unwrap_or_else(whole))
    })?;
    let extension = output.and_then(Path::extension);
    let extension = extension.map(|it| it.to_string_lossy().into_owned());
    let wanted = format.map(String::from).or(extension);
    let format = settings.format(wanted.as_deref().unwrap_or("pdf"));
    let format = format.map_err(Failure::Usage)?.to_owned();
    let output = output.map_or_else(
        || {
            let path = Path::new(name).canonicalize().ok();
            let last = path.as_deref().and_then(Path::file_name);
            let last = last.filter(|_| is_design_path(name));
            let stem = last.map_or_else(|| name.into(), |last| last.to_string_lossy());
            PathBuf::from(format!("{stem}-preview.{format}"))
        },
        PathBuf::from,
    );
    let here = Path::new(".");
    let files = Directory::new(here, here)
        .map_err(|error| Failure::Usage(format!("current directory: {error}")))?;
    let converted = convert(SAMPLE, &format, creation_date()?, &files, &settings);
    let converted = converted.map_err(|error| failed("sample", &error, &source))?;
    warn_of("sample", &converted.warnings);
    match converted.data {
        Drawn::File(file) => write(&output, &file)
            .map_err(|error| Failure::Document(format!("{}: {error}", shown(&output))))?,
        Drawn::Pages(pages) => write_all(&page_names(&output, pages.len()), &pages)?,
    }
    if is_dash(&output) {
        return Ok(());
    }
    print(&format!("Made {}\n", shown(&output)))
}
