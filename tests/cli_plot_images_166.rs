//! libviprs-cli#166, `viprs plot` with `--all-layers`, `--ole-previews`, `--images DIR` and `--image NAME=FILE`, on the
//! core's `PdfPlot::all_layers`, `ole_previews` and `images` and its bounded `PlotImageBudget` (libviprs#1738).
//!
//! The image files follow the walk of the other two plot files: the flag, then `LIBVIPRS_PLOT_IMAGES` (a directory),
//! then the directory stored with `viprs plot-defaults set --images DIR`, then none, with `--no-defaults` skipping the
//! variable and the stored one. Every drawing and image is built in the test, every config directory is a scratch
//! one, and the real binary is run. No network.

#![cfg(feature = "pvec-convert")]
#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::compound_file::{
    BinaryRecord, CompoundEntry, CompoundFile, CompoundStorage, CompoundStream,
    CompoundStreamContent,
};
use acadrust::entities::{Line, Ole2Frame, OleFrameEnvelope, OleObjectType, RasterImage};
use acadrust::objects::{ImageDefinition, ObjectType};
use acadrust::tables::Layer;
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgWriter, EntityType};
use lopdf::Document;

const SHEET: &str = "Sheet A";

/// Runs viprs with none of the variables the walks read, a HOME that does not exist, then `env`.
fn go(args: &[&str], env: &[(&str, &str)]) -> Output {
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
    cmd.env("HOME", "/nonexistent-viprs-166-home");
    cmd.envs(env.iter().copied());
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

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-plot-166-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

// ---- a PNG, written here -----------------------------------------------------------------------------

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

/// A PNG whose header declares `w` by `h` and whose pixels are one red 1 x 1 picture, so a declared size can
/// be as large as a test needs without the bytes being.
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

/// A 4 x 4 picture, as the drawing's logo.
fn logo_png() -> Vec<u8> {
    let mut raw = Vec::new();
    for y in 0..4u8 {
        raw.push(0);
        for x in 0..4u8 {
            raw.extend([60 * x + 30, 60 * y + 30, 128]);
        }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(4u32.to_be_bytes());
    ihdr.extend(4u32.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&raw).unwrap();
    chunk(&mut out, b"IDAT", &z.finish().unwrap());
    chunk(&mut out, b"IEND", &[]);
    out
}

// ---- a synthetic EMF table, as the core's own OLE tests build it -------------------------------------
const LOWER_RIGHT: [f64; 2] = [150.0, 175.0];

fn rec(kind: u32, body: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend(((8 + body.len()) as u32).to_le_bytes());
    out.extend(body);
    out
}

fn words(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn header(w: i32, h: i32, bytes: u32, records: u32) -> Vec<u8> {
    let mut b = words(&[0, 0, w - 1, h - 1, 0, 0, w * 5, h * 5]);
    b.extend(0x464D_4520u32.to_le_bytes());
    b.extend(0x0001_0000u32.to_le_bytes());
    b.extend(bytes.to_le_bytes());
    b.extend(records.to_le_bytes());
    b.extend(3u16.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    b.extend(words(&[0, 0, 0, w, h, w / 4, h / 4]));
    rec(1, &b)
}

fn eof() -> Vec<u8> {
    rec(14, &words(&[0, 16, 20]))
}

fn create_pen(ih: i32, style: i32) -> Vec<u8> {
    rec(38, &words(&[ih, style, 1, 0, 0]))
}

fn create_brush(ih: i32, rgb: [u8; 3]) -> Vec<u8> {
    let c = i32::from_le_bytes([rgb[0], rgb[1], rgb[2], 0]);
    rec(39, &words(&[ih, 0, c, 0]))
}

fn create_font(ih: i32, height: i32) -> Vec<u8> {
    let mut b = words(&[ih, height, 0, 0, 0, 400]);
    b.extend([0u8; 92 - 20]);
    rec(82, &b)
}

fn select(ih: i32) -> Vec<u8> {
    rec(37, &words(&[ih]))
}

fn move_to(x: i32, y: i32) -> Vec<u8> {
    rec(27, &words(&[x, y]))
}

fn line_to(x: i32, y: i32) -> Vec<u8> {
    rec(54, &words(&[x, y]))
}

fn text_align(a: i32) -> Vec<u8> {
    rec(22, &words(&[a]))
}

fn pat_blt(x: i32, y: i32, w: i32, h: i32) -> Vec<u8> {
    let mut b = words(&[0, 0, 0, 0, x, y, w, h]);
    b.extend(0x00F0_0021u32.to_le_bytes());
    b.extend([0u8; 100 - 8 - 16 - 16 - 4]);
    rec(76, &b)
}

fn text_out(x: i32, y: i32, s: &str) -> Vec<u8> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut b = words(&[0, 0, 0, 0, 1]);
    b.extend(1.0f32.to_le_bytes());
    b.extend(1.0f32.to_le_bytes());
    b.extend(words(&[x, y, units.len() as i32, 76, 0, 0, 0, 0, 0]));
    b.extend(0u32.to_le_bytes());
    let mut tail: Vec<u8> = units.iter().flat_map(|u| u.to_le_bytes()).collect();
    while !tail.len().is_multiple_of(4) {
        tail.push(0);
    }
    let off_dx = 76 + tail.len();
    let n = b.len();
    b[n - 4..].copy_from_slice(&(off_dx as u32).to_le_bytes());
    b.extend(tail);
    b.extend(vec![0u8; units.len() * 4]);
    rec(84, &b)
}

fn table() -> Vec<u8> {
    assemble(&[
        create_pen(1, 0),
        select(1),
        move_to(0, 0),
        line_to(199, 0),
        line_to(199, 99),
        line_to(0, 99),
        line_to(0, 0),
        create_brush(2, [255, 0, 0]),
        select(2),
        pat_blt(10, 10, 80, 40),
        create_font(3, -20),
        select(3),
        text_align(24),
        text_out(20, 80, "Hello"),
        rec(58, &words(&[10])),
    ])
}

fn assemble(records: &[Vec<u8>]) -> Vec<u8> {
    let body: usize = records.iter().map(Vec::len).sum();
    let total = 88 + body + 20;
    let mut out = header(200, 100, total as u32, records.len() as u32 + 2);
    for r in records {
        out.extend(r);
    }
    out.extend(eof());
    out
}

// ---- a drawing with a logo (IMAGE), a table (OLE2FRAME) and a line on a frozen layer ------------------

/// An A3 sheet: a line on layer 0, a line on the frozen layer `Frozen`, the IMAGE `C:\\art\\Logo.PNG` (the drawing's
/// own path, of which only the file name counts) and an OLE2FRAME table.
fn drawing(dir: &Path) -> PathBuf {
    let mut doc = CadDocument::new();
    let mut frozen = Layer::new("Frozen");
    frozen.freeze();
    frozen.handle = doc.allocate_handle();
    doc.layers.add(frozen).expect("layer");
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
    let def_handle = def.handle;
    doc.objects
        .insert(def_handle, ObjectType::ImageDefinition(def));
    let mut image = RasterImage::new("C:\\art\\Logo.PNG", Vector3::new(50.0, 40.0, 0.0), 4.0, 4.0);
    image.u_vector = Vector3::new(10.0, 0.0, 0.0);
    image.v_vector = Vector3::new(0.0, 10.0, 0.0);
    image.definition_handle = Some(def_handle);
    doc.add_entity_to_layout(EntityType::RasterImage(image), SHEET)
        .expect("image");
    for (layer, y) in [("0", 10.0), ("Frozen", 20.0)] {
        let mut line = Line::from_coords(10.0, y, 0.0, 60.0, y, 0.0);
        line.common.layer = layer.into();
        doc.add_entity_to_layout(EntityType::Line(line), SHEET)
            .expect("line");
    }
    let mut ole = Ole2Frame::new();
    ole.upper_left_corner = Vector3::new(100.0, 200.0, 0.0);
    ole.lower_right_corner = Vector3::new(150.0, 175.0, 0.0);
    ole.ole_object_type = OleObjectType::Embedded;
    ole.is_paper_space = true;
    ole.envelope = OleFrameEnvelope::Geometry {
        marker: 0x5580,
        upper_right: Vector3::new(150.0, 200.0, 0.0),
        lower_left: Vector3::new(100.0, 175.0, 0.0),
        extension_records: BinaryRecord::split(&[0u8; 26], 26),
    };
    let mut root = CompoundStorage::root();
    root.entries.push(CompoundEntry::Stream(CompoundStream {
        name: "CONTENTS".into(),
        class_id: [0; 16],
        state_bits: 0,
        creation_time: 0,
        modified_time: 0,
        content: CompoundStreamContent::Binary(BinaryRecord::split(&table(), 4096)),
    }));
    ole.storage.compound_file = Some(CompoundFile {
        root,
        ..CompoundFile::default()
    });
    doc.add_entity_to_layout(EntityType::Ole2Frame(Box::new(ole)), SHEET)
        .expect("ole");
    let path = dir.join("plan.dwg");
    fs::write(&path, DwgWriter::write_to_vec(&doc).expect("write")).unwrap();
    path
}

/// `viprs plot` of the drawing into `dir/out.pdf` with `extra` flags and `env`.
fn plot(dir: &Path, extra: &[&str], env: &[(&str, &str)]) -> (Output, PathBuf) {
    let dwg = dir.join("plan.dwg");
    let out_pdf = dir.join("out.pdf");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&out_pdf),
        "--unit",
        "mm",
        "--layout",
        SHEET,
        "--ctb",
        "none",
    ];
    args.extend(extra);
    (go(&args, env), out_pdf)
}

fn ops(pdf: &Path, name: &str) -> usize {
    let doc = Document::load(pdf).unwrap();
    let id = doc.get_pages()[&1];
    doc.get_and_decode_page_content(id)
        .unwrap()
        .operations
        .iter()
        .filter(|o| o.operator == name)
        .count()
}

/// A scratch directory with the drawing, an `art` directory holding `logo.png` (in lower case, the drawing says
/// `Logo.PNG`) and an empty config directory.
fn setup(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(tag);
    drawing(&dir);
    let art = dir.join("art");
    fs::create_dir_all(&art).unwrap();
    fs::write(art.join("logo.png"), logo_png()).unwrap();
    let cfg = dir.join("cfg");
    (dir, art, cfg)
}

// ---- the flags ---------------------------------------------------------------------------------------

#[test]
fn without_the_flags_the_table_the_logo_and_the_frozen_line_are_dropped() {
    let (dir, _, _) = setup("none");
    let (out, pdf) = plot(&dir, &[], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "Do"), 0, "no logo");
    assert_eq!(ops(&pdf, "l"), 1, "only the line on layer 0");
}

