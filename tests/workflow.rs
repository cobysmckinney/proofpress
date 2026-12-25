use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use image::{ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage, codecs::jpeg::JpegEncoder};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Project(TempDir);

impl Project {
    fn new() -> Self {
        let p = Self(tempfile::tempdir().unwrap());
        fs::create_dir(p.path("photos")).unwrap();
        p
    }

    fn path(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_proofpress"))
            .current_dir(self.0.path())
            .args(arguments)
            .output()
            .unwrap()
    }

    fn success(&self, arguments: &[&str]) {
        let output = self.run(arguments);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn fail(&self, arguments: &[&str], expected: &str) {
        let output = self.run(arguments);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        assert!(
            error.contains(expected),
            "expected {expected:?} in {error:?}"
        );
    }

    fn map(&self) -> Value {
        read_json(&self.path("job/originals.json"))
    }

    fn simple_build(&self) {
        RgbImage::from_pixel(14, 7, Rgb([70, 110, 190]))
            .save(self.path("photos/b.png"))
            .unwrap();
        RgbImage::from_pixel(12, 13, Rgb([90, 65, 153]))
            .save(self.path("photos/a.webp"))
            .unwrap();
        self.success(&["build", "photos", "job"]);
    }

    fn choices(&self, photos: Value) -> Value {
        let choices = json!({"version":1,"gallery":self.map()["gallery"],"photos":photos});
        write_json(&self.path("choices.json"), &choices);
        choices
    }
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn write_json(path: &Path, value: &Value) {
    fs::write(path, serde_json::to_vec(value).unwrap()).unwrap();
}

const COLLECT: &[&str] = &[
    "collect",
    "photos",
    "job/originals.json",
    "choices.json",
    "results",
];

#[test]
fn deployed_gallery_uses_the_same_browser_code_as_the_cli() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["gallery.css", "gallery.js", "index.html", "mark.svg"] {
        assert_eq!(
            fs::read_to_string(repo.join("web").join(file)).unwrap(),
            fs::read_to_string(repo.join("docs").join(file)).unwrap(),
            "refresh the demo copy of {file}"
        );
    }
    assert!(!repo.join("docs/originals.json").exists());
}

#[test]
fn rotates_exif_and_omits_private_metadata_and_filenames() {
    let p = Project::new();
    let source = p.path("photos/PII_CLIENT_É_2026.JPG");
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new(&mut bytes);
    // Little-endian TIFF, one orientation tag (6 = rotate 90 degrees CW).
    let mut exif = vec![
        73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ];
    exif.extend_from_slice(b"GPS_PRIVATE_TEST_TOKEN");
    encoder.set_exif_metadata(exif).unwrap();
    encoder
        .encode_image(&RgbImage::from_fn(40, 20, |x, _| {
            if x < 20 {
                Rgb([220, 0, 0])
            } else {
                Rgb([0, 0, 215])
            }
        }))
        .unwrap();
    assert!(bytes.windows(4).any(|w| w == b"Exif"));
    fs::write(&source, &bytes).unwrap();
    p.success(&[
        "build",
        "photos",
        "job",
        "--title",
        "Café 'A' \"B\" <script> & C",
    ]);
    assert_eq!(fs::read(source).unwrap(), bytes);
    let map = p.map();
    assert_eq!(map["originals"][0]["filename"], "PII_CLIENT_É_2026.JPG");
    let hash = map["originals"][0]["sha256"].as_str().unwrap();
    assert_eq!(hash.len(), 64);
    for folder in ["thumbs", "proofs"] {
        let path = p.path(&format!("job/gallery/{folder}/001.jpg"));
        let pixels = image::open(&path).unwrap().into_rgb8();
        assert_eq!(pixels.dimensions(), (20, 40));
        assert!(pixels.get_pixel(10, 5)[0] > 180);
        assert!(pixels.get_pixel(10, 35)[2] > 180);
        assert!(!fs::read(path).unwrap().windows(4).any(|w| w == b"Exif"));
    }
    fn inspect(folder: &Path, private: &[&str]) {
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                inspect(&path, private);
            } else {
                let bytes = fs::read(&path).unwrap();
                for secret in private {
                    assert!(!path.to_string_lossy().contains(secret));
                    assert!(!bytes.windows(secret.len()).any(|w| w == secret.as_bytes()));
                }
            }
        }
    }
    inspect(
        &p.path("job/gallery"),
        &["PII_CLIENT_", "GPS_PRIVATE_TEST_TOKEN", hash],
    );
}

#[test]
fn flattens_transparency_and_bounds_derivatives_without_enlarging_small_photos() {
    let p = Project::new();
    RgbaImage::from_pixel(2000, 100, Rgba([240, 0, 1, 0]))
        .save(p.path("photos/01.png"))
        .unwrap();
    RgbImage::new(9, 4).save(p.path("photos/02.webp")).unwrap();
    fs::create_dir(p.path("photos/nested")).unwrap();
    fs::write(p.path("photos/nested/private.jpg"), b"ignored").unwrap();
    fs::write(p.path("photos/notes.txt"), b"ignored").unwrap();
    p.success(&["build", "photos", "job"]);
    assert_eq!(p.map()["originals"].as_array().unwrap().len(), 2);
    for (folder, size) in [("thumbs", (640, 32)), ("proofs", (1800, 90))] {
        let proof = image::open(p.path(&format!("job/gallery/{folder}/001.jpg")))
            .unwrap()
            .into_rgb8();
        assert_eq!(proof.dimensions(), size);
        assert!(proof.get_pixel(2, 2).0.iter().all(|v| *v > 250));
        assert_eq!(
            image::image_dimensions(p.path(&format!("job/gallery/{folder}/002.jpg"))).unwrap(),
            (9, 4)
        );
    }
}

