use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use tempfile::TempDir;

/// Build in a sibling staging directory. Only reserve the final folder when
/// every image has succeeded. create_dir is also our no-overwrite check.
pub struct Job {
    pub source: PathBuf,
    pub stage: TempDir,
    target: PathBuf,
}

impl Job {
    pub fn start(source: &Path, target: &Path) -> Result<Self> {
        let source = source.canonicalize().context("cannot open source folder")?;
        ensure!(source.is_dir(), "source must be a folder");
        let name = target
            .file_name()
            .context("output must name a new folder")?;
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .context("the output parent folder must exist")?;
        ensure!(
            !parent.starts_with(&source),
            "output must be outside the source folder"
        );
        // Catch an accidental private export into a gallery being shared.
        ensure!(
            !parent.ancestors().any(|dir| dir.join("album.js").is_file()
                && dir.join("gallery.js").is_file()
                && dir.join("index.html").is_file()),
            "keep private output outside existing Proofpress galleries"
        );
        let target = parent.join(name);
        ensure!(
            !target.try_exists()?,
            "output already exists. Choose a new folder"
        );
        let stage = tempfile::Builder::new()
            .prefix(".proofpress-")
            .tempdir_in(parent)?;
        Ok(Self {
            source,
            stage,
            target,
        })
    }

    pub fn publish(self, report: &str, folder: &str) -> Result<()> {
        fs::create_dir(&self.target).context("cannot reserve a new output folder")?;
        // The report goes first, so an interrupted build never exposes a
        // working gallery without its corresponding private map.
        for name in [report, folder] {
            fs::rename(self.stage.path().join(name), self.target.join(name)).context(
                "could not finish the move. Check the output folder for partial results",
            )?;
        }
        Ok(())
    }
}

pub fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let metadata = path.symlink_metadata()?;
    ensure!(
        metadata.is_file(),
        "expected a regular file, not a link or folder"
    );
    ensure!(metadata.len() <= limit, "file exceeds {} MiB", limit >> 20);
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "file grew beyond the size limit"
    );
    Ok(bytes)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes =
        read_limited(path, 32 << 20).with_context(|| format!("cannot read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("invalid JSON in {}", path.display()))
}

pub fn write_report(path: &Path, report: &impl Serialize) -> Result<()> {
    fs::write(path, serde_json::to_vec_pretty(report)?)?;
    Ok(())
}
