#![cfg(feature = "pvec-convert")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn source(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

#[test]
fn both_layout_set_callers_call_keep_rows_false_before_the_set_runs() {
    for file in ["src/pvec_convert.rs", "src/plot.rs"] {
        let text = source(file);
        let from = text
            .find("PvecLayoutSet::new(")
            .unwrap_or_else(|| panic!("{file} builds no PvecLayoutSet"));
        let until = from
            + text[from..]
                .find("set.convert()")
                .unwrap_or_else(|| panic!("{file} never runs the set"));
        assert!(
            text[from..until].contains(".keep_rows(false)"),
            "{file} holds every sheet's report rows until the set ends"
        );
    }
}

fn convert(out_dir: &Path) -> Output {
    let input =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vector/sample_AC1018.dwg");
    Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(["pvec", "convert", s(&input), s(out_dir)])
        .output()
        .expect("viprs must spawn")
}

#[test]
fn every_written_sheet_still_has_its_report_file_and_the_summary_lines_stay() {
    let dir = std::env::temp_dir().join(format!("viprs-keep-rows-210-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = convert(&dir);
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(out.status.code(), Some(0), "{err}");
    let sheets: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "pvec"))
        .collect();
    assert!(sheets.len() >= 2, "{sheets:?}");
    let written = err.lines().filter(|l| l.contains("  written  ")).count();
    assert_eq!(written, sheets.len(), "{err}");
    for sheet in &sheets {
        let report = format!("{}.report.json", s(sheet));
        let parsed: serde_json::Value = serde_json::from_slice(
            &std::fs::read(&report).unwrap_or_else(|e| panic!("{report}: {e}")),
        )
        .expect("the report is JSON");
        assert!(parsed.is_object(), "{report}");
    }
    assert!(
        std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".sheets.json")),
        "the sheets index is still written"
    );
    let _ = std::fs::remove_dir_all(dir);
}
