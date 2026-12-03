//! libviprs-cli#173, `viprs plot --no-hyperlinks` and `--references`, on the core's `PdfPlot::hyperlinks` (libviprs#1750) and
//! `references()` (libviprs#1746). Written before the flags, so every cell that names one starts red.
//!
//! The drawing is built here with acadrust, every directory is a scratch one and the real binary is run. No network.

#![cfg(feature = "pvec-convert")]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::Line;
use acadrust::objects::{ImageDefinition, ObjectType};
use acadrust::tables::AppId;
use acadrust::types::Vector3;
use acadrust::xdata::{ExtendedDataRecord, XDataValue};
use acadrust::{CadDocument, DwgWriter, EntityType};
use lopdf::{Dictionary, Document, Object};
use serde_json::Value;

const SHEET: &str = "Sheet A";

fn go(args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_viprs"));
    cmd.args(args);
    for var in [
        "LIBVIPRS_CONFIG_DIR",
        "LIBVIPRS_PLOT_CTB",
        "LIBVIPRS_PLOT_PC3",
        "LIBVIPRS_PLOT_IMAGES",
        "XDG_CONFIG_HOME",
        "APPDATA",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", "/nonexistent-viprs-173-home");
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
    let dir = std::env::temp_dir().join(format!("viprs-plot-173-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for b in data {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend((body.len() as u32).to_be_bytes());
    let mut tagged = kind.to_vec();
    tagged.extend(body);
    out.extend(&tagged);
    out.extend(crc32(&tagged).to_be_bytes());
}

/// A PNG whose header declares `w` by `h` and whose pixels are one red pixel.
fn png_declaring(w: u32, h: u32) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&[0, 255, 0, 0]).unwrap();
    chunk(&mut out, b"IDAT", &z.finish().unwrap());
    chunk(&mut out, b"IEND", &[]);
    out
}

/// An A3 sheet with one line for each of `links` (URL, description), each carrying the `PE_URL` extended data AutoCAD's
/// attach-URL writes, and the image definition `C:\art\Logo.PNG` that nothing places (it is only named).
fn drawing(dir: &Path, links: &[(&str, &str)]) -> PathBuf {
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
    l.plot_margin_left = 0.0;
    l.plot_margin_bottom = 0.0;
    l.plot_origin_x = 0.0;
    l.plot_origin_y = 0.0;
    l.plot_flags.print_lineweights = true;
    let mut def = ImageDefinition::new("C:\\art\\Logo.PNG");
    def.handle = doc.allocate_handle();
    def.size_in_pixels = (4, 4);
    def.pixel_size = (1.0, 1.0);
    def.is_loaded = true;
    let handle = def.handle;
    doc.objects.insert(handle, ObjectType::ImageDefinition(def));
    for (i, (url, description)) in links.iter().enumerate() {
        let y = 20.0 + 20.0 * i as f64;
        let mut line = Line::from_coords(10.0, y, 0.0, 80.0, y, 0.0);
        let mut record = ExtendedDataRecord::new("PE_URL");
        record.add_value(XDataValue::String((*url).into()));
        record.add_value(XDataValue::ControlString("{".into()));
        record.add_value(XDataValue::String((*description).into()));
        record.add_value(XDataValue::ControlString("}".into()));
        line.common.extended_data.add_record(record);
        doc.add_entity_to_layout(EntityType::Line(line), SHEET)
            .expect("line");
    }
    doc.add_entity_to_layout(
        EntityType::Line(Line::from_points(
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(5.0, 0.0, 0.0),
        )),
        SHEET,
    )
    .expect("line");
    let path = dir.join("plan.dwg");
    fs::write(&path, DwgWriter::write_to_vec(&doc).expect("write")).unwrap();
    path
}

fn plot(dir: &Path, extra: &[&str]) -> (Output, PathBuf) {
    let dwg = dir.join("plan.dwg");
    let pdf = dir.join("out.pdf");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&pdf),
        "--unit",
        "mm",
        "--layout",
        SHEET,
        "--ctb",
        "none",
    ];
    args.extend(extra);
    (go(&args), pdf)
}

/// The URI of every link annotation on page 1, in order.
fn uris(pdf: &Path) -> Vec<String> {
    let doc = Document::load(pdf).unwrap();
    let page = doc.get_pages()[&1];
    let dict = doc.get_dictionary(page).unwrap();
    let Ok(annots) = dict.get(b"Annots") else {
        return Vec::new();
    };
    let list = match annots {
        Object::Reference(r) => doc.get_object(*r).unwrap().as_array().unwrap().clone(),
        other => other.as_array().unwrap().clone(),
    };
    list.iter()
        .filter_map(|a| {
            let d: &Dictionary = match a {
                Object::Reference(r) => doc.get_dictionary(*r).ok()?,
                Object::Dictionary(d) => d,
                _ => return None,
            };
            let action = d.get(b"A").ok()?;
            let action = match action {
                Object::Reference(r) => doc.get_dictionary(*r).ok()?,
                Object::Dictionary(d) => d,
                _ => return None,
            };
            let uri = action.get(b"URI").ok()?.as_str().ok()?;
            Some(String::from_utf8_lossy(uri).into_owned())
        })
        .collect()
}

