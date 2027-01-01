//! libviprs-cli#182: `--xrefs`, `--underlays`, `--fonts` and `--images` on `viprs pvec convert` (a DWG) and `viprs plot --format pvec`,
//! on the core's `PvecConversion::xrefs`, `underlays`, `fonts` and `images`. `plot` walks each like it does for a PDF (flag,
//! LIBVIPRS_PLOT_*, the stored default, none); `pvec convert` takes the flags alone. Written before the flags, so every cell that
//! names one starts red.

#![cfg(feature = "pvec-convert")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::{Insert, Line, Text};
use acadrust::objects::ObjectType;
use acadrust::tables::{BlockRecord, TextStyle};
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgWriter, EntityType};

const SHEET: &str = "Sheet A";
const XREF: &str = "C:\\Projects\\X\\xrefs\\core.dwg";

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
    cmd.env("HOME", "/nonexistent-viprs-182-home");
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

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// A scratch directory with a drawing that has an INSERT of an attached xref in model space and on the sheet, and one TEXT
/// on the sheet in a style naming `gone.shx`; and the directories `xrefs`, `fonts`, `images` and `underlays`, all empty.
fn setup(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-dirs-182-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for d in ["xrefs", "fonts", "images", "underlays"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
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
    xref.xref_path = XREF.into();
    doc.block_records.add(xref).expect("xref block");
    let mut style = TextStyle::new("S1");
    style.font_file = "gone.shx".into();
    doc.text_styles.add(style).expect("style");
    let insert = || EntityType::Insert(Insert::new("core", Vector3::new(0.0, 0.0, 0.0)));
    doc.add_entity(insert()).expect("insert");
    doc.add_entity_to_layout(insert(), SHEET).expect("insert");
    let line = || EntityType::Line(Line::from_coords(10.0, 10.0, 0.0, 60.0, 10.0, 0.0));
    doc.add_entity(line()).expect("line");
    doc.add_entity_to_layout(line(), SHEET).expect("line");
    let mut t = Text::with_value("LL", Vector3::new(20.0, 20.0, 0.0)).with_height(10.0);
    t.style = "S1".into();
    doc.add_entity_to_layout(EntityType::Text(t), SHEET)
        .expect("text");
    fs::write(
        dir.join("plan.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
    dir
}

/// The xref file: a drawing of three lines, in model space.
fn put_xref(dir: &Path) {
    let mut doc = CadDocument::new();
    for i in 0..3 {
        let y = f64::from(i) * 7.0;
        doc.add_entity(EntityType::Line(Line::from_coords(
            0.0, y, 0.0, 5.0, y, 0.0,
        )))
        .expect("line");
    }
    fs::write(
        dir.join("xrefs/core.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
}

/// `pvec convert` or `plot --format pvec`, of model space or of the sheet, with `extra` flags and `env`.
fn run(dir: &Path, plot: bool, model: bool, extra: &[&str], env: &[(&str, &str)]) -> Output {
    let dwg = dir.join("plan.dwg");
    let out = dir.join(if plot { "plot" } else { "convert" });
    let mut args = if plot {
        vec![
            "plot",
            s(&dwg),
            s(&out),
            "--format",
            "pvec",
            "--ctb",
            "none",
            "--unit",
            "mm",
        ]
    } else {
        vec!["pvec", "convert", s(&dwg), s(&out), "--unit", "mm"]
    };
    args.extend(if model {
        vec!["--model"]
    } else {
        vec!["--layout", SHEET]
    });
    args.extend(extra);
    go(&args, env)
}

/// The N of `written ... (N entities)` in a run's output.
fn entities(out: &Output) -> u64 {
    let err = stderr(out);
    let line = err
        .lines()
        .find(|l| l.contains("written"))
        .unwrap_or_else(|| panic!("no written line: {err}"));
    let n = line.rsplit('(').next().unwrap().split(' ').next().unwrap();
    n.parse().unwrap_or_else(|_| panic!("no count in {line:?}"))
}

#[test]
fn xrefs_adds_the_geometry_of_the_xref() {
    for plot in [false, true] {
        let dir = setup(&format!("geometry-{plot}"));
        put_xref(&dir);
        let d = dir.join("xrefs");
        let without = run(&dir, plot, true, &[], &[]);
        assert_eq!(code(&without), 0, "{}", stderr(&without));
        let with = run(&dir, plot, true, &["--xrefs", s(&d)], &[]);
        assert_eq!(code(&with), 0, "plot={plot}: {}", stderr(&with));
        assert_eq!(entities(&with), entities(&without) + 3, "plot={plot}");
    }
}

#[test]
fn an_xref_the_directory_lacks_is_a_note() {
    for plot in [false, true] {
        let dir = setup(&format!("note-{plot}"));
        let d = dir.join("xrefs");
        let out = run(&dir, plot, true, &["--xrefs", s(&d)], &[]);
        assert_eq!(code(&out), 0, "plot={plot}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("note: xref-not-found"),
            "plot={plot}: {}",
            stderr(&out)
        );
    }
}

#[test]
fn a_font_the_directory_lacks_is_a_note_on_the_sheet() {
    for plot in [false, true] {
        let dir = setup(&format!("font-{plot}"));
        let d = dir.join("fonts");
        // `plot --format pvec` always carries the texts; `pvec convert` is asked to.
        let mut extra = vec!["--fonts", s(&d)];
        if !plot {
            extra.push("--annotations");
        }
        let out = run(&dir, plot, false, &extra, &[]);
        assert_eq!(code(&out), 0, "plot={plot}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("note: font-substituted gone.shx"),
            "plot={plot}: {}",
            stderr(&out)
        );
    }
}

#[test]
fn underlays_and_images_take_a_directory_and_a_missing_one_is_exit_1() {
    for plot in [false, true] {
        for flag in ["--underlays", "--images"] {
            let dir = setup(&format!("dirs-{plot}-{}", flag.len()));
            let d = dir.join(&flag[2..]);
            let out = run(&dir, plot, false, &[flag, s(&d)], &[]);
            assert_eq!(code(&out), 0, "{flag} plot={plot}: {}", stderr(&out));
            let gone = dir.join("nope");
            let out = run(&dir, plot, false, &[flag, s(&gone)], &[]);
            assert_eq!(code(&out), 1, "{flag} plot={plot}: {}", stderr(&out));
        }
    }
}

#[test]
fn plot_walks_the_variable_and_pvec_convert_does_not() {
    let dir = setup("env");
    put_xref(&dir);
    let d = dir.join("xrefs");
    let env = [("LIBVIPRS_PLOT_XREFS", s(&d))];
    let bare = entities(&run(&dir, true, true, &[], &[]));
    let walked = run(&dir, true, true, &[], &env);
    assert_eq!(code(&walked), 0, "{}", stderr(&walked));
    assert_eq!(entities(&walked), bare + 3);
    let skipped = run(&dir, true, true, &["--no-defaults"], &env);
    assert_eq!(entities(&skipped), bare);
    let convert = run(&dir, false, true, &[], &env);
    assert_eq!(
        entities(&convert),
        bare,
        "pvec convert has no variable walk"
    );
}

#[test]
fn a_pvec_plot_says_where_each_directory_came_from() {
    let dir = setup("from");
    let d = dir.join("xrefs");
    let out = run(&dir, true, false, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("note: xrefs directory:"),
        "{}",
        stderr(&out)
    );
    assert!(
        stderr(&out).contains("note: xrefs from: --xrefs"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_pmtiles_plot_and_the_pdf_only_flags_are_refused_with_exit_2() {
    let dir = setup("refuse");
    let dwg = dir.join("plan.dwg");
    let out_dir = dir.join("tiles");
    for flag in ["--xrefs", "--underlays", "--fonts", "--images"] {
        let d = dir.join(&flag[2..]);
        let out = go(
            &[
                "plot",
                s(&dwg),
                s(&out_dir),
                "--format",
                "pmtiles",
                flag,
                s(&d),
            ],
            &[],
        );
        assert_eq!(code(&out), 2, "{flag}: {}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("{flag} only applies to --format pdf or pvec")),
            "{}",
            stderr(&out)
        );
    }
    let out = go(
        &[
            "plot",
            s(&dwg),
            s(&out_dir),
            "--format",
            "pmtiles",
            "--image",
            "a.png=/x/a.png",
        ],
        &[],
    );
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("--image only applies to --format pdf or pvec"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_pdf_input_takes_none_of_them() {
    let dir = setup("pdf-in");
    let d = dir.join("xrefs");
    fs::write(dir.join("page.pdf"), b"%PDF-1.4\n").unwrap();
    let out = go(
        &[
            "pvec",
            "convert",
            s(&dir.join("page.pdf")),
            s(&dir.join("o")),
            "--xrefs",
            s(&d),
        ],
        &[],
    );
    assert_eq!(code(&out), 2, "{}", stderr(&out));
}
