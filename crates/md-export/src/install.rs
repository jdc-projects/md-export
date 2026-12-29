//! Installs what a config uses: plugins and designs from Git repositories, and fonts from Google Fonts.

use std::{fmt::Write, io, path::Path};

use md_export_core::{GitPlugin, GitSource};
use md_export_install::{Installs, Wanted, WantedDesign, WantedFont};

use crate::{
    Failure,
    config::{Needs, Source},
    plugins::{plain, print},
};

/// Which of them to install.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum What {
    Plugins,
    Fonts,
    All,
}

impl What {
    /// What to say of a config that uses none.
    fn nothing(self) -> &'static str {
        match self {
            Self::Plugins => "The config takes no plugins from Git repositories\n",
            Self::Fonts => "The config names no fonts from Google Fonts\n",
            Self::All => {
                "The config takes no plugins or designs from Git repositories, and names no fonts from Google Fonts\n"
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct How {
    /// Whether not to ask first.
    pub(crate) is_agreed: bool,
    /// Whether to look for newer ones.
    pub(crate) is_update: bool,
}

impl How {
    fn ask(self, wanted: &Plan) -> Result<(), Failure> {
        if wanted.is_empty() {
            return Ok(());
        }
        print(&wanted.describe())?;
        if self.is_agreed || agrees()? {
            Ok(())
        } else {
            Err(Failure::Document("nothing was installed".into()))
        }
    }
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
    if what != What::Fonts {
        plugins = source.git_plugins()?;
    }
    let mut fonts = vec![];
    let mut needs = Needs::default();
    let mut installs = source.installs()?;
    if what != What::Plugins {
        fonts = source.fonts()?;
        needs = source.needs(&installs)?;
    }
    if what == What::Fonts {
        needs.designs.clear();
    }
    installs.check(&plugins).map_err(Failure::Usage)?;
    let mut wanted = Plan {
        designs: failed(installs.plan_designs(&needs.designs, how.is_update))?,
        ..Plan::default()
    };
    if wanted.designs.is_empty() {
        needs.failure.take().map_or(Ok(()), Err)?;
        // Another version of a design may need others.
        fonts.clone_from(&needs.fonts);
    }
    if plugins.is_empty() && fonts.is_empty() && needs.designs.is_empty() {
        return print(what.nothing());
    }
    wanted.add(&installs, &plugins, &fonts, how.is_update)?;
    how.ask(&wanted)?;
    let mut saved = installs.lock.clone();
    if what != What::Fonts {
        installs.lock.keep_only(&plugins);
    }
    if installs.lock != saved || !wanted.are_locked(&installs) {
        source.check_lock_file()?;
    }
    let mut save = |installs: &Installs| source.save_lock(&installs.lock, &mut saved);
    wanted.install(&mut installs, &mut save)?;
    let has_designs = !needs.designs.is_empty();
    if what == What::All {
        let more = install_rest(source, &mut installs, &needs.designs, how, &mut save)?;
        let new = more.fonts.iter().filter(|font| !fonts.contains(font));
        let new: Vec<_> = new.cloned().collect();
        let mut late = Plan::default();
        late.add(&installs, &[], &new, how.is_update)?;
        late.install(&mut installs, &mut save)?;
        wanted.fonts.extend(late.fonts);
        fonts = more.fonts;
        installs.lock.keep_only_designs(&more.designs);
    }
    if what != What::Plugins {
        installs.lock.keep_only_fonts(&fonts);
    }
    save(&installs)?;
    say_which(&[
        ("plugin", !plugins.is_empty(), wanted.plugins.is_empty()),
        ("design", has_designs, wanted.designs.is_empty()),
        ("font", !fonts.is_empty(), wanted.fonts.is_empty()),
    ])
}

/// Says of which kinds there was nothing to install, for those that are used at all.
fn say_which(kinds: &[(&str, bool, bool)]) -> Result<(), Failure> {
    let done = kinds
        .iter()
        .filter(|(_, is_used, is_done)| *is_used && *is_done);
    let lines = done.map(|(kind, ..)| format!("Every {kind} is installed\n"));
    print(&lines.collect::<String>())
}

/// Installs the designs that others extend, which are only known once those are there. Gives what all of them need.
fn install_rest(
    source: &Source,
    installs: &mut Installs,
    done: &[GitSource],
    how: How,
    save: &mut Save,
) -> Result<Needs, Failure> {
    let mut done = done.to_vec();
    loop {
        let mut needs = source.needs(installs)?;
        let new = needs.designs.iter().filter(|design| !done.contains(design));
        let new: Vec<_> = new.cloned().collect();
        if new.is_empty() {
            return needs.failure.take().map_or(Ok(needs), Err);
        }
        let plan = Plan {
            designs: failed(installs.plan_designs(&new, how.is_update))?,
            ..Plan::default()
        };
        plan.install(installs, save)?;
        done.extend(new);
    }
}

fn failed<T>(result: Result<T, String>) -> Result<T, Failure> {
    result.map_err(Failure::Document)
}

type Save<'a> = dyn FnMut(&Installs) -> Result<(), Failure> + 'a;

/// What is yet to be installed.
#[derive(Default)]
struct Plan {
    plugins: Vec<Wanted>,
    designs: Vec<WantedDesign>,
    fonts: Vec<WantedFont>,
}

impl Plan {
    /// Fails with all that is wrong with either kind.
    fn add(
        &mut self,
        installs: &Installs,
        plugins: &[GitPlugin],
        fonts: &[String],
        is_update: bool,
    ) -> Result<(), Failure> {
        let plugins = installs.plan(plugins, is_update);
        let fonts = installs.plan_fonts(fonts, is_update);
        match (plugins, fonts) {
            (Ok(plugins), Ok(fonts)) => {
                self.plugins = plugins;
                self.fonts = fonts;
                Ok(())
            }
            (plugins, fonts) => {
                let errors: Vec<_> = plugins.err().into_iter().chain(fonts.err()).collect();
                Err(Failure::Document(errors.join("\n")))
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.plugins.is_empty() && self.designs.is_empty() && self.fonts.is_empty()
    }

    fn describe(&self) -> String {
        let mut text = String::new();
        if !self.plugins.is_empty() {
            text += "To install, as programs that can do whatever you can:\n";
        }
        for wanted in &self.plugins {
            let GitPlugin { name, source } = &wanted.plugin;
            let GitSource { git, reference, .. } = source;
            let commit = &wanted.commit;
            text += &plain(&format!("  {name}: {git}, {reference}, commit {commit}"));
            text += "\n";
        }
        if !self.designs.is_empty() {
            text += "To install, with the designs and fonts from Google Fonts that they need:\n";
        }
        for wanted in &self.designs {
            let GitSource { git, reference, .. } = &wanted.source;
            let commit = &wanted.commit;
            text += &plain(&format!("  {git}, {reference}, commit {commit}"));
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
            && self
                .designs
                .iter()
                .all(|wanted| installs.lock.has_design(wanted))
            && self.fonts.iter().all(WantedFont::is_locked)
    }

    /// Calls `save` after each, as the next one may fail.
    fn install(&self, installs: &mut Installs, save: &mut Save) -> Result<(), Failure> {
        for wanted in &self.plugins {
            let name = plain(&wanted.plugin.name);
            print(&format!("Downloading {name}\n"))?;
            installs.install(wanted).map_err(Failure::Document)?;
            save(installs)?;
            print(&format!("Installed {name}\n"))?;
        }
        for wanted in &self.designs {
            let name = plain(&wanted.source.git);
            print(&format!("Downloading {name}\n"))?;
            installs.install_design(wanted).map_err(Failure::Document)?;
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
