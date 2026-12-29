//! libviprs-cli#211, the PDF half: `viprs pdf layers` lists a PDF's optional content groups and writes a copy with
//! some of them shown or hidden, the real binary. Every cell reads what a conversion of the page makes of the file
//! afterwards. The PDFs are built here and are tiny.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use lopdf::{Dictionary, Document, Object, Stream, dictionary};

const CONTENT: &str = "10 10 m 200 10 l S \
    /OC /L1 BDC 10 20 m 200 20 l S EMC \
    /OC /L2 BDC 10 30 m 200 30 l S EMC \
    /OC /L3 BDC 10 40 m 200 40 l S EMC";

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
    let dir =
        std::env::temp_dir().join(format!("viprs-pdf-layers-211-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn page_document() -> (Document, lopdf::ObjectId, [lopdf::ObjectId; 3]) {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let wall =
        doc.add_object(dictionary! { "Type" => "OCG", "Name" => Object::string_literal("A-WALL") });
    let anno =
        doc.add_object(dictionary! { "Type" => "OCG", "Name" => Object::string_literal("A-ANNO") });
    let noprint = doc.add_object(dictionary! {
        "Type" => "OCG",
        "Name" => Object::string_literal("A-NOPRINT"),
        "Usage" => dictionary! { "Print" => dictionary! { "PrintState" => "OFF" } },
    });
    let content = doc.add_object(Stream::new(Dictionary::new(), CONTENT.as_bytes().to_vec()));
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Contents" => content,
        "Resources" => dictionary! {
            "Properties" => dictionary! { "L1" => wall, "L2" => anno, "L3" => noprint }
        },
    });
    doc.objects.insert(
        pages_id,
        dictionary! { "Type" => "Pages", "Kids" => vec![Object::from(page)], "Count" => 1 }.into(),
    );
    (doc, pages_id, [wall, anno, noprint])
}

fn layered_pdf() -> Vec<u8> {
    let (mut doc, pages, groups) = page_document();
    let all: Vec<Object> = groups.iter().map(|g| Object::from(*g)).collect();
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => pages,
        "OCProperties" => dictionary! {
            "OCGs" => all.clone(),
            "D" => dictionary! {
                "Order" => all.clone(),
                "ON" => all,
                "AS" => vec![Object::Dictionary(dictionary! {
                    "Event" => "Print",
                    "Category" => vec![Object::Name(b"Print".to_vec())],
                    "OCGs" => vec![Object::from(groups[2])],
                })],
            },
        },
    });
    doc.trailer.set("Root", catalog);
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn encrypted_pdf() -> Vec<u8> {
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    let (mut doc, pages, groups) = page_document();
    let catalog = doc.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => pages,
        "OCProperties" => dictionary! {
            "OCGs" => vec![Object::from(groups[0])],
            "D" => dictionary! { "BaseState" => "ON" },
        },
    });
    doc.trailer.set("Root", catalog);
    let id = Object::String(
        b"0123456789abcdef".to_vec(),
        lopdf::StringFormat::Hexadecimal,
    );
    doc.trailer.set("ID", Object::Array(vec![id.clone(), id]));
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "owner",
        user_password: "",
        key_length: 128,
        permissions: Permissions::all(),
    })
    .expect("an RC4 encryption state");
    doc.encrypt(&state).expect("encrypts");
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    out
}

