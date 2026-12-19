#![cfg(feature = "pvec-raster")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_facade::{Bounds2, Curve, EntityId, Manifest, PvecWriter};
use pvec_geometry::{Point2, Polyline};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(args)
        .output()
        .expect("viprs must spawn")
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("the process must exit normally")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-spill-198-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drawing(dir: &Path) -> PathBuf {
    let mut w = PvecWriter::new(Manifest {
        metres_per_unit: 1.0,
        bounds: Bounds2 {
            min: [0.0, 0.0],
            max: [4000.0, 4000.0],
        },
        capabilities: Vec::new(),
        producer_id: "viprs-cli-198".into(),
        producer_version: "1".into(),
    })
    .unwrap();
    for (i, y) in [(0u32, 10.0), (1, 20.0)] {
        let line = Polyline::new(vec![
            Point2 { x: 0.0, y },
            Point2 { x: 400.0, y },
            Point2 {
                x: 400.0,
                y: y + 300.0,
            },
        ])
        .unwrap();
        w.push(EntityId::new(i).unwrap(), &Curve::Polyline(line))
            .unwrap();
    }
    let path = dir.join("drawing.pvec");
    std::fs::write(&path, w.finish().unwrap()).unwrap();
    path
}

fn scan(dir: &Path) -> PathBuf {
    let path = dir.join("scan.png");
    let out = run(&["test-image", s(&path), "--width", "700", "--height", "500"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    path
}

fn pyramid(dir: &Path, out_name: &str, extra: &[&str]) -> (Output, PathBuf) {
    let out_path = dir.join(out_name);
    let input = dir.join("scan.png");
    let drawing = dir.join("drawing.pvec");
    let mut args = vec![
        "pyramid",
        s(&input),
        s(&out_path),
        "--storage",
        "pvec",
        "--pvec-into",
        s(&drawing),
        "--pixel-to-source",
        "1,0,0,-1,0,500",
    ];
    args.extend_from_slice(extra);
    (run(&args), out_path)
}

fn fixture(tag: &str) -> PathBuf {
    let dir = scratch(tag);
    scan(&dir);
    drawing(&dir);
    dir
}

fn entries(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_spill_flags_parse_only_with_storage_pvec() {
    let dir = fixture("parse");
    let spill = dir.join("spill");
    std::fs::create_dir(&spill).unwrap();
    for extra in [["--storage", "directory"], ["--storage", "pmtiles"]] {
        let tiles = dir.join("tiles");
        let out = run(&[
            "pyramid",
            s(&dir.join("scan.png")),
            s(&tiles),
            extra[0],
            extra[1],
            "--spill-dir",
            s(&spill),
            "--spill-budget",
            "4096",
        ]);
        assert_eq!(code(&out), 2, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("--spill-dir only applies to --storage pvec"),
            "{}",
            stderr(&out)
        );
        assert!(!tiles.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_two_spill_flags_need_each_other_and_the_budget_is_positive() {
    let dir = fixture("pairing");
    let spill = dir.join("spill");
    std::fs::create_dir(&spill).unwrap();
    for (extra, message) in [
        (
            vec!["--spill-dir", s(&spill)],
            "required arguments were not provided",
        ),
        (
            vec!["--spill-budget", "4096"],
            "required arguments were not provided",
        ),
        (
            vec!["--spill-dir", s(&spill), "--spill-budget", "0"],
            "invalid value",
        ),
    ] {
        let (out, written) = pyramid(&dir, "out.pvec", &extra);
        assert_eq!(code(&out), 2, "{extra:?}: {}", stderr(&out));
        assert!(
            stderr(&out).contains(message),
            "{extra:?}: {}",
            stderr(&out)
        );
        assert!(!written.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_spilling_run_writes_the_same_bytes_and_leaves_the_spill_root_empty() {
    let dir = fixture("same-bytes");
    let spill = dir.join("spill");
    std::fs::create_dir(&spill).unwrap();
    let (plain, plain_out) = pyramid(&dir, "plain.pvec", &[]);
    assert_eq!(code(&plain), 0, "{}", stderr(&plain));
    let (spilled, spilled_out) = pyramid(
        &dir,
        "spilled.pvec",
        &["--spill-dir", s(&spill), "--spill-budget", "4096"],
    );
    assert_eq!(code(&spilled), 0, "{}", stderr(&spilled));
    assert_eq!(
        std::fs::read(plain_out).unwrap(),
        std::fs::read(spilled_out).unwrap()
    );
    assert_eq!(entries(&spill), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_spilling_run_leaves_the_spill_root_empty_and_no_output() {
    let dir = fixture("failed");
    let spill = dir.join("spill");
    std::fs::create_dir(&spill).unwrap();
    std::fs::write(dir.join("scan.png"), b"not a png").unwrap();
    let (out, written) = pyramid(
        &dir,
        "out.pvec",
        &["--spill-dir", s(&spill), "--spill-budget", "4096"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!written.exists());
    assert_eq!(entries(&spill), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_run_that_fails_at_the_last_step_leaves_the_spill_root_empty() {
    let dir = fixture("late-failure");
    let spill = dir.join("spill");
    std::fs::create_dir(&spill).unwrap();
    let (out, written) = pyramid(
        &dir,
        "no-such-dir/out.pvec",
        &["--spill-dir", s(&spill), "--spill-budget", "4096"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!written.exists());
    assert_eq!(entries(&spill), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_or_unusable_spill_dir_exits_1_and_names_it() {
    let dir = fixture("missing");
    let missing = dir.join("no-such-dir");
    let (out, written) = pyramid(
        &dir,
        "out.pvec",
        &["--spill-dir", s(&missing), "--spill-budget", "4096"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(s(&missing)), "{}", stderr(&out));
    assert!(!written.exists());
    assert!(!missing.exists());

    let file = dir.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    let (out, written) = pyramid(
        &dir,
        "out2.pvec",
        &["--spill-dir", s(&file), "--spill-budget", "4096"],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(s(&file)), "{}", stderr(&out));
    assert!(!written.exists());
    let _ = std::fs::remove_dir_all(dir);
}
