//! Fetches from Git repositories, without the user's Git or its settings.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use gix::{
    ObjectId, Remote, Repository,
    bstr::ByteSlice,
    create, credentials,
    objs::tree::EntryKind,
    open,
    progress::Discard,
    protocol::transport::client::blocking_io::{
        Transport,
        http::{self, options::FollowRedirects},
    },
    remote::{
        Direction,
        fetch::{Shallow, Tags},
        ref_map,
    },
};

use crate::{
    address::Address,
    archive::leave_out,
    folder::{Folder, inside},
    network::{USER, causes, certificates, set_up, token, token_variable},
};

/// A commit's full name, as nothing shorter is sure to stay the only one.
pub(crate) fn is_commit(text: &str) -> bool {
    text.len() == 40 && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// The commit that a tag or branch leads to now.
pub(crate) fn resolve(address: &Address, reference: &str) -> Result<String, String> {
    if is_commit(reference) {
        return Ok(reference.to_ascii_lowercase());
    }
    let folder = tempfile::tempdir().map_err(|error| error.to_string())?;
    let found = find(&Connection::new(folder.path(), address)?, reference)?;
    let commits: Vec<_> = found.iter().map(|(_, commit)| *commit).collect();
    match commits[..] {
        [commit] => Ok(commit.to_string()),
        [tag, branch] if tag == branch => Ok(tag.to_string()),
        [] => Err(format!(
            "{address} has no tag or branch {reference:?}; a commit needs all 40 digits"
        )),
        _ => Err(format!(
            "{address} has both a tag and a branch {reference:?}; use refs/tags/{reference} or refs/heads/{reference}"
        )),
    }
}

/// Writes the files of a commit into `to`, using `folder` to work in.
pub(crate) fn export(
    folder: &Path,
    address: &Address,
    commit: &str,
    to: &Folder,
) -> Result<(), String> {
    let id = ObjectId::from_hex(commit.as_bytes()).map_err(|error| error.to_string())?;
    let connection = Connection::new(folder, address)?;
    let current = connection.look_up(&["refs/heads/*", "refs/tags/*"].map(String::from))?;
    if let Some((name, _)) = current.iter().find(|(_, commit)| *commit == id) {
        connection.fetch(std::slice::from_ref(name), true)?;
    } else {
        // All of their history, as GitHub would also give a commit that is only in somebody's fork.
        let names: Vec<_> = current.into_iter().map(|(name, _)| name).collect();
        connection.fetch(&names, false)?;
    }
    let found = connection.repository.find_object(id);
    let found = found.map_err(|_| {
        format!("{address} has no commit {commit} on a branch or tag; `md-export update` finds the current one")
    })?;
    write_tree(&connection.repository, found, to)
}

fn write_tree(repository: &Repository, commit: gix::Object, to: &Folder) -> Result<(), String> {
    let failed = |error: gix::Error| causes(&error);
    let tree = commit.peel_to_tree().map_err(failed)?;
    let files = tree.traverse().breadthfirst.files().map_err(failed)?;
    let mut used = 0;
    for file in files {
        let path = file.filepath.to_str().map_err(|error| error.to_string())?;
        let is_program = match file.mode.kind() {
            EntryKind::Tree => continue,
            EntryKind::Blob => false,
            EntryKind::BlobExecutable => true,
            EntryKind::Link | EntryKind::Commit => {
                leave_out(path);
                continue;
            }
        };
        // Such as one with a colon, which not every computer can have.
        if inside(path).is_err() {
            leave_out(path);
            continue;
        }
        let blob = repository.find_object(file.oid).map_err(failed)?;
        to.write(path, blob.data.as_slice(), is_program, &mut used)?;
    }
    Ok(())
}

/// The full name of each tag and branch called `reference`, and its commit.
fn find(connection: &Connection, reference: &str) -> Result<Vec<(String, ObjectId)>, String> {
    let names = if reference.starts_with("refs/tags/") || reference.starts_with("refs/heads/") {
        vec![reference.to_owned()]
    } else {
        vec![
            format!("refs/tags/{reference}"),
            format!("refs/heads/{reference}"),
        ]
    };
    // It would otherwise be a pattern, or something to leave out.
    if names
        .iter()
        .any(|name| gix::refs::FullName::try_from(name.as_str()).is_err())
    {
        return Err(format!("{reference:?} cannot be a tag or branch"));
    }
    connection.look_up(&names)
}

type Session<'a, 'auth, 'repository> =
    gix::remote::Connection<'a, 'auth, 'repository, Box<dyn Transport + Send>>;

/// A repository on this computer to fetch into, and where to fetch from.
struct Connection<'a> {
    repository: Repository,
    address: &'a Address,
    token: Option<String>,
}