#[test]
fn ole_previews_draws_the_table_from_its_preview() {
    let (dir, _, _) = setup("ole");
    let (out, pdf) = plot(&dir, &["--ole-previews"], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(ops(&pdf, "l") > 1, "the frame of the table adds lines");
}

#[test]
fn all_layers_draws_the_line_on_the_frozen_layer() {
    let (dir, _, _) = setup("layers");
    let (out, pdf) = plot(&dir, &["--all-layers"], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "l"), 2);
}

#[test]
fn images_dir_places_the_logo_by_file_name_with_the_case_ignored() {
    let (dir, art, _) = setup("dir");
    let (out, pdf) = plot(&dir, &["--images", s(&art)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "Do"), 1);
    let err = stderr(&out);
    assert!(
        err.contains("note: images directory:") && err.contains(s(&art)),
        "{err}"
    );
    assert!(err.contains("note: images from: --images"), "{err}");
    assert!(!err.contains("image-not-placed"), "{err}");
}

#[test]
fn image_name_equals_file_places_one_file_under_the_name_the_drawing_uses() {
    let (dir, _, _) = setup("single");
    let other = dir.join("elsewhere.bin.png");
    fs::write(&other, logo_png()).unwrap();
    let (out, pdf) = plot(&dir, &["--image", &format!("logo.png={}", s(&other))], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "Do"), 1);
}

