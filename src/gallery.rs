use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{
    photo,
    storage::{Job, write_report},
};

pub const MAX_PHOTOS: usize = 5_000;
pub const VERSION: u8 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Original {
    pub filename: String,
    pub sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub version: u8,
    pub gallery: String,
    // A proof's one-based number is its only public identifier.
    pub originals: Vec<Original>,
}

#[derive(Serialize)]
struct PublicGallery<'a> {
    gallery: &'a str,
    count: usize,
    title: &'a str,
    series: &'a str,
    credit: &'a str,
}

fn list(source: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for item in fs::read_dir(source)? {
        let entry = item?;
        let kind = entry.file_type()?;
        if kind.is_dir() || !photo::supported(&entry.path()) {
            continue;
        }
        ensure!(
            kind.is_file(),
            "expected a regular photo file at {}",
            entry.path().display()
        );
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("use UTF-8 filenames"))?;
        names.push(name);
        ensure!(
            names.len() <= MAX_PHOTOS,
            "split the collection into folders of at most {MAX_PHOTOS} photos"
        );
    }
    ensure!(
        !names.is_empty(),
        "no JPEG, PNG or WebP photos found directly in the source folder"
    );
    names.sort_unstable();
    Ok(names)
}

pub fn build(
    source: &Path,
    output: &Path,
    title: &str,
    series: &str,
    credit: &str,
) -> Result<usize> {
    let job = Job::start(source, output)?;
    let names = list(&job.source)?;
    let count = names.len();
    let gallery = job.stage.path().join("gallery");
    fs::create_dir(&gallery)?;
    fs::create_dir(gallery.join("proofs"))?;
    fs::create_dir(gallery.join("thumbs"))?;

    let mut originals = Vec::with_capacity(count);
    for (index, filename) in names.into_iter().enumerate() {
        let sha256 = photo::render(&job.source.join(&filename), &gallery, index + 1)
            .with_context(|| format!("could not render {filename:?}"))?;
        originals.push(Original { filename, sha256 });
    }

    // Independent builds cannot accidentally reuse one another's selections.
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce)?;
    let id = format!("{:032x}", u128::from_be_bytes(nonce));
    let public = PublicGallery {
        gallery: &id,
        count,
        title,
        series,
        credit,
    };
    // A local script works from file://, where fetch("gallery.json") may fail.
    let data = format!("const album = {};\n", serde_json::to_string(&public)?);
    fs::write(gallery.join("album.js"), data)?;
    for (name, contents) in [
        ("index.html", include_str!("../web/index.html")),
        ("gallery.css", include_str!("../web/gallery.css")),
        ("gallery.js", include_str!("../web/gallery.js")),
        ("mark.svg", include_str!("../web/mark.svg")),
    ] {
        fs::write(gallery.join(name), contents)?;
    }
    let map = Map {
        version: VERSION,
        gallery: id,
        originals,
    };
    write_report(&job.stage.path().join("originals.json"), &map)?;
    job.publish("originals.json", "gallery")?;
    Ok(count)
}
