//! Designs from the same server as plugins, which need nobody trusted.

use super::{Computer, Path, Result, fs};

const INSTALL: [&str; 2] = ["install", "--yes"];
const UPDATE: [&str; 2] = ["update", "--yes"];
const CONVERT: [&str; 4] = ["convert", "page.md", "--output", "page.html"];
const MISSING: &str = "not installed; run `md-export install`";
const RED: &str = "version: 1\nprimary: \"#aa0011\"\n";
const BLUE: &str = "version: 1\nprimary: \"#0011aa\"\n";

impl Computer {
    /// Nobody is trusted, and `someone/brand` has a red design.
    fn with_design() -> Result<Self> {
        let computer = Self::new()?;
        computer.make_repository("brand")?;
        computer.commit("brand", &[("design.yaml", RED)])?;
        fs::write(computer.project().join("page.md"), "# Title\n\nText\n")?;
        computer.uses(&computer.design("brand", "main", ""))?;
        Ok(computer)
    }

    /// What a config or `extends` has for a design from there.
    fn design(&self, repository: &str, reference: &str, more: &str) -> String {
        let address = &self.address;
        format!("{{ git: {address}/someone/{repository}, ref: {reference}{more} }}")
    }

    fn uses(&self, design: &str) -> Result {
        let text = format!("version: 1\ndesign: {design}\n");
        Ok(fs::write(self.project().join("md-export.yaml"), text)?)
    }

    fn page(&self) -> Result<String> {
        self.succeeds(&CONVERT)?;
        Ok(fs::read_to_string(self.project().join("page.html"))?)
    }

    fn is_page(&self, colour: &str) -> Result {
        let page = self.page()?;
        assert!(page.contains(colour), "no {colour}: {page}");
        Ok(())
    }
}

#[test]
fn a_team_changes_its_design_in_one_place() -> Result {
    let computer = Computer::with_design()?;
    computer.fails(&CONVERT, MISSING)?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(said.contains("commit "), "{said}");
    computer.is_page("#aa0011")?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(said.contains("Every design is installed"), "{said}");

    computer.commit("brand", &[("design.yaml", BLUE)])?;
    computer.succeeds(&INSTALL)?;
    computer.is_page("#aa0011")?;
    computer.succeeds(&UPDATE)?;
    computer.is_page("#0011aa")
}

#[test]
fn the_lock_file_gives_everyone_the_same_one() -> Result {
    let computer = Computer::with_design()?;
    let first = computer.git("brand", &["rev-parse", "HEAD"])?;
    computer.succeeds(&INSTALL)?;
    assert!(computer.lock()?.contains(&first));
    computer.commit("brand", &[("design.yaml", BLUE)])?;
    fs::remove_dir_all(computer.home.path().join("data"))?;
    computer.fails(&CONVERT, MISSING)?;
    computer.succeeds(&INSTALL)?;
    computer.is_page("#aa0011")?;

    // A commit in the config wins, and one that is no longer named goes.
    let second = computer.git("brand", &["rev-parse", "HEAD"])?;
    computer.uses(&computer.design("brand", &second, ""))?;
    computer.fails(&CONVERT, MISSING)?;
    computer.succeeds(&INSTALL)?;
    computer.is_page("#0011aa")?;
    assert!(!computer.lock()?.contains(&first));
    Ok(())
}

#[test]
fn nothing_is_installed_without_a_yes() -> Result {
    let computer = Computer::with_design()?;
    computer.fails(&["install"], "there was no answer")?;
    computer.fails(&CONVERT, MISSING)?;
    assert!(!computer.project().join("md-export.lock").exists());
    Ok(())
}

