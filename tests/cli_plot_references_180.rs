//! libviprs-cli#180: `viprs plot --references` takes the xrefs directory, walked like a plot walks it
//! (`--xrefs`, LIBVIPRS_PLOT_XREFS, the stored default, none, `--no-defaults`), and hands it to the core's
//! `references()`. Written before the wiring, so every cell that needs an xref found starts red.

#![cfg(feature = "pvec-convert")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::{Insert, Line};
use acadrust::objects::ObjectType;
use acadrust::tables::BlockRecord;
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgWriter, EntityType};
use serde_json::Value;

const SHEET: &str = "Sheet A";

fn go(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_viprs"));
    cmd.args(args);
    for var in [
        "LIBVIPRS_CONFIG_DIR",
        "LIBVIPRS_PLOT_CTB",
        "LIBVIPRS_PLOT_PC3",
        "LIBVIPRS_PLOT_IMAGES",
        "LIBVIPRS_PLOT_XREFS",
        "LIBVIPRS_PLOT_UNDERLAYS",
        "LIBVIPRS_PLOT_FONTS",
        "XDG_CONFIG_HOME",
        "APPDATA",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", "/nonexistent-viprs-180-home");
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().expect("viprs must spawn")
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("the process must exit normally")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// A scratch directory holding the drawing (one INSERT of the xref `C:\\Projects\\X\\xrefs\\core.dwg`) and an empty `xrefs`.
fn setup(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-refs-180-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("xrefs")).unwrap();
    let mut doc = CadDocument::new();
    let layout = doc.add_layout(SHEET).expect("layout");
    let Some(ObjectType::Layout(l)) = doc.objects.get_mut(&layout) else {
        panic!("the layout object");
    };
    l.paper_size = "ISO_A3_(420.00_x_297.00_MM)".into();
    l.paper_width = 420.0;
    l.paper_height = 297.0;
    l.plot_paper_units = 1;
    l.plot_type = 5;
    l.plot_scale_numerator = 1.0;
    l.plot_scale_denominator = 1.0;
    let mut xref = BlockRecord::new("core");
    xref.flags.is_xref = true;
    xref.xref_path = "C:\\Projects\\X\\xrefs\\core.dwg".into();
    doc.block_records.add(xref).expect("xref block");
    doc.add_entity_to_layout(
        EntityType::Insert(Insert::new("core", Vector3::new(0.0, 0.0, 0.0))),
        SHEET,
    )
    .expect("insert");
    fs::write(
        dir.join("plan.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
    dir
}

/// A real, tiny drawing to stand for the xref file.
fn put_xref(dir: &Path) {
    let mut doc = CadDocument::new();
    let line = Line::from_coords(0.0, 0.0, 0.0, 5.0, 0.0, 0.0);
    doc.add_entity(EntityType::Line(line)).expect("line");
    fs::write(
        dir.join("xrefs/core.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
}

fn refs(dir: &Path, extra: &[&str], env: &[(&str, &str)]) -> Output {
    let dwg = dir.join("plan.dwg");
    let pdf = dir.join("out.pdf");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&pdf),
        "--unit",
        "mm",
        "--ctb",
        "none",
        "--references",
    ];
    args.extend(extra);
    go(&args, env)
}

fn xref_row(out: &Output) -> Value {
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(out)));
    v["files"]
        .as_array()
        .expect("files")
        .iter()
        .find(|f| f["kind"] == "xref")
        .unwrap_or_else(|| panic!("no xref row: {v}"))
        .clone()
}

#[test]
fn xrefs_dir_finds_the_xref_by_its_file_name() {
    let dir = setup("flag");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--json", "--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let row = xref_row(&out);
    assert_eq!(row["stored"], "C:\\Projects\\X\\xrefs\\core.dwg");
    assert!(
        row["resolved"]
            .as_str()
            .is_some_and(|p| p.ends_with("core.dwg")),
        "{row}"
    );
    assert_eq!(row["error"], Value::Null, "{row}");
}

#[test]
fn the_line_form_says_found() {
    let dir = setup("lines");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(
        text.contains("xref  C:\\Projects\\X\\xrefs\\core.dwg\n  found: "),
        "{text}"
    );
}

#[test]
fn an_xref_the_directory_lacks_is_not_found() {
    let dir = setup("missing");
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--json", "--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(xref_row(&out)["resolved"], Value::Null);
}

#[test]
fn the_variable_walks_like_the_flag() {
    let dir = setup("env");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--json"], &[("LIBVIPRS_PLOT_XREFS", s(&d))]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(xref_row(&out)["resolved"].is_string());
}

#[test]
fn no_defaults_skips_the_variable_and_xrefs_none_switches_it_off() {
    let dir = setup("nodefaults");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let env = [("LIBVIPRS_PLOT_XREFS", s(&d))];
    let out = refs(&dir, &["--json", "--no-defaults"], &env);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(xref_row(&out)["resolved"], Value::Null);
    let out = refs(&dir, &["--json", "--xrefs", "none"], &env);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(xref_row(&out)["resolved"], Value::Null);
}

#[test]
fn an_xref_the_core_refuses_is_exit_1_with_the_plot_file_code() {
    let dir = setup("refused");
    let outside = dir.join("outside.dwg");
    fs::write(&outside, b"this is not a drawing").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("xrefs/core.dwg")).unwrap();
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--json", "--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("plot-file-"), "{}", stderr(&out));
}

#[test]
fn references_still_writes_nothing() {
    let dir = setup("nothing");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let out = refs(&dir, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(!dir.join("out.pdf").exists());
}
