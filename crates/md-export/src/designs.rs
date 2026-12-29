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
    config::{Source, designs_folder, installed, shown},
    convert::{creation_date, failed, warn_of, write},
    jobs::write_all,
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
        /// Where to write; by default a file with the design's name in the current directory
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
        Command::List => print(&list(&installed()?.designs())),
        Command::New { name, from } => start(name, from),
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
            let options = installed()?.check_design(name).map_err(Failure::Usage)?;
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
        Err(message) => format!("Has a mistake: {}", plain(message)),
    };
    let place = if is_ours {
        String::new()
    } else {
        format!("    {}\n", shown(&design.folder))
    };
    format!("  {}\n{place}    {what}\n", plain(&design.name))
}

fn start(name: &str, from: &str) -> Result<(), Failure> {
    let installed = installed()?;
    let is_path = is_design_path(name);
    let folder = if is_path {
        PathBuf::from(name)
    } else {
        if name.is_empty() || name.contains(|it: char| it.is_control() || "{}[]:,#\"'".contains(it))
        {
            let message = format!("{name:?} cannot be the name of a design");
            return Err(Failure::Usage(message));
        }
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
    // A relative path would start in the new folder.
    let base = if is_design_path(from) {
        let path = Path::new(from).canonicalize();
        let path = path.map_err(|error| Failure::Usage(format!("{from}: {error}")))?;
        crate::config::without_prefix(path).display().to_string()
    } else {
        from.into()
    };
    let text = installed.start_design(&base).map_err(Failure::Usage)?;
    let file = folder.join("design.yaml");
    make(&folder, &file, &text).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => {
            Failure::Usage(format!("{} is already there", shown(&folder)))
        }
        _ => Failure::Document(format!("{}: {error}", shown(&folder))),
    })?;
    let shown = shown(&file);
    print(&format!(
        "Made {shown}\nChange it, look at it with `md-export designs preview {name}`, and use it with `design: {name}` in a config\n"
    ))
}

/// Never writes over a design.
fn make(folder: &Path, file: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(folder)?;
    fs::write(file, text)
}

/// The design as a config would name and change it.
fn changed(name: &str, changes: &[String]) -> Result<Value, Failure> {
    let mut table = Map::from_iter([("extends".into(), name.into())]);
    for change in changes {
        let wrong = |message: &str| Failure::Usage(format!("--set {change}: {message}"));
        let (option, value) = change
            .split_once('=')
            .ok_or_else(|| wrong("must be like primary=#0f4c5c"))?;
        // A comment in YAML.
        let value = if value.starts_with('#') {
            value.into()
        } else {
            let read = SettingsFormat::Yaml.read(&format!("value: {value}"));
            let mut read = read.map_err(|error| wrong(&error.to_string()))?;
            read.shift_remove("value").unwrap_or_default()
        };
        table.insert(option.trim().into(), value);
    }
    Ok(table.into())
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
    let mut settings = source.read_with_fonts()?;
    let used = source.use_design(&mut settings, design);
    used.map_err(|failure| {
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
            PathBuf::from(format!("{stem}.{format}"))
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
    print(&format!("Made {}\n", shown(&output)))
}