#[test]
fn a_project_changes_what_a_design_offers() -> Result {
    let computer = Computer::with_design()?;
    let offers = format!("{RED}options: [accent]\n");
    computer.commit("brand", &[("house/design.yaml", &offers)])?;
    let design = computer.design("brand", "main", ", path: house");
    let changed = |change: &str| format!("{{ extends: {design}, {change} }}");
    computer.uses(&changed("accent: \"#00dd22\""))?;
    computer.succeeds(&INSTALL)?;
    let page = {
        fs::write(
            computer.project().join("page.md"),
            "# T\n\n[a](https://b.c)\n",
        )?;
        computer.page()?
    };
    assert!(
        page.contains("#aa0011") && page.contains("#00dd22"),
        "{page}"
    );
    computer.uses(&changed("primary: red"))?;
    computer.fails(&CONVERT, "design.primary: not something to change in")?;
    computer.uses(&format!("{{ accent: red, {}", &design[1..]))?;
    computer.fails(
        &CONVERT,
        "design.accent: not something to have beside `git`",
    )
}

#[test]
fn a_design_brings_those_it_extends_and_their_fonts() -> Result {
    let computer = Computer::with_design()?;
    for name in ["Brimo", "Crimo"] {
        computer.publish_font(name, "v1", &super::fonts::STYLES)?;
        let licence = format!("ofl/{}/OFL.txt", name.to_lowercase());
        computer.publish(&licence, b"SIL Open Font License")?;
    }
    let base = format!("{RED}fonts: [Brimo]\nbody_font: Brimo\n");
    computer.commit("brand", &[("design.yaml", &base)])?;
    computer.make_repository("team")?;
    let extends = computer.design("brand", "main", "");
    let team = format!(
        "version: 1\nextends: {extends}\nfonts: [Crimo]\nheading_font: Crimo\naccent: \"#00aa11\"\n"
    );
    computer.commit("team", &[("design.yaml", &team)])?;
    computer.uses(&computer.design("team", "main", ""))?;

    let said = computer.succeeds(&INSTALL)?;
    for name in ["someone/team", "someone/brand", "Brimo", "Crimo"] {
        assert!(said.contains(&format!("{name}\n")), "{name}: {said}");
    }
    let page = computer.page()?;
    for part in ["#aa0011", "Brimo", "Crimo"] {
        assert!(page.contains(part), "no {part}: {page}");
    }
    let lock = computer.lock()?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(said.contains("Every design is installed"), "{said}");
    assert!(said.contains("Every font is installed"), "{said}");
    assert_eq!(computer.lock()?, lock);

    // One that no longer needs a font no longer has it locked.
    computer.commit("brand", &[("design.yaml", BLUE)])?;
    computer.succeeds(&UPDATE)?;
    computer.is_page("#0011aa")?;
    let lock = computer.lock()?;
    assert!(!lock.contains("Brimo") && lock.contains("Crimo"), "{lock}");
    Ok(())
}

#[test]
fn a_design_in_a_folder_brings_its_fonts_too() -> Result {
    let computer = Computer::with_design()?;
    computer.publish_font("Brimo", "v1", &super::fonts::STYLES)?;
    computer.publish("ofl/brimo/OFL.txt", b"SIL Open Font License")?;
    let house = computer.project().join("house");
    fs::create_dir(&house)?;
    let text = format!("{RED}fonts: [Brimo]\nbody_font: Brimo\n");
    fs::write(house.join("design.yaml"), text)?;
    let missing = "Brimo: not installed; run `md-export install`";
    computer.uses("plain")?;
    let look = [&CONVERT[..], &["--design", "./house"]].concat();
    computer.fails(&look, &format!("{missing} with a config that has"))?;
    // Also one that only a job has.
    let text = "version: 1\njobs: { a: { files: [page.md], output: page.html, mode: combined, design: ./house } }\n";
    fs::write(computer.project().join("md-export.yaml"), text)?;
    computer.fails(&["run", "a"], missing)?;
    computer.succeeds(&["fonts", "install", "--yes"])?;
    computer.succeeds(&["run", "a"])?;
    let page = fs::read_to_string(computer.project().join("page.html"))?;
    assert!(page.contains("Brimo"), "{page}");
    computer.succeeds(&["designs", "preview", "./house", "--format", "html"])?;
    Ok(())
}