#[test]
fn collect_copies_only_selected_originals_and_preserves_other_feedback() {
    let p = Project::new();
    p.simple_build();
    p.choices(json!([
        {"id":2,"selected":true,"note":"A print ➁\nfor the kitchen"},
        {"id":1,"selected":false,"note":"More contrast?"}
    ]));
    p.success(COLLECT);
    p.fail(
        &[
            "collect",
            "photos",
            "job/originals.json",
            "choices.json",
            "job/gallery/thumbs/output",
        ],
        "outside existing Proofpress galleries",
    );
    let report = read_json(&p.path("results/review.json"));
    assert_eq!(report[0]["filename"], "b.png");
    assert_eq!(report[0]["note"], "A print ➁\nfor the kitchen");
    assert_eq!(report[1]["filename"], "a.webp");
    assert!(!p.path("results/selected/a.webp").exists());
    assert_eq!(
        fs::read(p.path("results/selected/b.png")).unwrap(),
        fs::read(p.path("photos/b.png")).unwrap()
    );
    p.fail(COLLECT, "output already exists");
}

#[test]
fn refuses_nested_or_existing_targets_and_unreadable_images() {
    let p = Project::new();
    p.fail(&["build", "photos", "job"], "no JPEG");
    p.fail(&["build", "photos", "photos/new"], "outside the source");
    p.fail(&["build", "photos", "missing/job"], "parent folder");
    p.fail(
        &["build", "photos", "job", "--title", "  "],
        "cannot be blank",
    );
    fs::write(p.path("taken"), b"preserved").unwrap();
    p.fail(&["build", "photos", "taken"], "output already exists");
    assert_eq!(fs::read(p.path("taken")).unwrap(), b"preserved");
    RgbImage::new(5, 5).save(p.path("photos/a.png")).unwrap();
    fs::write(p.path("photos/z.jpg"), b"not an image").unwrap();
    p.fail(&["build", "photos", "job"], "could not render");
    assert!(!p.path("job").exists());
    fs::remove_file(p.path("photos/z.jpg")).unwrap();
    RgbImage::new(20_001, 1)
        .save(p.path("photos/wide.png"))
        .unwrap();
    p.fail(&["build", "photos", "job"], "could not render");
    assert!(!p.path("job").exists());
}

#[test]
fn rejects_foreign_duplicate_out_of_range_or_path_bearing_client_input() {
    let p = Project::new();
    p.simple_build();
    let choice = json!({"id":1,"selected":true,"note":""});
    p.choices(json!([choice]));
    p.success(&["build", "photos", "other"]);
    p.fail(
        &[
            "collect",
            "photos",
            "other/originals.json",
            "choices.json",
            "results",
        ],
        "another gallery",
    );
    for (photos, error) in [
        (json!([choice, choice]), "duplicate proof ID"),
        (
            json!([{"id":0,"selected":true,"note":""}]),
            "unknown proof ID",
        ),
        (
            json!([{"id":3,"selected":true,"note":""}]),
            "unknown proof ID",
        ),
        (
            json!([{"id":1,"selected":true,"note":"","filename":"../other"}]),
            "unknown field",
        ),
        (
            json!([{"id":1,"selected":true,"note":"a".repeat(601)}]),
            "exceeds 600",
        ),
        (
            json!([{"id":1,"selected":false,"note":" "}]),
            "empty choice",
        ),
        (json!([]), "invalid number of choices"),
    ] {
        p.choices(photos);
        p.fail(COLLECT, error);
        assert!(!p.path("results").exists());
    }
}

#[test]
fn collect_never_publishes_partial_results_for_changed_or_unsafe_originals() {
    let p = Project::new();
    p.simple_build();
    p.choices(json!([
        {"id":1,"selected":true,"note":""},
        {"id":2,"selected":true,"note":""}
    ]));
    fs::write(p.path("photos/b.png"), b"altered").unwrap();
    p.fail(COLLECT, "changed since the build");
    assert!(!p.path("results").exists());
    let mut map = p.map();
    map["originals"][1]["filename"] = json!("../b.png");
    write_json(&p.path("job/originals.json"), &map);
    p.fail(COLLECT, "invalid filename");
    assert!(!p.path("results").exists());
}

#[cfg(any(unix, windows))]
#[test]
fn rejects_symbolic_links_in_the_source() {
    #[cfg(unix)]
    use std::os::unix::fs::symlink as symlink_file;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file;

    let p = Project::new();
    RgbImage::new(3, 3).save(p.path("outside.png")).unwrap();
    let result = symlink_file(p.path("outside.png"), p.path("photos/link.png"));
    #[cfg(windows)]
    if result
        .as_ref()
        .is_err_and(|e| e.raw_os_error() == Some(1314))
    {
        // Creating a symlink can require Developer Mode on Windows.
        return;
    }
    result.unwrap();
    p.fail(&["build", "photos", "job"], "regular photo file");
    assert!(!p.path("job").exists());
}
