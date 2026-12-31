use std::path::PathBuf;

use md_export_core::{GitFolder, GitSource};

use crate::{
    Installs, add_folder, address::Address, each, folder::Folder, folder_of, git, path_of,
};

const FILE: &str = "design.yaml";

/// A design at the commit that it is to have. It needs nobody trusted, as it is data.
pub struct WantedDesign {
    pub source: GitSource,
    pub commit: String,
    /// Whether the lock file has it so, and it is there.
    pub is_installed: bool,
    address: Address,
    /// In the repository, and empty for its root.
    path: String,
}

impl Installs {
    /// Where a design is, or `None` if it is not installed.
    ///
    /// # Errors
    /// If its address or path cannot be one.
    pub fn locate_design(&self, source: &GitSource) -> Result<Option<GitFolder>, String> {
        let address = Address::repository(&source.git)?;
        let path = path_of(source)?;
        let locked = self.lock.design(source);
        let repository = locked.map(|locked| self.design_version(&address, &locked.commit));
        if let Some(repository) = &repository {
            self.listener.tell(repository);
        }
        let repository = repository.filter(|repository| repository.is_dir());
        Ok(repository.map(|repository| GitFolder {
            // Joining nothing would add a separator.
            folder: if path.is_empty() {
                repository.clone()
            } else {
                repository.join(path)
            },
            repository,
        }))
    }

    /// Which commit each design is to have. `is_update` asks again where each tag and branch leads.
    ///
    /// # Errors
    /// Those of every design that cannot be installed.
    pub fn plan_designs(
        &self,
        sources: &[GitSource],
        is_update: bool,
    ) -> Result<Vec<WantedDesign>, String> {
        each(sources, |source| {
            let wanted = self.wanted_design(source, is_update);
            wanted.map_err(|error| named(source, &error))
        })
    }

    fn wanted_design(&self, source: &GitSource, is_update: bool) -> Result<WantedDesign, String> {
        let address = Address::repository(&source.git)?;
        let path = path_of(source)?;
        let locked = self.lock.design(source);
        let commit = match locked {
            Some(locked) if !is_update => locked.commit.clone(),
            _ => git::resolve(&address, &source.reference)?,
        };
        let is_locked = locked.is_some_and(|locked| locked.commit == commit);
        let version = self.design_version(&address, &commit);
        let is_installed = is_locked && version.is_dir();
        if is_installed {
            check(&Folder::new(version), &commit, &path)?;
        }
        Ok(WantedDesign {
            source: source.clone(),
            commit,
            is_installed,
            address,
            path,
        })
    }

    /// Fetches a design, unless another config has it, and notes in [`Self::lock`] what it got.
    ///
    /// # Errors
    /// If it cannot.
    pub fn install_design(&mut self, wanted: &WantedDesign) -> Result<(), String> {
        let fetched = self.fetch_design(wanted);
        fetched.map_err(|error| named(&wanted.source, &error))?;
        self.lock.note_design(wanted);
        Ok(())
    }

    fn fetch_design(&self, wanted: &WantedDesign) -> Result<(), String> {
        let WantedDesign {
            commit,
            address,
            path,
            ..
        } = wanted;
        let version = self.design_version(address, commit);
        if version.is_dir() {
            return check(&Folder::new(version), commit, path);
        }
        add_folder(&self.designs, |temporary| {
            let files = Folder::new(temporary.join("files"));
            git::export(&temporary.join("git"), address, commit, &files)?;
            check(&files, commit, path)?;
            Ok((version, ()))
        })
    }

    /// Where a repository's files at a commit are.
    fn design_version(&self, address: &Address, commit: &str) -> PathBuf {
        folder_of(&self.designs, address).join(commit)
    }
}

fn check(repository: &Folder, commit: &str, path: &str) -> Result<(), String> {
    if repository.inside(path).root().join(FILE).is_file() {
        return Ok(());
    }
    Err(format!(
        "{commit} has no {FILE} in the folder {path:?}; if a newer commit does, run `md-export update`"
    ))
}

fn named(source: &GitSource, error: &str) -> String {
    format!("design from {}: {error}", source.git)
}