#[test]
fn a_design_stays_in_its_repository() -> Result {
    let computer = Computer::with_design()?;
    let outside = computer.home.path().join("outside");
    fs::create_dir(&outside)?;
    fs::write(outside.join("design.yaml"), BLUE)?;
    let own = computer.home.path().join("config/md-export/designs/mine");
    fs::create_dir_all(&own)?;
    fs::write(own.join("design.yaml"), BLUE)?;
    computer.succeeds(&INSTALL)?;
    let up = "../".repeat(12);
    let outside = outside.to_str().ok_or("not text")?.replace('\\', "/");
    let nowhere = "no such directory in the repository";
    for (extends, message) in [
        (outside.clone(), nowhere),
        ("\\\\localhost\\share".into(), nowhere),
        (format!("{up}{}", outside.trim_start_matches('/')), nowhere),
        ("../../../elsewhere".into(), nowhere),
        (
            "mine".into(),
            "no design is called \"mine\" for one from a Git",
        ),
    ] {
        let text = format!("version: 1\nextends: {extends:?}\n");
        computer.commit("brand", &[("design.yaml", &text)])?;
        computer.fails(&UPDATE, message)?;
    }
    // Others in the repository are fine, and so is one of md-export's.
    let team = "version: 1\nextends: ../base\n";
    let base = format!("{RED}extends: modern\n");
    computer.commit(
        "brand",
        &[("team/design.yaml", team), ("base/design.yaml", &base)],
    )?;
    computer.uses(&computer.design("brand", "main", ", path: team"))?;
    computer.succeeds(&UPDATE)?;
    computer.is_page("#aa0011")
}

#[test]
fn a_design_that_cannot_be_one_says_why() -> Result {
    let computer = Computer::with_design()?;
    computer.make_repository("other")?;
    let [brand, other] = ["brand", "other"].map(|name| computer.design(name, "main", ""));
    for (from, to) in [("brand", &other), ("other", &brand)] {
        let text = format!("version: 1\nextends: {to}\n");
        computer.commit(from, &[("design.yaml", &text)])?;
    }
    computer.fails(&INSTALL, "extends itself")?;
    // A good one gets it out of that.
    computer.commit("other", &[("design.yaml", RED)])?;
    computer.succeeds(&UPDATE)?;
    computer.is_page("#aa0011")?;

    computer.make_repository("new")?;
    computer.commit("new", &[("design.yaml", RED)])?;
    let plain_http = brand.replace("https:", "http:");
    for (design, message) in [
        (
            computer.design("new", "main", ", path: none"),
            "has no design.yaml in the folder \"none\"",
        ),
        (
            computer.design("brand", "main", ", path: ../up"),
            "is not a path that stays inside",
        ),
        (
            computer.design("brand", "none", ""),
            "has no tag or branch \"none\"",
        ),
        (computer.design("nobody", "main", ""), "someone/nobody"),
        (plain_http, "https"),
    ] {
        computer.uses(&design)?;
        computer.fails(&INSTALL, message)?;
    }
    computer.uses(&brand.replace("ref: main", "path: a"))?;
    computer.fails(&INSTALL, "design.git: needs a `ref` too")
}

#[test]
fn a_private_design_needs_its_token() -> Result {
    let computer = Computer::with_design()?;
    fs::write(computer.server().join("someone/brand/token"), "secret")?;
    computer.fails(&INSTALL, &computer.token_variable()?)?;
    let mut install = computer.command(&INSTALL)?;
    let installed = install.env(computer.token_variable()?, "secret").output()?;
    assert!(
        installed.status.success(),
        "{}",
        super::described(&installed)
    );
    computer.is_page("#aa0011")
}

#[test]
fn a_plugin_beside_a_design_still_needs_trust() -> Result {
    let computer = Computer::with_design()?;
    let brand = computer.project().join("md-export.yaml");
    let design = computer.design("shout", "main", "");
    computer.commit("shout", &[("design.yaml", RED)])?;
    let address = &computer.address;
    let text = format!(
        "version: 1\ndesign: {design}\nplugins: {{ shout: {{ git: {address}/someone/shout, ref: main }} }}\n"
    );
    fs::write(&brand, text)?;
    computer.fails(&INSTALL, "is not trusted")?;
    assert!(
        !computer
            .home
            .path()
            .join("data")
            .join("md-export-designs")
            .exists()
    );
    computer.trust(&["someone"])?;
    let said = computer.succeeds(&INSTALL)?;
    assert!(
        said.contains("as programs that can do whatever you can"),
        "{said}"
    );
    assert_eq!(computer.converts()?, "one undefined");
    computer.is_page("#aa0011")?;
    assert!(Path::new(&computer.store()).is_dir());
    Ok(())
}