#[test]
fn a_plot_writes_one_link_annotation_for_each_linked_entity() {
    let dir = scratch("default");
    drawing(
        &dir,
        &[
            ("https://example.com/a", "the site"),
            ("mailto:a@example.com", ""),
        ],
    );
    let (out, pdf) = plot(&dir, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(
        uris(&pdf),
        ["https://example.com/a", "mailto:a@example.com"],
        "{}",
        stderr(&out)
    );
}

#[test]
fn no_hyperlinks_writes_none() {
    let dir = scratch("off");
    drawing(&dir, &[("https://example.com/a", "the site")]);
    let (out, pdf) = plot(&dir, &["--no-hyperlinks"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(uris(&pdf).is_empty());
}

#[test]
fn a_refused_link_is_noted_in_the_cores_words_and_not_written() {
    let dir = scratch("refused");
    drawing(
        &dir,
        &[("file:///etc/passwd", ""), ("https://example.com/ok", "")],
    );
    let (out, pdf) = plot(&dir, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(uris(&pdf), ["https://example.com/ok"]);
    assert!(
        stderr(&out).contains("note: hyperlink-refused file"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn no_hyperlinks_is_a_pdf_flag_like_ole_previews() {
    let dir = scratch("pmtiles");
    drawing(&dir, &[]);
    let dwg = dir.join("plan.dwg");
    let sheets = dir.join("sheets");
    let out = go(&[
        "plot",
        s(&dwg),
        s(&sheets),
        "--format",
        "pmtiles",
        "--unit",
        "mm",
        "--no-hyperlinks",
    ]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("--no-hyperlinks only applies to --format pdf"),
        "{}",
        stderr(&out)
    );
    assert!(!sheets.exists());
}

#[test]
fn references_lists_the_image_the_drawing_names_and_writes_nothing() {
    let dir = scratch("refs-text");
    drawing(&dir, &[]);
    let (out, pdf) = plot(&dir, &["--references"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("image"), "{text}");
    assert!(text.contains("C:\\art\\Logo.PNG"), "{text}");
    assert!(text.contains("not found"), "{text}");
    assert!(!pdf.exists(), "--references must write nothing");
}

#[test]
fn references_json_says_where_the_lookup_found_the_file() {
    let dir = scratch("refs-json");
    drawing(&dir, &[]);
    let art = dir.join("art");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("logo.png"), png_declaring(4, 4)).unwrap();
    let (out, pdf) = plot(&dir, &["--references", "--json", "--images", s(&art)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(&out)));
    assert_eq!(v["v"], 1, "{v}");
    let files = v["files"].as_array().expect("files");
    // The image, and (since the core lists the fonts the style table names, libviprs#1744) the
    // drawing's default font, which no directory was given for.
    let images: Vec<&Value> = files.iter().filter(|f| f["kind"] == "image").collect();
    assert_eq!(images.len(), 1, "{v}");
    assert_eq!(images[0]["stored"], "C:\\art\\Logo.PNG");
    assert!(
        images[0]["resolved"]
            .as_str()
            .unwrap()
            .ends_with("logo.png"),
        "{v}"
    );
    assert_eq!(images[0]["error"], Value::Null);
    assert!(
        files
            .iter()
            .all(|f| f["kind"] == "image" || (f["kind"] == "font" && f["resolved"].is_null())),
        "{v}"
    );
    assert!(!pdf.exists());
}

#[test]
fn references_with_a_file_the_loader_refuses_exits_1_and_names_the_code() {
    let dir = scratch("refs-bad");
    drawing(&dir, &[]);
    let art = dir.join("art");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("logo.png"), png_declaring(60_000, 60_000)).unwrap();
    let (out, pdf) = plot(&dir, &["--references", "--images", s(&art)]);
    assert_eq!(code(&out), 1, "{}", stdout(&out));
    assert!(
        stderr(&out).contains("plot-file-too-many-pixels"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[test]
fn json_without_references_is_a_usage_error() {
    let dir = scratch("json-alone");
    drawing(&dir, &[]);
    let (out, pdf) = plot(&dir, &["--json"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(stderr(&out).contains("--json"), "{}", stderr(&out));
    assert!(!pdf.exists());
}
