//! Installs what a config uses: plugins and designs from Git repositories, and fonts from Google Fonts.

use std::{fmt::Write, io, mem::take, path::Path};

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
    let mut installs = source.installs()?;
    installs.check(&plugins).map_err(Failure::Usage)?;
    let mut chain = Chain::new(&installs, how.is_update);
    let mut needs = match what {
        What::Plugins => Needs::default(),
        What::Fonts => source.needs(&installs)?,
        What::All => chain.follow(source, &installs)?,
    };
    let mut wanted = Plan {
        designs: take(&mut chain.missing),
        ..Plan::default()
    };
    let mut fonts = needs.fonts.clone();
    if wanted.designs.is_empty() {
        needs.failure.take().map_or(Ok(()), Err)?;
    } else {
        // Those of the designs may change with them.
        fonts = source.fonts()?;
    }
    wanted.add(&installs, &plugins, &fonts, how.is_update)?;
    how.ask(&wanted)?;
    let mut saved = installs.lock.clone();
    if !wanted.are_locked(&installs) {
        source.check_lock_file()?;
    }
    if !wanted.designs.is_empty() {
        // In the lock file only once all of them work, so that a mistake in one leaves the project as it was.
        needs = chain.install_all(source, &installs, &wanted.designs)?;
        let new = needs.fonts.iter().filter(|font| !fonts.contains(font));
        let late = new.cloned().collect::<Vec<_>>();
        let mut plan = Plan::default();
        plan.add(&installs, &[], &late, how.is_update)?;
        plan.install(&mut chain.installs, &mut |_| Ok(()))?;
        wanted.fonts.extend(plan.fonts);
        fonts = needs.fonts;
    }
    if what == What::All {
        installs = chain.installs;
        installs.lock.keep_only_designs(&needs.designs);
    }
    if what != What::Fonts {
        installs.lock.keep_only(&plugins);
    }
    if what != What::Plugins {
        installs.lock.keep_only_fonts(&fonts);
    }
    let mut save = |installs: &Installs| source.save_lock(&installs.lock, &mut saved);
    save(&installs)?;
    wanted.install(&mut installs, &mut save)?;
    let has_designs = what == What::All && !needs.designs.is_empty();
    say_which(
        what,
        &[
            ("plugin", !plugins.is_empty(), wanted.plugins.is_empty()),
            ("design", has_designs, wanted.designs.is_empty()),
            ("font", !fonts.is_empty(), wanted.fonts.is_empty()),
        ],
    )
}

/// Says of which kinds there was nothing to install, for those that are used at all.
fn say_which(what: What, kinds: &[(&str, bool, bool)]) -> Result<(), Failure> {
    if kinds.iter().all(|(_, is_used, _)| !is_used) {
        return print(what.nothing());
    }
    let done = kinds
        .iter()
        .filter(|(_, is_used, is_done)| *is_used && *is_done);
    let lines = done.map(|(kind, ..)| format!("Every {kind} is installed\n"));
    print(&lines.collect::<String>())
}

/// The designs of a config and those that they extend, each of which is only known once the one before is there.
struct Chain {
    /// As they will be.
    installs: Installs,
    is_update: bool,
    /// Those whose commit is known.
    known: Vec<GitSource>,
    missing: Vec<WantedDesign>,
}

impl Chain {
    fn new(installs: &Installs, is_update: bool) -> Self {
        let mut installs = installs.clone();
        if is_update {
            installs.lock.forget_designs();
        }
        Self {
            installs,
            is_update,
            known: vec![],
            missing: vec![],
        }
    }

    /// Goes as far as designs are installed, and notes which are `missing`. `current` has what there was before.
    fn follow(&mut self, source: &Source, current: &Installs) -> Result<Needs, Failure> {
        loop {
            let needs = source.needs(&self.installs)?;
            let new = needs.designs.iter();
            let new = new.filter(|design| !self.known.contains(design));
            let new: Vec<_> = new.cloned().collect();
            if new.is_empty() {
                return Ok(needs);
            }
            let wanted = failed(current.plan_designs(&new, self.is_update))?;
            let (there, missing): (Vec<_>, Vec<_>) =
                wanted.into_iter().partition(|wanted| wanted.is_installed);
            for wanted in &there {
                self.installs.lock.note_design(wanted);
            }
            self.missing.extend(missing);
            self.known.extend(new);
        }
    }

    /// Installs `first`, which `follow` found, and all that these lead to.
    fn install_all(
        &mut self,
        source: &Source,
        current: &Installs,
        first: &[WantedDesign],
    ) -> Result<Needs, Failure> {
        self.install(first)?;
        loop {
            let mut needs = self.follow(source, current)?;
            let missing = take(&mut self.missing);
            if missing.is_empty() {
                return needs.failure.take().map_or(Ok(needs), Err);
            }
            self.install(&missing)?;
        }
    }

    fn install(&mut self, designs: &[WantedDesign]) -> Result<(), Failure> {
        for wanted in designs {
            let name = title(&wanted.source);
            print(&format!("Downloading {name}\n"))?;
            failed(self.installs.install_design(wanted))?;
            print(&format!("Installed {name}\n"))?;
        }
        Ok(())
    }
}

/// What to call a design.
fn title(source: &GitSource) -> String {
    let path = source.path.iter().map(|path| format!(", {path}"));
    plain(&(source.git.clone() + &path.collect::<String>()))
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
            let (name, reference) = (title(&wanted.source), &wanted.source.reference);
            let commit = &wanted.commit;
            let _ = writeln!(text, "  {name}, {}, commit {commit}", plain(reference));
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
            && self.designs.is_empty()
            && self.fonts.iter().all(WantedFont::is_locked)
    }

    /// Installs all but the designs. Calls `save` after each, as the next one may fail.
    fn install(&self, installs: &mut Installs, save: &mut Save) -> Result<(), Failure> {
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
