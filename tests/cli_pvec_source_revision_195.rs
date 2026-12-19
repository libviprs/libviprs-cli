#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use sha2::{Digest, Sha256};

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
    let dir = std::env::temp_dir().join(format!("viprs-rev-195-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vector/sample_AC1018.dwg")
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn info(file: &Path) -> Value {
    let out = run(&["pvec", "info", s(file), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    serde_json::from_slice(&out.stdout).expect("info --json is JSON")
}

fn pvecs(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "pvec"))
        .collect();
    files.sort();
    files
}

fn two_page_pdf() -> Vec<u8> {
    let contents = ["10 10 m 200 10 l S", "20 20 m 300 40 l 300 90 l S"];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &str| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", offsets.len()).as_bytes());
    };
    object(&mut out, "<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, "<< /Type /Pages /Kids [4 0 R 6 0 R] /Count 2 >>");
    object(&mut out, "<< >>");
    for (n, content) in contents.iter().enumerate() {
        object(
            &mut out,
            &format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources 3 0 R /Contents {} 0 R >>",
                5 + 2 * n
            ),
        );
        object(
            &mut out,
            &format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        );
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for at in &offsets {
        out.extend_from_slice(format!("{at:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn expect_record(file: &Path, label: &str, kind: u64, input: &[u8]) -> Value {
    let doc = info(file);
    let record = &doc["source_revision"];
    assert!(
        record.is_object(),
        "{}: no source_revision in {doc}",
        file.display()
    );
    assert_eq!(record["label"], label);
    assert_eq!(record["source_kind"], kind);
    assert_eq!(record["source_length"], input.len());
    assert_eq!(record["source_digest"], sha256_hex(input));
    record.clone()
}

#[test]
fn model_space_carries_the_label_the_length_the_kind_and_the_digest() {
    let dir = scratch("model");
    let out = run(&[
        "pvec",
        "convert",
        s(&sample()),
        s(&dir),
        "--model",
        "--unit",
        "m",
        "--source-revision",
        "rev-A",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let input = std::fs::read(sample()).unwrap();
    expect_record(&dir.join("sample_AC1018.pvec"), "rev-A", 1, &input);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_sheet_of_a_paper_layout_conversion_carries_the_record_of_the_same_input() {
    let dir = scratch("sheets");
    let out = run(&[
        "pvec",
        "convert",
        s(&sample()),
        s(&dir),
        "--source-revision",
        "rev-B",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let input = std::fs::read(sample()).unwrap();
    let files = pvecs(&dir);
    assert!(files.len() >= 2, "{files:?}");
    let params: Vec<Value> = files
        .iter()
        .map(|file| expect_record(file, "rev-B", 1, &input)["producer_params"].clone())
        .collect();
    for p in &params {
        assert_eq!(p.as_str().map(str::len), Some(64), "{p}");
    }
    assert_ne!(params[0], params[1], "each sheet hashes its own parameters");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_empty_label_is_a_label() {
    let dir = scratch("empty");
    let out = run(&[
        "pvec",
        "convert",
        s(&sample()),
        s(&dir),
        "--model",
        "--unit",
        "m",
        "--source-revision",
        "",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let input = std::fs::read(sample()).unwrap();
    expect_record(&dir.join("sample_AC1018.pvec"), "", 1, &input);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pdf_page_carries_kind_3_and_pages_differ_only_in_their_params() {
    let dir = scratch("pdf");
    let bytes = two_page_pdf();
    let pdf = dir.join("page.pdf");
    std::fs::write(&pdf, &bytes).unwrap();
    let mut records = Vec::new();
    for page in ["1", "2"] {
        let out_dir = dir.join(format!("out{page}"));
        let out = run(&[
            "pvec",
            "convert",
            s(&pdf),
            s(&out_dir),
            "--page",
            page,
            "--source-revision",
            "rev-C",
        ]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        records.push(expect_record(
            &out_dir.join("page.pvec"),
            "rev-C",
            3,
            &bytes,
        ));
    }
    assert_eq!(records[0]["source_digest"], records[1]["source_digest"]);
    assert_ne!(records[0]["producer_params"], records[1]["producer_params"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn plot_to_pvec_carries_it_for_model_space_and_for_sheets() {
    let input = std::fs::read(sample()).unwrap();
    let dir = scratch("plot-model");
    let out = run(&[
        "plot",
        s(&sample()),
        s(&dir),
        "--format",
        "pvec",
        "--model",
        "--unit",
        "m",
        "--no-defaults",
        "--source-revision",
        "rev-D",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    expect_record(&dir.join("sample_AC1018.pvec"), "rev-D", 1, &input);
    let _ = std::fs::remove_dir_all(dir);

    let dir = scratch("plot-sheets");
    let out = run(&[
        "plot",
        s(&sample()),
        s(&dir),
        "--format",
        "pvec",
        "--no-defaults",
        "--source-revision",
        "rev-E",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let files = pvecs(&dir);
    assert!(files.len() >= 2, "{files:?}");
    for file in &files {
        expect_record(file, "rev-E", 1, &input);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn without_the_flag_no_output_has_a_source_revision() {
    let dir = scratch("default");
    let model = dir.join("model");
    let sheets = dir.join("sheets");
    let plot = dir.join("plot");
    let pdf = dir.join("page.pdf");
    std::fs::write(&pdf, two_page_pdf()).unwrap();
    let page = dir.join("page");
    for args in [
        vec![
            "pvec",
            "convert",
            s(&sample()),
            s(&model),
            "--model",
            "--unit",
            "m",
        ],
        vec!["pvec", "convert", s(&sample()), s(&sheets)],
        vec!["pvec", "convert", s(&pdf), s(&page)],
        vec![
            "plot",
            s(&sample()),
            s(&plot),
            "--format",
            "pvec",
            "--no-defaults",
        ],
    ] {
        let out = run(&args);
        assert_eq!(code(&out), 0, "{args:?}: {}", stderr(&out));
    }
    for d in [&model, &sheets, &page, &plot] {
        for file in pvecs(d) {
            assert!(
                info(&file).get("source_revision").is_none(),
                "{} has a source revision",
                file.display()
            );
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn plot_to_pdf_or_pmtiles_refuses_the_flag_and_writes_nothing() {
    let dir = scratch("refuse");
    let pdf = dir.join("plan.pdf");
    let out = run(&[
        "plot",
        s(&sample()),
        s(&pdf),
        "--format",
        "pdf",
        "--source-revision",
        "x",
    ]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("--source-revision only applies to --format pvec"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());

    let tiles = dir.join("tiles");
    let out = run(&[
        "plot",
        s(&sample()),
        s(&tiles),
        "--format",
        "pmtiles",
        "--source-revision",
        "x",
    ]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("--source-revision only applies to --format pvec"),
        "{}",
        stderr(&out)
    );
    assert!(!tiles.exists());
    let _ = std::fs::remove_dir_all(dir);
}
