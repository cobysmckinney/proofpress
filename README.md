# Proofpress

Turn a folder of photographs into an offline client gallery. Get a small JSON file back, then collect the selected originals without matching filenames by hand.

**[Try the live gallery](https://cobysmckinney.github.io/proofpress/)** · [View a printed contact sheet](media/contact-sheet.pdf) · [See the review screen](media/review.png)

[![Still Forms gallery with a three-column grid of numbered ceramics proofs](media/gallery.png)](https://cobysmckinney.github.io/proofpress/)

## Try the complete workflow

Install a current stable Rust toolchain and Git. From a terminal, run

```sh
git clone https://github.com/cobysmckinney/proofpress.git
cd proofpress
cargo install --locked --path .
proofpress build docs/proofs album --title "Still Forms" --series "Ceramics / Studio series"
```

The example uses the twelve synthetic JPEGs in this repository. For your own shoot, replace `docs/proofs` in both commands with your source folder. Choose new output directories for each run. Their parent folders must already exist.

1. Open **`album/gallery/index.html`** in a modern browser. Each build has a new ID, so use this local gallery for the rest of the example.
2. Select two photos with the heart buttons. Open a third photo and leave a note. Check the **Selected** filter, or use **Print sheet** to print the current view.
3. Choose **Export choices → Download JSON**. Save the download as `choices.json` in the project directory. Then run

```sh
proofpress collect docs/proofs album/originals.json choices.json results
```

The two selected JPEGs appear in `results/selected/`. The private `results/review.json` matches the proof numbers to their original filenames and includes the note on the third photo. The source files stay untouched.

## Working with a client

| File or folder | How to use it |
| --- | --- |
| `album/gallery/` | Share this folder alone. Zip it for transfer, then have the client extract it before opening `index.html`. |
| `album/originals.json` | Keep this private. It maps proof numbers to original filenames and SHA-256 digests. |
| `proofpress-xxxxxxxx.json` | The client returns this file. Use its path in the `collect` command. |
| `results/` | Keep the collected originals and review report private. The originals retain all their metadata. |

Use `--title`, `--series` and `--credit` for public text. The credit appears in **Help**. The image viewer supports **←**, **→**, **S** to toggle a selection and **Esc** to close. Each photo accepts a note of up to 600 UTF-16 code units.

The gallery works from disk without an account, a web server or a JavaScript install. It attempts to save feedback in browser storage, which can be cleared, disabled or specific to the file location. **Export before closing** and use **Help → Load JSON** to resume in the same gallery. CSV exports are available for spreadsheets. JSON preserves multiline notes and is the format for importing and collecting.

## Design and limits

- **Separate public and private data.** Rust embeds the HTML, CSS, JavaScript and icon in one executable. Public data contains just the labels, photo count and a random gallery ID. The gallery makes no external service requests. The hosted demo is public, and anyone with a gallery can copy its previews. Use a trusted transfer method for client work.
- **Render once, in filename order.** Proofpress scans a single directory, sorts UTF-8 filenames lexicographically and processes one image at a time. It supports JPEG, PNG and WebP stills, up to 5,000 files per build, 128 MiB per file, 20,000 pixels per side and 55 megapixels. Decoder memory limits may reject a large image earlier. Export RAW, HEIC and animated media to stills first.
- **Fit the complete frame.** The decoder applies supported EXIF orientation before resizing. Transparency is flattened onto white. A fresh JPEG encoder writes 640-pixel thumbnails and 1,800-pixel previews, measured along the longest edge, without upscaling. EXIF, GPS, XMP and ICC data are omitted. Visible details in the pixels remain. Export to sRGB first for consistent color.
- **Return numbers, never paths.** A client can select only numbered proofs. The collector rejects a mismatched build ID, duplicate or unknown numbers and any changed source it needs to read. It verifies original bytes against the private map before copying. The checks protect against mistakes. Keep the map and source directory under your control.
- **Protect existing work.** Both commands stage files in a temporary directory, then reserve a new destination outside the source and any detected Proofpress gallery. Existing destinations are refused. Check the destination after an interrupted final move.
- **Print carefully.** The sheet uses the current filter and includes notes. Disable browser headers and footers to keep local paths off the page. Review pagination for long notes or large albums.

## Verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The Rust integration tests cover orientation, metadata boundaries, small images, transparency, output safety, invalid inputs and selection recovery. They also check that the published demo uses the same browser files as the CLI.

For optional browser tests, use a recent Node.js installation and Chrome.

```sh
npm install --no-save --no-package-lock playwright@1.66.1 pdfjs-dist@5.4.624
node tests/gallery.cjs
```

The browser suite exercises the local demo at desktop and mobile widths, checks storage failure and JSON recovery, verifies CSV escaping and counts embedded images in full and filtered PDFs. It also accepts the live gallery URL as an argument.

## Project credits

Proofpress is an independent portfolio project built and tested with OpenAI Codex. Codex authored the Rust CLI, browser interface, tests and documentation. The twelve still lifes were generated with OpenAI image generation for this demonstration. They contain no client photography.
