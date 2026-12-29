#![cfg(feature = "pvec-convert")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/vector")
        .join(name)
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(args)
        .output()
        .expect("viprs must spawn")
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("the process must exit normally")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "viprs-texts-fills-212-{}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn model(drawing: &str, tag: &str, extra: &[&str]) -> (Output, serde_json::Value, PathBuf) {
    let dir = scratch(tag);
    let source = fixture(drawing);
    let mut args = vec![
        "pvec",
        "convert",
        s(&source),
        s(&dir),
        "--model",
        "--unit",
        "m",
    ];
    args.extend_from_slice(extra);
    let out = run(&args);
    let stem = source.file_stem().unwrap().to_string_lossy().into_owned();
    let report = std::fs::read(dir.join(format!("{stem}.pvec.report.json")))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(serde_json::Value::Null);
    (out, report, dir)
}

#[cfg(feature = "pvec-convert")]
#[test]
fn texts_alone_write_the_text_stream_and_no_hatch_stream() {
    let (out, report, dir) = model("g13_text.dwg", "texts", &["--texts"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(report["components"]["texts"], true, "{report}");
    assert_eq!(report["components"]["fills"], false, "{report}");
    #[cfg(feature = "pvec-raster")]
    {
        let text = run(&["pvec", "text", s(&dir.join("g13_text.pvec"))]);
        assert_eq!(code(&text), 0, "{}", stderr(&text));
        assert!(
            stdout(&text).contains("VIPRS-G13-TEXT"),
            "{}",
            stdout(&text)
        );
        let info = run(&["pvec", "info", s(&dir.join("g13_text.pvec"))]);
        assert!(!stdout(&info).contains("hatch (17)"), "{}", stdout(&info));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn fills_alone_write_the_hatch_stream_and_no_text_stream() {
    let (out, report, dir) = model("g13_hatch.dwg", "fills", &["--fills"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(report["components"]["fills"], true, "{report}");
    assert_eq!(report["components"]["texts"], false, "{report}");
    let info = run(&["pvec", "info", s(&dir.join("g13_hatch.pvec"))]);
    assert!(stdout(&info).contains("hatch (17)"), "{}", stdout(&info));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn texts_and_fills_together_are_annotations() {
    let (both, both_report, both_dir) = model("g13_text.dwg", "both", &["--texts", "--fills"]);
    let (all, all_report, all_dir) = model("g13_text.dwg", "all", &["--annotations"]);
    assert_eq!(code(&both), 0, "{}", stderr(&both));
    assert_eq!(code(&all), 0, "{}", stderr(&all));
    assert_eq!(both_report["components"], all_report["components"]);
    assert_eq!(both_report["components"]["texts"], true, "{both_report}");
    assert_eq!(both_report["components"]["fills"], true, "{both_report}");
    let _ = std::fs::remove_dir_all(both_dir);
    let _ = std::fs::remove_dir_all(all_dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn texts_and_fills_refuse_geometry_only() {
    for flag in ["--texts", "--fills"] {
        let dir = scratch("conflict");
        let out_dir = dir.join("out");
        let drawing = fixture("sample_AC1018.dwg");
        let out = run(&[
            "pvec",
            "convert",
            s(&drawing),
            s(&out_dir),
            flag,
            "--geometry-only",
        ]);
        assert_eq!(code(&out), 2, "{flag}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("--geometry-only"),
            "{flag}: {}",
            stderr(&out)
        );
        assert!(!out_dir.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_help_names_both_flags() {
    let out = run(&["pvec", "convert", "--help"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let help = stdout(&out);
    for needle in ["--texts", "--fills", "--annotations"] {
        assert!(help.contains(needle), "{needle} not in:\n{help}");
    }
}
