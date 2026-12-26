use std::{
    io::{Cursor, Read},
    path::PathBuf,
};

use flate2::read::GzDecoder;
use tar::EntryType;
use tracing::warn;
use zip::ZipArchive;

use crate::folder::Folder;

/// Unpacks an archive into a new directory, by the ending of its name.
///
/// # Errors
/// If it is not an archive, or would write anywhere else.
pub fn unpack_new(name: &str, data: &[u8], to: PathBuf) -> Result<(), String> {
    unpack(name, data, &Folder::new(to), &[])
}

/// Unpacks an archive over what is in `to`, apart from the files at its top that are in `kept`.
pub(crate) fn unpack(from: &str, data: &[u8], to: &Folder, kept: &[&str]) -> Result<(), String> {
    let name = from.to_ascii_lowercase();
    let mut endings = name.rsplit('.');
    let unpacked = match (endings.next(), endings.next()) {
        (Some("zip"), _) => unzip(data, to, kept),
        (Some("tgz"), _) | (Some("gz"), Some("tar")) => untar(data, to, kept),
        _ => Err("is not a .zip, .tar.gz or .tgz".into()),
    };
    unpacked.map_err(|error| format!("{from}: {error}"))
}

fn unzip(data: &[u8], to: &Folder, kept: &[&str]) -> Result<(), String> {
    let mut used = 0;
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|error| error.to_string())?;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|error| error.to_string())?;
        if file.is_dir() {
            continue;
        }
        let name = file
            .name()
            .map_err(|error| error.to_string())?
            .replace('\\', "/"); // some tools on Windows write that
        if file.is_symlink() {
            leave_out(&name);
            continue;
        }
        let is_program = file.unix_mode().is_some_and(|mode| mode & 0o111 != 0);
        add(to, &name, file, is_program, kept, &mut used)?;
    }
    Ok(())
}

fn untar(data: &[u8], to: &Folder, kept: &[&str]) -> Result<(), String> {
    let mut used = 0;
    let mut archive = tar::Archive::new(GzDecoder::new(data));
    for file in archive.entries().map_err(|error| error.to_string())? {
        let file = file.map_err(|error| error.to_string())?;
        let name = String::from_utf8_lossy(&file.path_bytes()).into_owned();
        match file.header().entry_type() {
            EntryType::Regular | EntryType::Continuous => {}
            EntryType::Directory => continue,
            _ => {
                leave_out(&name);
                continue;
            }
        }
        let mode = file.header().mode().unwrap_or_default();
        add(to, &name, file, mode & 0o111 != 0, kept, &mut used)?;
    }
    Ok(())
}

fn add(
    to: &Folder,
    name: &str,
    data: impl Read,
    is_program: bool,
    kept: &[&str],
    used: &mut u64,
) -> Result<(), String> {
    // On some systems a name in other letters is the same file.
    let path = crate::folder::inside(name)?;
    if kept.iter().any(|kept| kept.eq_ignore_ascii_case(&path)) {
        return Ok(());
    }
    to.write(&path, data, is_program, used)
}

/// A link could lead anywhere, and Windows has none that everyone may make.
pub(crate) fn leave_out(name: &str) {
    warn!("{name:?} is not an ordinary file, so it was left out");
}
