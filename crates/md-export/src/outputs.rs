//! Writes what conversions made: all of it or nothing.

use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

use md_export_core::{Drawn, page_names};

use crate::{
    Failure,
    config::shown,
    convert::{Earlier, Written},
};

/// Refuses to replace an input, or an output that is as new. `earlier` holds what earlier jobs wrote.
pub(crate) fn check_outputs(
    inputs: &HashSet<PathBuf>,
    earlier: &HashSet<PathBuf>,
    outputs: &[PathBuf],
) -> Result<(), String> {
    let mut seen = HashSet::new();
    for output in outputs {
        let Ok(real) = output.canonicalize() else {
            continue; // not there yet
        };
        let output = shown(output);
        if inputs.contains(&real) {
            return Err(format!("{output} would overwrite itself"));
        }
        if earlier.contains(&real) {
            return Err(format!("{output} is the output of an earlier job"));
        }
        if !seen.insert(real) {
            return Err(format!("{output} is a link to another output"));
        }
    }
    Ok(())
}

/// Each file of what was drawn, and its name, which two cannot share.
pub(crate) fn each_file(
    outputs: impl Iterator<Item = PathBuf>,
    drawn: Vec<Drawn>,
) -> Result<(Vec<PathBuf>, Vec<Vec<u8>>), String> {
    let mut names = vec![];
    let mut files = vec![];
    for (output, drawn) in outputs.zip(drawn) {
        match drawn {
            Drawn::File(file) => {
                names.push(output);
                files.push(file);
            }
            Drawn::Pages(pages) => {
                names.extend(page_names(&output, pages.len()));
                files.extend(pages);
            }
        }
    }
    // Some systems take names in any case as the same.
    let key = |name: &Path| name.to_string_lossy().to_lowercase();
    let mut seen = HashSet::new();
    if let Some(name) = names.iter().find(|name| !seen.insert(key(name))) {
        return Err(format!("two documents would both make {}", shown(name)));
    }
    let folders = names.iter().flat_map(|name| name.ancestors().skip(1));
    match folders
        .into_iter()
        .find(|folder| seen.contains(&key(folder)))
    {
        Some(folder) => Err(format!(
            "{} would be both a file and a directory",
            shown(folder)
        )),
        None => Ok((names, files)),
    }
}

/// Replaces no earlier output until all the new ones are on the disk, and puts them back if one cannot be replaced.
pub(crate) fn write_all(outputs: &[PathBuf], data: &[Vec<u8>]) -> Result<(), Failure> {
    let mut made = vec![];
    let mut earlier = vec![];
    let done = replace(outputs, data, &mut made, &mut earlier);
    if done.is_err() {
        earlier.into_iter().rev().for_each(Earlier::restore);
        for folder in made.iter().rev() {
            _ = fs::remove_dir(folder); // unless something else is in it by now
        }
    }
    done
}

fn replace(
    outputs: &[PathBuf],
    data: &[Vec<u8>],
    made: &mut Vec<PathBuf>,
    earlier: &mut Vec<Earlier>,
) -> Result<(), Failure> {
    let fail =
        |output: &Path, error: io::Error| Failure::Document(format!("{}: {error}", shown(output)));
    let mut written = vec![];
    for (output, data) in outputs.iter().zip(data) {
        let folder = output.parent().unwrap_or(Path::new(""));
        let missing = folder.ancestors().take_while(|folder| !folder.exists());
        let missing: Vec<_> = missing.map(Path::to_owned).collect();
        made.extend(missing.into_iter().rev());
        let new = fs::create_dir_all(folder).and_then(|()| Written::new(output, data));
        written.push(new.map_err(|error| fail(output, error))?);
    }
    for (output, written) in outputs.iter().zip(written) {
        let kept = written.earlier().map_err(|error| fail(output, error))?;
        written.finish().map_err(|error| fail(output, error))?;
        earlier.extend(kept);
    }
    Ok(())
}
