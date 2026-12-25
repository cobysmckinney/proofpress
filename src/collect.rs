use std::{collections::HashSet, ffi::OsStr, fs::File, io::Write, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{
    gallery::{MAX_PHOTOS, Map, VERSION},
    photo::{read_original, supported},
    storage::{Job, read_json, write_report},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choices {
    version: u8,
    gallery: String,
    photos: Vec<Choice>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    id: usize,
    selected: bool,
    note: String,
}

#[derive(Serialize)]
struct Review<'a> {
    filename: &'a str,
    #[serde(flatten)]
    choice: Choice,
}

pub fn collect(source: &Path, map: &Path, choices: &Path, output: &Path) -> Result<usize> {
    let map: Map = read_json(map)?;
    let choices: Choices = read_json(choices)?;
    ensure!(
        map.version == VERSION && choices.version == VERSION,
        "unsupported file version"
    );
    ensure!(
        map.gallery.len() == 32 && map.gallery == choices.gallery,
        "choices belong to another gallery"
    );
    ensure!(
        (1..=MAX_PHOTOS).contains(&map.originals.len()),
        "invalid map size"
    );
    ensure!(
        (1..=map.originals.len()).contains(&choices.photos.len()),
        "invalid number of choices"
    );

    let job = Job::start(source, output)?;
    let selected = job.stage.path().join("selected");
    std::fs::create_dir(&selected)?;
    let mut seen = HashSet::new();
    let mut report = Vec::new();
    let mut count = 0;
    for choice in choices.photos {
        let id = choice.id;
        ensure!(
            (1..=map.originals.len()).contains(&id),
            "unknown proof ID {id}"
        );
        ensure!(seen.insert(id), "duplicate proof ID {id}");
        ensure!(
            choice.note.encode_utf16().count() <= 600,
            "note exceeds 600 characters for {id}"
        );
        ensure!(
            choice.selected || !choice.note.trim().is_empty(),
            "empty choice for {id}"
        );

        // The client can supply only a number. Even the private map may only
        // refer to a single filename directly under the supplied source.
        let original = &map.originals[id - 1];
        let filename = &original.filename;
        let path = Path::new(filename);
        ensure!(
            path.file_name() == Some(OsStr::new(filename)) && supported(path),
            "invalid filename in private map"
        );
        #[cfg(windows)]
        ensure!(!filename.contains(':'), "invalid filename in private map");
        let (bytes, hash) = read_original(&job.source.join(filename))
            .with_context(|| format!("cannot read original for proof {id:03}"))?;
        ensure!(
            hash == original.sha256,
            "original for proof {id:03} changed since the build"
        );
        if choice.selected {
            File::create_new(selected.join(filename))?.write_all(&bytes)?;
            count += 1;
        }
        report.push(Review { filename, choice });
    }
    write_report(&job.stage.path().join("review.json"), &report)?;
    job.publish("review.json", "selected")?;
    Ok(count)
}