fn write_pdf(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn entities(dir: &Path, pdf: &Path) -> u64 {
    let out_dir = dir.join(format!(
        "pvec-{}",
        pdf.file_stem().unwrap().to_string_lossy()
    ));
    let out = run(&["pvec", "convert", s(pdf), s(&out_dir), "--page", "1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let stem = pdf.file_stem().unwrap().to_string_lossy().into_owned();
    let info = run(&[
        "pvec",
        "info",
        s(&out_dir.join(format!("{stem}.pvec"))),
        "--json",
    ]);
    assert_eq!(code(&info), 0, "{}", stderr(&info));
    let json: serde_json::Value =
        serde_json::from_slice(&info.stdout).expect("info --json is JSON");
    json["entities"].as_u64().expect("an entity count")
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn the_listing_names_every_group_and_writes_nothing() {
    let dir = scratch("list");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    let before = std::fs::read(&pdf).unwrap();
    let out = run(&["pdf", "layers", s(&pdf)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    for name in ["A-WALL", "A-ANNO", "A-NOPRINT"] {
        assert!(stdout(&out).contains(name), "{name} in:\n{}", stdout(&out));
    }
    assert_eq!(std::fs::read(&pdf).unwrap(), before);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn the_json_listing_carries_the_flags_of_each_group() {
    let dir = scratch("json");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    let out = run(&["pdf", "layers", s(&pdf), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("--json prints JSON");
    let layers = json["layers"].as_array().expect("layers");
    let names: Vec<&str> = layers.iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["A-WALL", "A-ANNO", "A-NOPRINT"], "{json}");
    assert_eq!(layers[0]["on"], true, "{json}");
    assert_eq!(layers[0]["viewHidden"], false, "{json}");
    assert_eq!(layers[2]["printHidden"], true, "{json}");
    assert_eq!(json["pages"][0]["page"], 1, "{json}");
    assert!(json["rbGroups"].is_array(), "{json}");
    assert!(json["configs"].is_array(), "{json}");
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn hide_makes_a_group_disappear_from_the_converted_page() {
    let dir = scratch("hide");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    let out_pdf = dir.join("out.pdf");
    assert_eq!(entities(&dir, &pdf), 4);
    let out = run(&["pdf", "layers", s(&pdf), s(&out_pdf), "--hide", "A-ANNO"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let original = std::fs::read(&pdf).unwrap();
    let rewritten = std::fs::read(&out_pdf).unwrap();
    assert!(
        rewritten.starts_with(&original),
        "an incremental update keeps the original bytes"
    );
    assert_eq!(entities(&dir, &out_pdf), 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn both_flags_repeat_and_show_wins_over_the_mode() {
    let dir = scratch("show");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    let printed = dir.join("printed.pdf");
    let out = run(&["pdf", "layers", s(&pdf), s(&printed), "--mode", "print"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(entities(&dir, &printed), 3);

    let mixed = dir.join("mixed.pdf");
    let out = run(&[
        "pdf",
        "layers",
        s(&pdf),
        s(&mixed),
        "--mode",
        "print",
        "--show",
        "A-NOPRINT",
        "--hide",
        "A-WALL",
        "--hide",
        "A-ANNO",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(entities(&dir, &mixed), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn an_encrypted_file_is_refused_with_exit_1_and_writes_nothing() {
    let dir = scratch("encrypted");
    let pdf = write_pdf(&dir, "locked.pdf", &encrypted_pdf());
    let out_pdf = dir.join("out.pdf");
    let out = run(&["pdf", "layers", s(&pdf), s(&out_pdf), "--hide", "A-WALL"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("encrypted"), "{}", stderr(&out));
    assert!(!out_pdf.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn an_unknown_group_name_is_refused_and_writes_nothing() {
    let dir = scratch("unknown");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    let out_pdf = dir.join("out.pdf");
    let out = run(&["pdf", "layers", s(&pdf), s(&out_pdf), "--hide", "A-NOPE"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("A-NOPE"), "{}", stderr(&out));
    assert!(stderr(&out).contains("A-WALL"), "{}", stderr(&out));
    assert!(!out_pdf.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]
#[test]
fn a_rewrite_flag_without_an_output_is_a_usage_error() {
    let dir = scratch("usage");
    let pdf = write_pdf(&dir, "plan.pdf", &layered_pdf());
    for extra in [
        ["--hide", "A-WALL"],
        ["--show", "A-WALL"],
        ["--mode", "print"],
    ] {
        let out = run(&["pdf", "layers", s(&pdf), extra[0], extra[1]]);
        assert_eq!(code(&out), 2, "{extra:?}: {}", stderr(&out));
    }
    let out_pdf = dir.join("out.pdf");
    let out = run(&["pdf", "layers", s(&pdf), s(&out_pdf), "--json"]);
    assert_eq!(code(&out), 2, "{}", stderr(&out));
    assert!(!out_pdf.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn the_pdf_group_help_names_layers() {
    let out = run(&["pdf", "--help"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(stdout(&out).contains("layers"), "{}", stdout(&out));
}
