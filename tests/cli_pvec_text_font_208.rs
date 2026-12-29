#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::{Line, Text};
use acadrust::objects::ObjectType;
use acadrust::tables::TextStyle;
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgWriter, EntityType};
use pvec_capabilities::Registry;
use pvec_components::{
    FontClass, FontFace, FontRun, LayerStream, TextFontStream, TextRecord, TextStream,
};
use pvec_facade::components::Stream;
use pvec_facade::{Bounds2, Curve, EntityId, Manifest, PvecWriter};
use pvec_geometry::{Point2, Polyline};
use serde_json::{Value, json};

#[track_caller]
fn ok(args: &[&str]) -> Output {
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
    ] {
        cmd.env_remove(var);
    }
    let out = cmd.output().expect("viprs must spawn");
    assert_eq!(code(&out), 0, "{args:?}:\n{}", stderr(&out));
    out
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

fn json_of(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON document ({e}):\n{}", stdout(out)))
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-font-208-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn id(n: u32) -> EntityId {
    EntityId::new(n).unwrap()
}

fn sans_bold() -> FontFace {
    FontFace {
        class: FontClass::Sans,
        bold: true,
        italic: false,
        narrow: false,
        weight: 700,
        width: 0,
        name: "Arial".into(),
    }
}

fn record(entity: u32, x: f64, y: f64, height: f64, rotation: f64, text: &str) -> TextRecord {
    TextRecord {
        entity: id(entity),
        x,
        y,
        height,
        rotation,
        text: text.into(),
    }
}

fn drawing(dir: &Path, name: &str, fonts: Option<Vec<u8>>) -> PathBuf {
    let mut w = PvecWriter::new(Manifest {
        metres_per_unit: 0.001,
        bounds: Bounds2 {
            min: [0.0, 0.0],
            max: [4000.0, 4000.0],
        },
        capabilities: Vec::new(),
        producer_id: "viprs-cli-208".into(),
        producer_version: "1".into(),
    })
    .unwrap();
    for (n, y) in [(0u32, 10.0), (1, 20.0), (2, 30.0)] {
        let line = Polyline::new(vec![
            Point2 { x: 0.0, y },
            Point2 { x: 400.0, y },
            Point2 {
                x: 400.0,
                y: y + 300.0,
            },
        ])
        .unwrap();
        w.push(id(n), &Curve::Polyline(line)).unwrap();
    }
    let registry = Registry::v1();
    let layers = LayerStream {
        names: vec!["walls".into()],
        flags: vec![0],
        assignments: vec![(id(0), 0), (id(1), 0), (id(2), 0)],
    };
    w.components(layers.into_stream(&registry).unwrap())
        .unwrap();
    let text = TextStream {
        records: vec![
            record(0, 100.0, 250.0, 2.5, 0.0, "ROOM 101"),
            record(1, 40.0, 60.0, 1.75, 90.0, "Stair B"),
            record(2, 7.0, 8.0, 1.0, 0.0, "Plain"),
        ],
    };
    w.components(text.into_stream(&registry).unwrap()).unwrap();
    if let Some(payload) = fonts {
        w.components(Stream {
            capability: TextFontStream::CAPABILITY,
            version: registry.get(TextFontStream::CAPABILITY).unwrap().version,
            payload,
        })
        .unwrap();
    }
    let path = dir.join(name);
    std::fs::write(&path, w.finish().unwrap()).unwrap();
    path
}

fn two_faces_two_runs() -> Vec<u8> {
    TextFontStream {
        faces: vec![
            sans_bold(),
            FontFace {
                class: FontClass::Serif,
                bold: false,
                italic: true,
                narrow: true,
                weight: 400,
                width: 80,
                name: "Times New Roman".into(),
            },
        ],
        runs: vec![
            FontRun {
                first: 0,
                count: 1,
                face: 0,
            },
            FontRun {
                first: 1,
                count: 1,
                face: 1,
            },
        ],
    }
    .encode()
    .unwrap()
}

#[test]
fn info_says_how_many_faces_and_runs_the_text_font_stream_holds() {
    let dir = scratch("info-text");
    let f = drawing(&dir, "fonts.pvec", Some(two_faces_two_runs()));
    let text = stdout(&ok(&["pvec", "info", s(&f)]));
    for line in ["Text records: 3", "Text faces: 2", "Font runs: 2"] {
        assert!(text.lines().any(|l| l == line), "{line:?} not in:\n{text}");
    }
    let none = drawing(&dir, "plain.pvec", None);
    let text = stdout(&ok(&["pvec", "info", s(&none)]));
    for line in ["Text faces: 0", "Font runs: 0"] {
        assert!(text.lines().any(|l| l == line), "{line:?} not in:\n{text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn info_json_has_the_counts_and_every_face() {
    let dir = scratch("info-json");
    let f = drawing(&dir, "fonts.pvec", Some(two_faces_two_runs()));
    let v = json_of(&ok(&["pvec", "info", s(&f), "--json"]));
    assert_eq!(v["text_faces"], 2, "{v}");
    assert_eq!(v["text_font_runs"], 2, "{v}");
    assert_eq!(
        v["faces"],
        json!([
            {"class": "sans", "bold": true, "italic": false, "narrow": false, "weight": 700, "width": 0, "name": "Arial"},
            {"class": "serif", "bold": false, "italic": true, "narrow": true, "weight": 400, "width": 80, "name": "Times New Roman"}
        ]),
        "{v}"
    );
    let none = drawing(&dir, "plain.pvec", None);
    let v = json_of(&ok(&["pvec", "info", s(&none), "--json"]));
    assert_eq!(v["text_faces"], 0, "{v}");
    assert_eq!(v["text_font_runs"], 0, "{v}");
    assert_eq!(v["faces"], json!([]), "{v}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_json_gives_each_record_its_face_or_null() {
    let dir = scratch("text-json");
    let f = drawing(&dir, "fonts.pvec", Some(two_faces_two_runs()));
    let v = json_of(&ok(&["pvec", "text", s(&f), "--json"]));
    let faces: Vec<&Value> = v["text"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["face"])
        .collect();
    assert_eq!(faces[0]["name"], "Arial", "{v}");
    assert_eq!(faces[0]["bold"], true, "{v}");
    assert_eq!(faces[1]["name"], "Times New Roman", "{v}");
    assert_eq!(faces[1]["narrow"], true, "{v}");
    assert!(faces[2].is_null(), "{v}");
    assert_eq!(v["text"][0]["text"], "ROOM 101", "{v}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_tsv_stays_byte_for_byte_without_faces_and_gains_four_columns_with_it() {
    let dir = scratch("text-tsv");
    let f = drawing(&dir, "fonts.pvec", Some(two_faces_two_runs()));
    let plain = stdout(&ok(&["pvec", "text", s(&f)]));
    assert_eq!(
        plain,
        "0\t100\t250\t2.5\t0\tROOM 101\n1\t40\t60\t1.75\t90\tStair B\n2\t7\t8\t1\t0\tPlain\n"
    );
    let with = stdout(&ok(&["pvec", "text", s(&f), "--faces"]));
    assert_eq!(
        with,
        "0\t100\t250\t2.5\t0\tROOM 101\tsans\tb\t700\tArial\n\
1\t40\t60\t1.75\t90\tStair B\tserif\tin\t400\tTimes New Roman\n\
2\t7\t8\t1\t0\tPlain\t-\t-\t-\t-\n"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn validate_decodes_stream_32_and_checks_it_against_the_text_stream() {
    let dir = scratch("validate");
    let good = drawing(&dir, "good.pvec", Some(two_faces_two_runs()));
    let out = ok(&["pvec", "validate", s(&good), "--json"]);
    assert_eq!(json_of(&out)["undecoded_streams"], json!([]));

    let name = Registry::v1().get(TextFontStream::CAPABILITY).unwrap().name;
    let past_the_records = TextFontStream {
        faces: vec![sans_bold()],
        runs: vec![FontRun {
            first: 2,
            count: 5,
            face: 0,
        }],
    };
    let cases = [
        ("garbage", vec![0xff, 0xff, 0xff]),
        ("past-the-records", past_the_records.encode().unwrap()),
    ];
    for (tag, payload) in cases {
        assert!(
            tag == "past-the-records" || TextFontStream::decode(&payload).is_err(),
            "{tag}: the payload must not decode"
        );
        let f = drawing(&dir, &format!("{tag}.pvec"), Some(payload));
        let v = json_of(&ok(&["pvec", "validate", s(&f), "--json"]));
        let undecoded = v["undecoded_streams"].as_array().unwrap();
        assert_eq!(undecoded.len(), 1, "{tag}: {v}");
        assert_eq!(undecoded[0]["capability"], 32, "{tag}: {v}");
        assert_eq!(undecoded[0]["name"], name, "{tag}: {v}");
        let text = stdout(&ok(&["pvec", "validate", s(&f)]));
        assert!(
            text.contains(&format!("stream 32 ({name}) does not decode")),
            "{tag}: {text}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn convert_and_plot_say_how_many_faces_a_drawing_wrote_and_it_is_what_info_reads() {
    const SHEET: &str = "Sheet A";
    for plot in [false, true] {
        for model in [true, false] {
            let dir = scratch(&format!("dwg-{plot}-{model}"));
            let dwg = {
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
                for (name, file) in [("S1", "romans.shx"), ("S2", "arial.ttf")] {
                    let mut style = TextStyle::new(name);
                    style.font_file = file.into();
                    doc.text_styles.add(style).expect("style");
                }
                let line = || EntityType::Line(Line::from_coords(10.0, 10.0, 0.0, 60.0, 10.0, 0.0));
                doc.add_entity(line()).expect("line");
                doc.add_entity_to_layout(line(), SHEET).expect("line");
                for (n, style) in ["S1", "S2"].into_iter().enumerate() {
                    let mut t =
                        Text::with_value("LL", Vector3::new(20.0 + 30.0 * n as f64, 20.0, 0.0))
                            .with_height(10.0);
                    t.style = style.into();
                    doc.add_entity(EntityType::Text(t.clone())).expect("text");
                    doc.add_entity_to_layout(EntityType::Text(t), SHEET)
                        .expect("text");
                }
                let path = dir.join("plan.dwg");
                std::fs::write(&path, DwgWriter::write_to_vec(&doc).expect("write")).unwrap();
                path
            };
            let out_dir = dir.join("out");
            let mut args = if plot {
                vec![
                    "plot",
                    s(&dwg),
                    s(&out_dir),
                    "--format",
                    "pvec",
                    "--ctb",
                    "none",
                ]
            } else {
                vec!["pvec", "convert", s(&dwg), s(&out_dir), "--annotations"]
            };
            args.extend(["--unit", "mm"]);
            args.extend(if model {
                vec!["--model"]
            } else {
                vec!["--layout", SHEET]
            });
            let out = ok(&args);
            let artifact = std::fs::read_dir(&out_dir)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| p.extension().is_some_and(|e| e == "pvec"))
                .expect("a pvec was written");
            let v = json_of(&ok(&["pvec", "info", s(&artifact), "--json"]));
            let (faces, runs) = (
                v["text_faces"].as_u64().unwrap(),
                v["text_font_runs"].as_u64().unwrap(),
            );
            assert!(
                faces >= 2,
                "plot={plot} model={model}: two styles, two fonts: {v}"
            );
            let err = stderr(&out);
            let lead = if model { "model  " } else { "Sheet A  " };
            let line = err
                .lines()
                .find(|l| l.contains(lead) && l.contains("text faces:"))
                .unwrap_or_else(|| panic!("no {lead:?} text faces line in:\n{err}"));
            assert!(
                line.trim_end()
                    .ends_with(&format!("text faces: {faces}, font runs: {runs}")),
                "plot={plot} model={model}: {line}"
            );
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
