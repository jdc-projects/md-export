//! Checks what a case leaves in directories and zip archives.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek},
    path::Path,
};

use zip::ZipArchive;

use crate::Result;

type Entries = Vec<(String, Vec<u8>)>;

/// Gives every byte of them, for comparing with another run.
pub(crate) fn check(
    folder: &Path,
    expected: &BTreeMap<String, Vec<(String, String)>>,
) -> Result<Vec<Vec<u8>>> {
    let mut all = vec![];
    for (name, expected) in expected {
        let path = folder.join(name);
        let found = if path.is_dir() {
            let mut found = vec![];
            directory(&path, "", &mut found)?;
            found.sort();
            found
        } else {
            all.push(fs::read(&path).map_err(|error| format!("{name}: {error}"))?);
            entries(File::open(&path)?)?
        };
        let names: Vec<_> = found.iter().map(|(name, _)| name).collect();
        if !names
            .iter()
            .copied()
            .eq(expected.iter().map(|(name, _)| name))
        {
            return Err(format!("{name} holds {names:?}").into());
        }
        for ((entry, data), (_, text)) in found.into_iter().zip(expected) {
            let actual = String::from_utf8_lossy(&data);
            if !actual.contains(text) {
                return Err(format!("{entry} in {name} lacks {text:?}:\n{actual:.2000}").into());
            }
            all.push(data);
        }
    }
    Ok(all)
}

fn directory(folder: &Path, at: &str, found: &mut Entries) -> Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = format!("{at}{}", entry.file_name().display());
        if entry.file_type()?.is_dir() {
            directory(&entry.path(), &format!("{name}/"), found)?;
        } else {
            found.push((name, fs::read(entry.path())?));
        }
    }
    Ok(())
}

/// All that a zip archive holds, in order.
pub(crate) fn entries(archive: impl Read + Seek) -> Result<Entries> {
    let mut archive = ZipArchive::new(archive)?;
    let mut found = vec![];
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let mut data = vec![];
        file.read_to_end(&mut data)?;
        let name = file.name()?.into_owned();
        found.push((name, data));
    }
    Ok(found)
}