#[test]
fn an_update_follows_what_designs_extend_now() -> Result {
    let computer = Computer::with_design()?;
    computer.make_repository("team")?;
    computer.git("brand", &["branch", "v1"])?;
    let team = |reference: &str| {
        let extends = computer.design("brand", reference, "");
        let text = format!("version: 1\nextends: {extends}\n");
        computer.commit("team", &[("design.yaml", &text)])
    };
    team("v1")?;
    computer.uses(&computer.design("team", "main", ""))?;
    computer.succeeds(&INSTALL)?;
    computer.is_page("#aa0011")?;
    // The branch that the old one extends is gone.
    computer.commit("brand", &[("design.yaml", BLUE)])?;
    computer.git("brand", &["branch", "v2"])?;
    computer.git("brand", &["branch", "-D", "v1"])?;
    team("v2")?;
    computer.succeeds(&UPDATE)?;
    computer.is_page("#0011aa")?;
    assert!(!computer.lock()?.contains("v1"), "{}", computer.lock()?);
    Ok(())
}

#[test]
fn an_update_that_fails_changes_nothing() -> Result {
    let computer = Computer::with_design()?;
    computer.succeeds(&INSTALL)?;
    let lock = computer.lock()?;
    let nowhere = computer.design("brand", "nowhere", "");
    for (design, message) in [
        ("primary: nocolour".into(), "nocolour"),
        (
            format!("extends: {nowhere}"),
            "no tag or branch \"nowhere\"",
        ),
        ("fonts: [Nofont]".into(), "Nofont"),
        (
            "extends: { git: x }".into(),
            "extends.git: needs a `ref` too",
        ),
        ("extends: 3".into(), "extends: expected a name, a path or"),
    ] {
        computer.commit(
            "brand",
            &[("design.yaml", &format!("version: 1\n{design}\n"))],
        )?;
        computer.fails(&UPDATE, message)?;
        assert_eq!(computer.lock()?, lock, "{design}");
        computer.is_page("#aa0011")?;
    }
    Ok(())
}

#[test]
fn a_newer_folder_needs_an_update() -> Result {
    let computer = Computer::with_design()?;
    computer.succeeds(&INSTALL)?;
    // A name that not every computer can have does not stop the rest.
    #[cfg(unix)]
    computer.commit("brand", &[("notes/10:30.txt", "")])?;
    computer.commit("brand", &[("dark/design.yaml", BLUE)])?;
    computer.uses(&computer.design("brand", "main", ", path: dark"))?;
    computer.fails(&INSTALL, "run `md-export update`")?;
    let said = computer.succeeds(&UPDATE)?;
    assert!(
        said.contains("someone/brand, dark, main, commit "),
        "{said}"
    );
    computer.is_page("#0011aa")
}

#[test]
fn a_design_that_no_config_has_says_so() -> Result {
    let computer = Computer::with_design()?;
    let house = computer.project().join("house");
    fs::create_dir(&house)?;
    let extends = computer.design("brand", "main", "");
    let text = format!("version: 1\nextends: {extends}\n");
    fs::write(house.join("design.yaml"), text)?;
    // It replaces the config's, which need not be there then.
    computer.succeeds(&[&CONVERT[..], &["--design", "modern"]].concat())?;
    let missing = "not installed; run `md-export install` with a config that has this design";
    computer.fails(&["designs", "check", "./house"], missing)?;
    computer.uses("./house")?;
    computer.succeeds(&INSTALL)?;
    computer.succeeds(&["designs", "check", "./house"])?;
    // Without it, nothing of it stays in the lock file, which older versions could not read.
    computer.uses("modern")?;
    computer.succeeds(&INSTALL)?;
    assert!(
        !computer.lock()?.contains("designs"),
        "{}",
        computer.lock()?
    );
    Ok(())
}