impl<'a> Connection<'a> {
    fn new(folder: &Path, address: &'a Address) -> Result<Self, String> {
        // Without the settings of the user's Git, which could name programs to run and addresses to use instead.
        let options = open::Options::isolated();
        let made = gix::ThreadSafeRepository::init_opts(
            folder,
            create::Kind::Bare,
            create::Options::default(),
            options,
        );
        Ok(Self {
            repository: made.map_err(|error| causes(&error))?.to_thread_local(),
            address,
            token: token(address.host()),
        })
    }

    fn look_up(&self, names: &[String]) -> Result<Vec<(String, ObjectId)>, String> {
        let remote = self.remote(names)?;
        self.with(&remote, |connection| {
            let (map, _) = connection.ref_map(Discard, ref_map::Options::default())?;
            let found = map.mappings.iter().filter_map(|mapping| {
                let name = mapping.remote.as_name()?.to_string();
                let commit = mapping.remote.peeled_id().or(mapping.remote.as_id())?;
                Some((name, commit.to_owned()))
            });
            Ok(found.collect())
        })
    }

    fn fetch(&self, names: &[String], is_shallow: bool) -> Result<(), String> {
        let remote = self.remote(names)?;
        self.with(&remote, |connection| {
            let mut fetch = connection.prepare_fetch(Discard, ref_map::Options::default())?;
            if is_shallow {
                fetch = fetch.with_shallow(Shallow::DepthAtRemote(std::num::NonZeroU32::MIN));
            }
            fetch.receive(Discard, &AtomicBool::new(false)).map(drop)
        })
    }

    /// Runs `work` on a connection of its own, with the user's token if the repository asks for one.
    fn with<T>(
        &self,
        remote: &Remote,
        work: impl FnOnce(Session) -> gix::Result<T>,
    ) -> Result<T, String> {
        let address = self.address;
        let mut certificates = Some(certificates()?);
        let https = http::reqwest::Options {
            configure_client: Some(Box::new(move |builder| {
                Ok(set_up(builder, certificates.take().unwrap_or_default()))
            })),
            configure_request: None,
        };
        let options = http::Options {
            follow_redirects: FollowRedirects::Initial,
            backend: Some(Arc::new(std::sync::Mutex::new(https))),
            ..http::Options::default()
        };
        let is_refused = AtomicBool::new(false);
        let answer = |action| {
            // It says afterwards whether to keep them.
            let is_accepted = matches!(action, credentials::helper::Action::Store(_));
            is_refused.store(!is_accepted, Ordering::Relaxed);
            Ok(self.credentials(action))
        };
        let connection = remote
            .connect(Direction::Fetch)
            .map_err(|error| causes(&error))?;
        let connection = connection
            .with_credentials(answer)
            .with_transport_options(Box::new(options));
        work(connection).map_err(|error| {
            let variable = token_variable(address.host());
            match (&self.token, is_refused.load(Ordering::Relaxed)) {
                (None, true) => format!(
                    "{address} does not exist or is private; for a private one, put an access token in {variable}"
                ),
                (Some(_), true) => {
                    format!("{address} does not exist, or the token in {variable} may not read it")
                }
                (_, false) => format!("cannot fetch from {address}: {}", causes(&error)),
            }
        })
    }

    fn credentials(
        &self,
        action: credentials::helper::Action,
    ) -> Option<credentials::protocol::Outcome> {
        let credentials::helper::Action::Get(context) = action else {
            return None;
        };
        // Not for another host, which the repository's may have sent us to.
        let url = context.url.as_ref()?.to_string();
        let is_same = Address::parse(&url).is_ok_and(|asker| asker.host() == self.address.host());
        let token = self.token.clone().filter(|_| is_same)?;
        Some(credentials::protocol::Outcome {
            credentials: gix::sec::identity::Credentials::UsernamePassword {
                username: USER.into(),
                password: token,
                oauth_refresh_token: None,
            },
            next: context.into(),
        })
    }

    fn remote(&self, names: &[String]) -> Result<Remote<'_>, String> {
        // Only a pattern needs a name here too, and is only looked up: two names may be the same file on this disk.
        let specs = names.iter().map(|name| {
            if name.contains('*') {
                format!("{name}:{name}")
            } else {
                name.clone()
            }
        });
        let specs: Vec<_> = specs.collect();
        let remote = self.repository.remote_at(self.address.to_string());
        let remote = remote.and_then(|remote| {
            let specs = specs.iter().map(String::as_str);
            let remote = remote.with_fetch_tags(Tags::None);
            remote.with_refspecs(specs, Direction::Fetch)
        });
        remote.map_err(|error| causes(&error))
    }
}
