//! libviprs-cli#181: `--hyperlinks` and `--no-hyperlinks` on `viprs pvec convert` and `viprs plot`, for the PVEC outputs
//! (capability 28 `entity_link`, libviprs#1776) and the PDF. With neither flag the CLI does not call the core's setter, so
//! the library's own default decides (it differs per type, and a flip is pending): none of these cells depends on that default.
//! Written before the flags, so every cell that names one starts red.

#![cfg(feature = "pvec-convert")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::Line;
use acadrust::objects::ObjectType;
use acadrust::tables::AppId;
use acadrust::xdata::{ExtendedDataRecord, XDataValue};
use acadrust::{CadDocument, DwgWriter, EntityType};
use serde_json::Value;

const SHEET: &str = "Sheet A";

fn go(args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_viprs"));
    cmd.args(args);
    for var in [
        "LIBVIPRS_CONFIG_DIR",
        "LIBVIPRS_PLOT_CTB",
        "LIBVIPRS_PLOT_PC3",
        "XDG_CONFIG_HOME",
        "APPDATA",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", "/nonexistent-viprs-181-home");
    cmd.output().expect("viprs must spawn")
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

/// A scratch directory with a drawing: a line in model space and another on the sheet for each of `links`, each
/// carrying the `PE_URL` extended data of AutoCAD's attach-URL, and one plain line on each.
fn setup(tag: &str, links: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-links-181-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut doc = CadDocument::new();
    let mut app = AppId::new("PE_URL");
    app.handle = doc.allocate_handle();
    doc.app_ids.add(app).unwrap();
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
    l.plot_rotation = 0;
    l.plot_flags.print_lineweights = true;
    for (i, (url, description)) in links.iter().enumerate() {
        let y = 20.0 + 20.0 * i as f64;
        for on_sheet in [false, true] {
            let mut line = Line::from_coords(10.0, y, 0.0, 80.0, y, 0.0);
            let mut record = ExtendedDataRecord::new("PE_URL");
            record.add_value(XDataValue::String((*url).into()));
            record.add_value(XDataValue::ControlString("{".into()));
            record.add_value(XDataValue::String((*description).into()));
            record.add_value(XDataValue::ControlString("}".into()));
            line.common.extended_data.add_record(record);
            if on_sheet {
                doc.add_entity_to_layout(EntityType::Line(line), SHEET)
                    .expect("line");
            } else {
                doc.add_entity(EntityType::Line(line)).expect("line");
            }
        }
    }
    let plain = || EntityType::Line(Line::from_coords(0.0, 0.0, 0.0, 5.0, 0.0, 0.0));
    doc.add_entity(plain()).expect("line");
    doc.add_entity_to_layout(plain(), SHEET).expect("line");
    fs::write(
        dir.join("plan.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
    dir
}

const TWO: [(&str, &str); 2] = [
    ("https://example.com/a", "the site"),
    ("mailto:a@example.com", ""),
];

/// `viprs pvec convert` of model space or the sheet into `dir/convert`.
fn convert(dir: &Path, model: bool, extra: &[&str]) -> Output {
    let dwg = dir.join("plan.dwg");
    let out = dir.join("convert");
    let mut args = vec!["pvec", "convert", s(&dwg), s(&out), "--unit", "mm"];
    args.extend(if model {
        vec!["--model"]
    } else {
        vec!["--layout", SHEET]
    });
    args.extend(extra);
    go(&args)
}

/// `viprs plot --format pvec` of model space or the sheet into `dir/plot`.
fn plot(dir: &Path, model: bool, extra: &[&str]) -> Output {
    let dwg = dir.join("plan.dwg");
    let out = dir.join("plot");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&out),
        "--format",
        "pvec",
        "--unit",
        "mm",
        "--ctb",
        "none",
    ];
    args.extend(if model {
        vec!["--model"]
    } else {
        vec!["--layout", SHEET]
    });
    args.extend(extra);
    go(&args)
}

/// The URIs the one `.pvec` in `dir/sub` carries, by `pvec info --json`.
fn uris(dir: &Path, sub: &str) -> Vec<String> {
    let found: Vec<PathBuf> = fs::read_dir(dir.join(sub))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "pvec"))
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let info = go(&["pvec", "info", s(&found[0]), "--json"]);
    assert_eq!(code(&info), 0, "{}", stderr(&info));
    let v: Value = serde_json::from_slice(&info.stdout).unwrap();
    v["links"]
        .as_array()
        .expect("links")
        .iter()
        .map(|l| l["uri"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn hyperlinks_writes_the_links_of_a_model_space_artifact() {
    for (name, run) in [
        ("convert", convert as fn(&Path, bool, &[&str]) -> Output),
        ("plot", plot),
    ] {
        let dir = setup(&format!("model-{name}"), &TWO);
        let out = run(&dir, true, &["--hyperlinks"]);
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert_eq!(
            uris(&dir, name),
            ["https://example.com/a", "mailto:a@example.com"],
            "{name}"
        );
    }
}

#[test]
fn hyperlinks_writes_the_links_of_a_sheet() {
    for (name, run) in [
        ("convert", convert as fn(&Path, bool, &[&str]) -> Output),
        ("plot", plot),
    ] {
        let dir = setup(&format!("sheet-{name}"), &TWO);
        let out = run(&dir, false, &["--hyperlinks"]);
        assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
        assert_eq!(
            uris(&dir, name),
            ["https://example.com/a", "mailto:a@example.com"],
            "{name}"
        );
    }
}

#[test]
fn no_hyperlinks_writes_none() {
    for (name, run) in [
        ("convert", convert as fn(&Path, bool, &[&str]) -> Output),
        ("plot", plot),
    ] {
        for model in [true, false] {
            let dir = setup(&format!("off-{name}-{model}"), &TWO);
            let out = run(&dir, model, &["--no-hyperlinks"]);
            assert_eq!(code(&out), 0, "{name}: {}", stderr(&out));
            assert!(uris(&dir, name).is_empty(), "{name} model={model}");
        }
    }
}

#[test]
fn a_refused_link_is_a_note_and_is_not_written() {
    let dir = setup(
        "refused",
        &[("https://example.com/a", ""), ("file:///etc/passwd", "")],
    );
    // A sheet's report carries the note; model space has no sheet summary, so the core says nothing there.
    let out = convert(&dir, false, &["--hyperlinks"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("note: hyperlink-refused file"),
        "{}",
        stderr(&out)
    );
    assert_eq!(uris(&dir, "convert"), ["https://example.com/a"]);
}

#[test]
fn the_two_switches_together_are_a_usage_error() {
    let dir = setup("both", &TWO);
    for out in [
        convert(&dir, true, &["--hyperlinks", "--no-hyperlinks"]),
        plot(&dir, true, &["--hyperlinks", "--no-hyperlinks"]),
    ] {
        assert_eq!(code(&out), 2, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("cannot be used with"),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn hyperlinks_with_geometry_only_is_a_usage_error_because_links_need_the_component_streams() {
    let dir = setup("geom", &TWO);
    let out = convert(&dir, true, &["--hyperlinks", "--geometry-only"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(stderr(&out).contains("--geometry-only"), "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("unexpected argument"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_pmtiles_plot_takes_neither_switch() {
    let dir = setup("pmtiles", &TWO);
    let dwg = dir.join("plan.dwg");
    let out_dir = dir.join("tiles");
    for flag in ["--hyperlinks", "--no-hyperlinks"] {
        let out = go(&["plot", s(&dwg), s(&out_dir), "--format", "pmtiles", flag]);
        assert_eq!(code(&out), 2, "{flag}: {}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("{flag} only applies to --format pdf or pvec")),
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn a_pdf_plot_takes_the_explicit_on_switch() {
    let dir = setup("pdf", &TWO);
    let dwg = dir.join("plan.dwg");
    let pdf = dir.join("out.pdf");
    let out = go(&[
        "plot",
        s(&dwg),
        s(&pdf),
        "--unit",
        "mm",
        "--layout",
        SHEET,
        "--ctb",
        "none",
        "--hyperlinks",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = String::from_utf8_lossy(&fs::read(&pdf).unwrap()).into_owned();
    assert!(
        text.contains("https://example.com/a"),
        "the link is not in the PDF"
    );
}
