mod collect;
mod gallery;
mod photo;
mod storage;

use std::path::PathBuf;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Build shareable proofs with a separate, private originals.json map.
    Build {
        /// Flat folder of JPEG, PNG and WebP files.
        source: PathBuf,
        /// New folder outside the source. Its parent must already exist.
        output: PathBuf,
        /// Public gallery heading.
        #[arg(long, default_value = "Photo proofs")]
        title: String,
        /// Optional public subtitle, e.g. "Ceramics / Studio series".
        #[arg(long, default_value = "")]
        series: String,
        /// Optional public credit displayed in the Help panel.
        #[arg(long, default_value = "")]
        credit: String,
    },
    /// Resolve a client JSON export and copy verified originals into a new folder.
    Collect {
        /// Original photo folder, with files unchanged since the build.
        source: PathBuf,
        /// Private originals.json produced by build.
        map: PathBuf,
        /// Returned client choices JSON.
        choices: PathBuf,
        /// New, private folder for selected originals and a review report.
        output: PathBuf,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Build {
            source,
            output,
            title,
            series,
            credit,
        } => {
            ensure!(
                !title.trim().is_empty(),
                "the gallery title cannot be blank"
            );
            ensure!(
                title.chars().count() <= 150 && series.chars().count() <= 150,
                "title and series are limited to 150 characters each"
            );
            ensure!(
                credit.chars().count() <= 400,
                "credit is limited to 400 characters"
            );
            let count =
                gallery::build(&source, &output, title.trim(), series.trim(), credit.trim())?;
            println!(
                "Built {count} proofs. Share only the gallery folder at {}.",
                output.join("gallery").display()
            );
            println!("Keep originals.json private for the collect command.");
        }
        Command::Collect {
            source,
            map,
            choices,
            output,
        } => {
            let count = collect::collect(&source, &map, &choices, &output)
                .context("could not collect choices")?;
            println!(
                "Copied {count} originals and wrote review.json to {}. Keep this folder private.",
                output.display()
            );
        }
    }
    Ok(())
}
