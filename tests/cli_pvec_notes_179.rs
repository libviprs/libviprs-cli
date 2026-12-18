//! libviprs-cli#179: `viprs pvec convert` and `viprs plot --format pvec` say what the core says of the drawing as a whole
//! (`PvecConversionOutput::notes`, libviprs#1785) and say when a drawing's GEODATA became the georeference.
//! Written before the output, so every cell that looks for a line starts red.
//!
//! The drawings are built here with acadrust, every directory is a scratch one and the real binary is run.

#![cfg(feature = "pvec-convert")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::Line;
use acadrust::objects::{GeoData, ObjectType};
use acadrust::types::{Vector2, Vector3};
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
    cmd.env("HOME", "/nonexistent-viprs-179-home");
    cmd.output().expect("viprs must spawn")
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
    let dir = std::env::temp_dir().join(format!("viprs-pvec-179-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// MapGuide coordinate system XML as AutoCAD saves it: an EPSG alias and the axis unit.
fn crs_xml(epsg: u32, uom: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\" standalone=\"no\" ?>\n<Dictionary version=\"1.0\" \
         xmlns=\"http://www.osgeo.org/mapguide/coordinatesystem\">\n  <ProjectedCoordinateSystem id=\"X.UTM\">\n    \
         <Name>X.UTM</Name>\n    <Axis uom=\"{uom}\">\n    </Axis>\n  </ProjectedCoordinateSystem>\n  \
         <Alias id=\"{epsg}\" type=\"CoordinateSystem\">\n    <ObjectId>X.UTM</ObjectId>\n    \
         <Namespace>EPSG Code</Namespace>\n  </Alias>\n</Dictionary>\n"
    )
}

/// A GEODATA, version 3, a local grid on EPSG:32610 in metres.
fn utm(uom: &str) -> GeoData {
    let mut g = GeoData::new();
    g.version = 3;
    g.coordinate_type = 1;
    g.design_point = Vector3::new(100.0, 200.0, 0.0);
    g.reference_point = Vector3::new(500_000.0, 5_000_000.0, 0.0);
    g.north_direction = Vector2::new(0.0, 1.0);
    g.up_direction = Vector3::new(0.0, 0.0, 1.0);
    g.horizontal_unit_scale = 1.0;
    g.vertical_unit_scale = 1.0;
    g.horizontal_units = 6;
    g.vertical_units = 6;
    g.scale_estimation_method = 1;
    g.user_scale_factor = 1.0;
    g.coordinate_system_definition = crs_xml(32610, uom);
    g
}

/// A drawing with a line in model space and another on the paper layout, and the GEODATA given, if any.
fn drawing(dir: &Path, geo: Option<GeoData>) -> PathBuf {
    let mut doc = CadDocument::new();
    doc.header.insertion_units = 6;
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
    let line = || {
        EntityType::Line(Line::from_points(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(300.0, 100.0, 0.0),
        ))
    };
    doc.add_entity(line()).expect("line");
    doc.add_entity_to_layout(line(), SHEET).expect("line");
    if let Some(mut g) = geo {
        g.handle = doc.allocate_handle();
        g.owner = doc.allocate_handle();
        g.host_block = doc
            .block_records
            .get("*Model_Space")
            .map(|b| b.handle)
            .unwrap_or_default();
        let h = g.handle;
        doc.objects.insert(h, ObjectType::GeoData(Box::new(g)));
    }
    let path = dir.join("plan.dwg");
    fs::write(&path, DwgWriter::write_to_vec(&doc).expect("write")).unwrap();
    path
}

/// `pvec convert --model` and `plot --format pvec --model`: the same drawing through both commands.
fn model_runs(dir: &Path, extra: &[&str]) -> [Output; 2] {
    let dwg = dir.join("plan.dwg");
    let (a, b) = (dir.join("convert"), dir.join("plot"));
    let mut convert = vec!["pvec", "convert", s(&dwg), s(&a), "--model", "--unit", "m"];
    convert.extend(extra);
    [
        go(&convert),
        go(&[
            "plot",
            s(&dwg),
            s(&b),
            "--format",
            "pvec",
            "--model",
            "--unit",
            "m",
        ]),
    ]
}

fn sheet_runs(dir: &Path) -> [Output; 2] {
    let dwg = dir.join("plan.dwg");
    let (a, b) = (dir.join("convert"), dir.join("plot"));
    [
        go(&[
            "pvec",
            "convert",
            s(&dwg),
            s(&a),
            "--layout",
            SHEET,
            "--unit",
            "mm",
        ]),
        go(&[
            "plot",
            s(&dwg),
            s(&b),
            "--format",
            "pvec",
            "--layout",
            SHEET,
            "--unit",
            "mm",
        ]),
    ]
}

#[test]
fn a_model_conversion_says_the_geodata_became_the_georeference() {
    let dir = scratch("model-ok");
    drawing(&dir, Some(utm("Meter")));
    for out in model_runs(&dir, &[]) {
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let err = stderr(&out);
        assert!(
            err.contains("georeference: EPSG:32610"),
            "no georeference line: {err}"
        );
        assert!(
            err.contains("GEODATA"),
            "the line does not say where it came from: {err}"
        );
        assert!(!err.contains("geodata-not-applied"), "{err}");
    }
}

#[test]
fn the_georeference_line_is_true_of_the_artifact() {
    let dir = scratch("model-info");
    drawing(&dir, Some(utm("Meter")));
    let [convert, _] = model_runs(&dir, &[]);
    assert_eq!(code(&convert), 0, "{}", stderr(&convert));
    let info = go(&[
        "pvec",
        "info",
        s(&dir.join("convert").join("plan.pvec")),
        "--json",
    ]);
    assert_eq!(code(&info), 0, "{}", stderr(&info));
    let v: Value = serde_json::from_str(&stdout(&info)).unwrap();
    assert_eq!(v["georeference"]["crs_id"], "EPSG:32610");
}

#[test]
fn a_crs_in_feet_is_a_note_and_no_georeference_line() {
    let dir = scratch("model-feet");
    drawing(&dir, Some(utm("Foot")));
    for out in model_runs(&dir, &[]) {
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let err = stderr(&out);
        assert!(
            err.contains("note: geodata-not-applied crs-unit-not-metre"),
            "{err}"
        );
        assert!(!err.contains("georeference:"), "{err}");
    }
}

#[test]
fn a_paper_sheet_says_the_geodata_is_for_model_space() {
    let dir = scratch("sheet");
    drawing(&dir, Some(utm("Meter")));
    for out in sheet_runs(&dir) {
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let err = stderr(&out);
        assert!(
            err.contains("note: geodata-not-applied paper-sheet"),
            "{err}"
        );
        assert!(!err.contains("georeference:"), "{err}");
    }
}

#[test]
fn a_drawing_without_geodata_says_nothing_of_it() {
    let dir = scratch("none");
    drawing(&dir, None);
    for out in model_runs(&dir, &[]).into_iter().chain(sheet_runs(&dir)) {
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let err = stderr(&out);
        assert!(
            !err.to_lowercase().contains("geodata") && !err.contains("georeference"),
            "{err}"
        );
    }
}

#[test]
fn a_scale_given_on_the_line_wins_and_no_georeference_line_is_printed() {
    let dir = scratch("scale");
    drawing(&dir, Some(utm("Meter")));
    let [convert, _] = model_runs(&dir, &["--scale", "0.5"]);
    assert_eq!(code(&convert), 0, "{}", stderr(&convert));
    let err = stderr(&convert);
    assert!(
        !err.contains("georeference:") && !err.contains("geodata-not-applied"),
        "{err}"
    );
}

#[test]
fn a_run_that_prints_notes_prints_them_on_stderr_only() {
    let dir = scratch("streams");
    drawing(&dir, Some(utm("Foot")));
    for out in model_runs(&dir, &[]) {
        assert!(!stdout(&out).contains("geodata"), "{}", stdout(&out));
    }
}
