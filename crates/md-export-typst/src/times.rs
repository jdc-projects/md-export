//! How long Typst takes for each place in our template, for `mise run profile`.

use std::{
    env,
    fs::File,
    io::{BufWriter, Write},
    num::NonZeroU64,
    path::Path,
    process,
};

use typst::{World, syntax::Span};

use crate::sources::Sources;

/// Does `work`, and writes its times into the folder `$MD_EXPORT_TIMES`, in the form of Chrome's traces, if that is set.
pub(crate) fn record<T>(world: &Sources, work: impl FnOnce() -> T) -> T {
    let Some(folder) = env::var_os("MD_EXPORT_TIMES") else {
        return work();
    };
    typst_timing::enable();
    let done = work();
    typst_timing::disable();
    let path = Path::new(&folder).join(format!("typst-{}.json", process::id()));
    let mut file = BufWriter::new(File::create(path).expect("the folder is there"));
    typst_timing::export_json(&mut file, |span| place(world, span)).expect("it can be written");
    file.flush().expect("it can be written");
    done
}

/// The file and line, or none for what is not of our template.
fn place(world: &Sources, span: NonZeroU64) -> (String, u32) {
    let span = Span::from_raw(span);
    let found = span.id().and_then(|id| {
        let source = world.source(id).ok()?;
        let start = source.find(span)?.offset();
        let line = source.lines().byte_to_line(start)?;
        Some((id.get().vpath().get_with_slash().to_owned(), line))
    });
    let (file, line) = found.unwrap_or_default();
    (file, u32::try_from(line + 1).unwrap_or_default())
}