#[test]
fn a_missing_image_is_named_in_a_note_with_and_without_a_directory() {
    let (dir, _, _) = setup("missing");
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    for extra in [vec![], vec!["--images", s(&empty)]] {
        let (out, pdf) = plot(&dir, &extra, &[]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("note: image-not-placed Logo.PNG"),
            "{}",
            stderr(&out)
        );
        assert_eq!(ops(&pdf, "Do"), 0);
    }
}

// ---- the walk ----------------------------------------------------------------------------------------

#[test]
fn the_variable_is_the_second_level_and_the_note_names_it() {
    let (dir, art, _) = setup("env");
    let (out, pdf) = plot(&dir, &[], &[("LIBVIPRS_PLOT_IMAGES", s(&art))]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "Do"), 1);
    assert!(
        stderr(&out).contains("note: images from: LIBVIPRS_PLOT_IMAGES"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn the_stored_default_is_the_third_level_and_show_and_clear_know_it() {
    let (dir, art, cfg) = setup("stored");
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    let set = go(&["plot-defaults", "set", "--images", s(&art)], &env);
    assert_eq!(code(&set), 0, "{}", stderr(&set));
    let (out, pdf) = plot(&dir, &[], &env);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(ops(&pdf, "Do"), 1);
    assert!(
        stderr(&out).contains("note: images from: stored default"),
        "{}",
        stderr(&out)
    );
    let show = go(&["plot-defaults", "show", "--json"], &env);
    let shown = String::from_utf8_lossy(&show.stdout).into_owned();
    assert!(
        shown.contains("\"images\"") && shown.contains("stored"),
        "{shown}"
    );
    let clear = go(&["plot-defaults", "clear", "--images"], &env);
    assert_eq!(code(&clear), 0, "{}", stderr(&clear));
    let (out, pdf) = plot(&dir, &[], &env);
    assert_eq!(ops(&pdf, "Do"), 0, "{}", stderr(&out));
}

#[test]
fn the_flag_beats_the_variable_beats_the_stored_default_and_no_defaults_skips_the_last_two() {
    let (dir, art, cfg) = setup("walk");
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    assert_eq!(
        code(&go(&["plot-defaults", "set", "--images", s(&empty)], &env)),
        0
    );
    // The variable names the good directory over the empty stored one.
    let with_var = [env[0], ("LIBVIPRS_PLOT_IMAGES", s(&art))];
    let (_, pdf) = plot(&dir, &[], &with_var);
    assert_eq!(ops(&pdf, "Do"), 1);
    // The flag names the empty one over the variable.
    let (_, pdf) = plot(&dir, &["--images", s(&empty)], &with_var);
    assert_eq!(ops(&pdf, "Do"), 0);
    // --no-defaults skips the variable and the stored default, the flag still applies.
    let (out, pdf) = plot(&dir, &["--no-defaults"], &with_var);
    assert_eq!(ops(&pdf, "Do"), 0);
    assert!(
        stderr(&out).contains("images from: none"),
        "{}",
        stderr(&out)
    );
    let (_, pdf) = plot(&dir, &["--no-defaults", "--images", s(&art)], &with_var);
    assert_eq!(ops(&pdf, "Do"), 1);
}

#[test]
fn a_variable_naming_a_missing_directory_exits_1_and_writes_nothing() {
    let (dir, _, _) = setup("env-missing");
    let (out, pdf) = plot(
        &dir,
        &[],
        &[("LIBVIPRS_PLOT_IMAGES", "/nonexistent-viprs-166-images")],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("LIBVIPRS_PLOT_IMAGES"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

// ---- the limits: the core's loader, its codes, exit 1, nothing written -------------------------------

#[test]
fn an_image_file_over_the_size_cap_is_plot_file_too_large() {
    let (dir, _, _) = setup("big");
    let big = dir.join("big.png");
    let f = fs::File::create(&big).unwrap();
    f.set_len(64 * 1024 * 1024 + 1).unwrap();
    let (out, pdf) = plot(&dir, &["--image", &format!("logo.png={}", s(&big))], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-too-large"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[test]
fn an_image_file_of_an_unknown_format_is_plot_file_unrecognised() {
    let (dir, art, _) = setup("junk");
    fs::write(art.join("notes.png"), b"this is not a picture").unwrap();
    let (out, pdf) = plot(&dir, &["--images", s(&art)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-unrecognised"),
        "{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains("notes.png"), "{}", stderr(&out));
    assert!(!pdf.exists());
}

#[test]
fn an_image_declaring_too_many_pixels_is_plot_file_too_many_pixels() {
    let (dir, art, _) = setup("pixels");
    fs::write(art.join("huge.png"), png_declaring(8192, 8193)).unwrap();
    let (out, pdf) = plot(&dir, &["--images", s(&art)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-too-many-pixels"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[test]
fn the_pixels_of_all_the_images_are_held_to_a_total() {
    let (dir, art, _) = setup("total");
    for n in 0..5 {
        fs::write(art.join(format!("p{n}.png")), png_declaring(8000, 7000)).unwrap();
    }
    let (out, pdf) = plot(&dir, &["--images", s(&art)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-too-many-pixels"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[test]
fn a_stored_default_that_no_longer_exists_is_an_error() {
    let (dir, art, cfg) = setup("gone");
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    assert_eq!(
        code(&go(&["plot-defaults", "set", "--images", s(&art)], &env)),
        0
    );
    fs::remove_dir_all(&art).unwrap();
    let (out, pdf) = plot(&dir, &[], &env);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!pdf.exists());
}

// ---- usage -------------------------------------------------------------------------------------------

#[test]
fn image_without_an_equals_sign_exits_2() {
    let (dir, art, _) = setup("usage-image");
    let (out, _) = plot(&dir, &["--image", s(&art.join("logo.png"))], &[]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(stderr(&out).contains("--image"), "{}", stderr(&out));
}

#[test]
fn the_flags_belong_to_a_pdf_plot_and_say_so() {
    let (dir, _, _) = setup("usage-format");
    let out_dir = dir.join("sheets");
    let dwg = dir.join("plan.dwg");
    for (format, flag, says) in [
        ("pvec", vec!["--all-layers"], "--format pdf"),
        ("pmtiles", vec!["--all-layers"], "--format pdf"),
        ("pmtiles", vec!["--ole-previews"], "--format pdf or pvec"),
        (
            "pmtiles",
            vec!["--image", "logo.png=/art/logo.png"],
            "--format pdf or pvec",
        ),
    ] {
        let mut args = vec![
            "plot",
            s(&dwg),
            s(&out_dir),
            "--format",
            format,
            "--unit",
            "mm",
        ];
        args.extend(&flag);
        let out = go(&args, &[]);
        assert_eq!(code(&out), 2, "{format} {}: {}", flag[0], stderr(&out));
        assert!(
            stderr(&out).contains(flag[0]) && stderr(&out).contains(says),
            "{format} {}: {}",
            flag[0],
            stderr(&out)
        );
    }
}

fn plot_pvec(dir: &Path, extra: &[&str]) -> (Output, Vec<PathBuf>) {
    let dwg = dir.join("plan.dwg");
    let out_dir = dir.join("sheets");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&out_dir),
        "--format",
        "pvec",
        "--unit",
        "mm",
        "--layout",
        SHEET,
        "--ctb",
        "none",
    ];
    args.extend(extra);
    let out = go(&args, &[]);
    let mut files: Vec<PathBuf> = fs::read_dir(&out_dir)
        .map(|d| {
            d.map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|x| x == "pvec"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    (out, files)
}

fn pvec_raster_widths(pvec: &Path) -> Vec<u64> {
    let out = go(&["pvec", "rasters", s(pvec), "--json"], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    json["rasters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["width"].as_u64().unwrap())
        .collect()
}

#[test]
fn a_pvec_plot_takes_ole_previews_and_draws_the_table() {
    let entities = |out: &Output| -> u64 {
        stderr(out)
            .lines()
            .filter(|l| l.contains("written") && l.contains("entities)"))
            .map(|l| {
                l.rsplit('(')
                    .next()
                    .unwrap()
                    .split(' ')
                    .next()
                    .unwrap()
                    .parse::<u64>()
                    .unwrap()
            })
            .sum()
    };
    let (dir, _, _) = setup("pvec-ole-off");
    let (off, files) = plot_pvec(&dir, &[]);
    assert_eq!(code(&off), 0, "{}", stderr(&off));
    assert_eq!(files.len(), 1, "{}", stderr(&off));
    let (dir, _, _) = setup("pvec-ole-on");
    let (on, files) = plot_pvec(&dir, &["--ole-previews"]);
    assert_eq!(code(&on), 0, "{}", stderr(&on));
    assert_eq!(files.len(), 1, "{}", stderr(&on));
    assert!(
        entities(&on) > entities(&off),
        "the table adds entities: {} then {}",
        entities(&off),
        entities(&on)
    );
    assert!(!stderr(&on).contains("ole-previews-off"), "{}", stderr(&on));
    assert!(
        stderr(&off).contains("ole-previews-off"),
        "{}",
        stderr(&off)
    );
}

#[test]
fn a_pvec_plot_takes_image_name_equals_file_and_places_the_raster() {
    let (dir, _, _) = setup("pvec-image");
    let (bare, files) = plot_pvec(&dir, &[]);
    assert_eq!(code(&bare), 0, "{}", stderr(&bare));
    assert!(
        pvec_raster_widths(&files[0]).is_empty(),
        "no logo without the flag"
    );
    let other = dir.join("elsewhere.bin.png");
    fs::write(&other, logo_png()).unwrap();
    let named = format!("logo.png={}", s(&other));
    let (out, files) = plot_pvec(&dir, &["--image", &named]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(files.len(), 1, "{}", stderr(&out));
    assert_eq!(pvec_raster_widths(&files[0]).len(), 1, "{}", stderr(&out));
    assert!(
        !stderr(&out).contains("image-not-placed"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_pvec_plot_image_wins_over_the_file_of_that_name_in_images() {
    let (dir, art, _) = setup("pvec-image-wins");
    fs::write(art.join("logo.png"), png_declaring(1, 1)).unwrap();
    let (out, files) = plot_pvec(&dir, &["--images", s(&art)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(pvec_raster_widths(&files[0]), vec![1]);
    let (dir, art, _) = setup("pvec-image-wins-both");
    fs::write(art.join("logo.png"), png_declaring(1, 1)).unwrap();
    let other = dir.join("elsewhere.bin.png");
    fs::write(&other, logo_png()).unwrap();
    let named = format!("logo.png={}", s(&other));
    let (out, files) = plot_pvec(&dir, &["--images", s(&art), "--image", &named]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(pvec_raster_widths(&files[0]), vec![4]);
    assert!(art.join("logo.png").exists());
}

#[test]
fn a_refused_image_on_a_pvec_plot_leaves_no_output_directory() {
    let (dir, _, _) = setup("pvec-image-refused");
    let junk = dir.join("junk.png");
    fs::write(&junk, b"not an image").unwrap();
    let named = format!("logo.png={}", s(&junk));
    let (out, files) = plot_pvec(&dir, &["--image", &named]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-unrecognised"),
        "{}",
        stderr(&out)
    );
    assert!(files.is_empty());
    assert!(!dir.join("sheets").exists(), "the plot created its output");
}

#[test]
fn plot_defaults_set_images_needs_a_directory_that_exists() {
    let (dir, _, cfg) = setup("set-bad");
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    let out = go(
        &["plot-defaults", "set", "--images", s(&dir.join("nope"))],
        &env,
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!cfg.exists());
}

// ---- the docs ----------------------------------------------------------------------------------------

#[test]
fn readme_coverage_and_changelog_name_the_new_flags() {
    let read = |f: &str| fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
    let readme = read("README.md");
    for needle in [
        "--all-layers",
        "--ole-previews",
        "--images",
        "--image NAME=FILE",
        "LIBVIPRS_PLOT_IMAGES",
        "plot-defaults set --images",
        "image-not-placed",
    ] {
        assert!(
            readme.contains(needle),
            "README.md does not mention {needle}"
        );
    }
    assert!(
        read("CHANGELOG.md").contains("--all-layers"),
        "CHANGELOG.md does not mention --all-layers"
    );
    assert!(
        read("COVERAGE.md").contains("PlotImageBudget"),
        "COVERAGE.md does not mention PlotImageBudget"
    );
}
