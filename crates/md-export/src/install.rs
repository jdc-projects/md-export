//! Installs what a config uses: plugins from Git repositories, and fonts from Google Fonts.

use std::{fmt::Write, io, path::Path};

use md_export_core::GitPlugin;
use md_export_install::{Installs, Wanted, WantedFont};

use crate::{
    Failure,
    config::Source,
    plugins::{plain, print},
};

/// Which of them to install.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum What {
    Plugins,
    Fonts,
    All,
}

#[derive(Clone, Copy)]
pub(crate) struct How {
    /// Whether not to ask first.
    pub(crate) is_agreed: bool,
    /// Whether to look for newer ones.
    pub(crate) is_update: bool,
}

pub(crate) fn install_all(config: Option<&Path>, is_agreed: bool) -> Result<(), Failure> {
    let how = How {
        is_agreed,
        is_update: false,
    };
    run(&Source::find(config)?, What::All, how)
}

pub(crate) fn update_all(config: Option<&Path>, is_agreed: bool) -> Result<(), Failure> {
    // First, for those who know it from before 2.0.
    print("This updates what your config uses. For md-export itself, run `md-export upgrade`\n")?;
    let how = How {
        is_agreed,
        is_update: true,
    };
    run(&Source::find(config)?, What::All, how)
}

pub(crate) fn run(source: &Source, what: What, how: How) -> Result<(), Failure> {
    let mut plugins = vec![];
    let mut fonts = vec![];
    if what != What::Fonts {
        plugins = source.git_plugins()?;
    }
    if what != What::Plugins {
        fonts = source.fonts()?;
    }
    if plugins.is_empty() && fonts.is_empty() {
        return print(match what {
            What::Plugins => "The config takes no plugins from Git repositories\n",
            What::Fonts => "The config names no fonts from Google Fonts\n",
            What::All => {
                "The config takes no plugins from Git repositories, and names no fonts from Google Fonts\n"
            }
        });
    }
    let mut installs = source.installs()?;
    installs.check(&plugins).map_err(Failure::Usage)?;
    let wanted = plan(&installs, &plugins, &fonts, how.is_update)?;
    if !wanted.is_empty() {
        print(&wanted.describe())?;
        if !how.is_agreed && !agrees()? {
            return Err(Failure::Document("nothing was installed".into()));
        }
    }
    let mut saved = installs.lock.clone();
    if what != What::Fonts {
        installs.lock.keep_only(&plugins);
    }
    if what != What::Plugins {
        installs.lock.keep_only_fonts(&fonts);
    }
    if installs.lock != saved || !wanted.are_locked(&installs) {
        source.check_lock_file()?;
    }
    wanted.install(&mut installs, |installs| {
        source.save_lock(&installs.lock, &mut saved)
    })?;
    source.save_lock(&installs.lock, &mut saved)?;
    if !plugins.is_empty() && wanted.plugins.is_empty() {
        print("Every plugin is installed\n")?;
    }
    if !fonts.is_empty() && wanted.fonts.is_empty() {
        print("Every font is installed\n")?;
    }
    Ok(())
}

/// What is yet to be installed.
struct Plan {
    plugins: Vec<Wanted>,
    fonts: Vec<WantedFont>,
}

/// Fails with all that is wrong with either kind.
fn plan(
    installs: &Installs,
    plugins: &[GitPlugin],
    fonts: &[String],
    is_update: bool,
) -> Result<Plan, Failure> {
    let plugins = installs.plan(plugins, is_update);
    let fonts = installs.plan_fonts(fonts, is_update);
    match (plugins, fonts) {
        (Ok(plugins), Ok(fonts)) => Ok(Plan { plugins, fonts }),
        (plugins, fonts) => {
            let errors: Vec<_> = plugins.err().into_iter().chain(fonts.err()).collect();
            Err(Failure::Document(errors.join("\n")))
        }
    }
}

impl Plan {
    fn is_empty(&self) -> bool {
        self.plugins.is_empty() && self.fonts.is_empty()
    }

    fn describe(&self) -> String {
        let mut text = String::new();
        if !self.plugins.is_empty() {
            text += "To install, as programs that can do whatever you can:\n";
        }
        for wanted in &self.plugins {
            let GitPlugin {
                name,
                git,
                reference,
                ..
            } = &wanted.plugin;
            let commit = &wanted.commit;
            text += &plain(&format!("  {name}: {git}, {reference}, commit {commit}"));
            text += "\n";
        }
        if !self.fonts.is_empty() {
            text += "To install, from Google Fonts:\n";
        }
        for wanted in &self.fonts {
            let _ = writeln!(text, "  {}: {}", wanted.family, wanted.styles());
        }
        text
    }

    /// Whether the lock file stays as it is, apart from checksums for another kind of computer.
    fn are_locked(&self, installs: &Installs) -> bool {
        self.plugins.iter().all(|wanted| installs.lock.has(wanted))
            && self.fonts.iter().all(WantedFont::is_locked)
    }

    /// Calls `save` after each, as the next one may fail.
    fn install(
        &self,
        installs: &mut Installs,
        mut save: impl FnMut(&Installs) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        for wanted in &self.plugins {
            let name = plain(&wanted.plugin.name);
            print(&format!("Downloading {name}\n"))?;
            installs.install(wanted).map_err(Failure::Document)?;
            save(installs)?;
            print(&format!("Installed {name}\n"))?;
        }
        for wanted in &self.fonts {
            let name = &wanted.family;
            print(&format!("Downloading {name}\n"))?;
            installs.install_font(wanted).map_err(Failure::Document)?;
            save(installs)?;
            print(&format!("Installed {name}\n"))?;
        }
        Ok(())
    }
}

/// No answer, such as in a script, is a no.
fn agrees() -> Result<bool, Failure> {
    print("Install? [y/N] ")?;
    let mut answer = String::new();
    let read = io::stdin().read_line(&mut answer);
    read.map_err(|error| Failure::Document(format!("stdin: {error}")))?;
    if answer.is_empty() {
        print("\n")?;
        return Err(Failure::Usage(
            "nothing was installed, as there was no answer; use --yes to install without asking"
                .into(),
        ));
    }
    let answer = answer.trim().to_ascii_lowercase();
    Ok(answer == "y" || answer == "yes")
}
