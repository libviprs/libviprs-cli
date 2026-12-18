//! libviprs-cli#172: `viprs pvec info` and `validate` read the two component streams of libviprs/pvec#325, 27
//! `background_fill` and 28 `entity_link`. Written before the commands read them, so every cell starts red.
//! Every file is built here with PVec's own writer; nothing is committed.
#![cfg(feature = "pvec-raster")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_capabilities::Registry;
use pvec_components::{BackgroundFillStream, EntityLink, EntityLinkStream};
use pvec_facade::components::Stream;
use pvec_facade::{Bounds2, Curve, EntityId, Manifest, PvecWriter, SourceRevision};
use pvec_geometry::{Point2, Polyline};
use serde_json::Value;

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

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("stdout is not one JSON document ({e}):\n{}", stdout(out)))
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn id(n: u32) -> EntityId {
    EntityId::new(n).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-172-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn link(entity: u32, uri: &str, description: &str) -> EntityLink {
    EntityLink {
        entity: id(entity),
        uri: uri.into(),
        description: description.into(),
    }
}

/// Three lines, and the streams asked for: the hatch ids painted as the background, the links, and a
/// raw payload for capability 28 when a test wants one the decoder refuses.
fn drawing(
    dir: &Path,
    name: &str,
    background: Option<&[u32]>,
    links: Option<&[EntityLink]>,
    raw_links: Option<Vec<u8>>,
) -> PathBuf {
    let mut w = PvecWriter::new(Manifest {
        metres_per_unit: 0.001,
        bounds: Bounds2 {
            min: [0.0, 0.0],
            max: [100.0, 100.0],
        },
        capabilities: Vec::new(),
        producer_id: "viprs-cli-172".into(),
        producer_version: "1".into(),
    })
    .unwrap();
    for n in 0..3u32 {
        let y = f64::from(n) * 10.0;
        let line = Polyline::new(vec![Point2 { x: 0.0, y }, Point2 { x: 50.0, y }]).unwrap();
        w.push(id(n), &Curve::Polyline(line)).unwrap();
    }
    let registry = Registry::v1();
    if let Some(hatches) = background {
        let stream = BackgroundFillStream {
            hatches: hatches.to_vec(),
        };
        w.components(stream.into_stream(&registry).unwrap())
            .unwrap();
    }
    if let Some(links) = links {
        let stream = EntityLinkStream {
            links: links.to_vec(),
        };
        w.components(stream.into_stream(&registry).unwrap())
            .unwrap();
    }
    if let Some(payload) = raw_links {
        let version = registry.get(EntityLinkStream::CAPABILITY).unwrap().version;
        w.components(Stream {
            capability: EntityLinkStream::CAPABILITY,
            version,
            payload,
        })
        .unwrap();
    }
    let path = dir.join(name);
    std::fs::write(&path, w.finish().unwrap()).unwrap();
    path
}

fn two_links() -> Vec<EntityLink> {
    vec![
        link(0, "https://example.com/a?b=c", "the site"),
        link(2, "mailto:someone@example.com", ""),
    ]
}

#[test]
fn info_json_counts_the_background_fills_and_lists_the_links_in_file_order() {
    let dir = scratch("info-json");
    let f = drawing(&dir, "a.pvec", Some(&[1, 4, 9]), Some(&two_links()), None);
    let out = run(&["pvec", "info", s(&f), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    assert_eq!(v["v"], 1, "{v}");
    assert_eq!(v["background_fills"], 3, "{v}");
    let links = v["links"].as_array().expect("links is an array");
    assert_eq!(links.len(), 2, "{v}");
    assert_eq!(links[0]["entity"], 0);
    assert_eq!(links[0]["uri"], "https://example.com/a?b=c");
    assert_eq!(links[0]["description"], "the site");
    assert_eq!(links[1]["entity"], 2);
    assert_eq!(links[1]["uri"], "mailto:someone@example.com");
    assert_eq!(links[1]["description"], "");
}

#[test]
fn info_text_says_the_same_in_two_lines() {
    let dir = scratch("info-text");
    let f = drawing(&dir, "a.pvec", Some(&[1, 4, 9]), Some(&two_links()), None);
    let out = run(&["pvec", "info", s(&f)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Background fills: 3"), "{text}");
    assert!(text.contains("Links: 2"), "{text}");
    assert!(
        text.contains("  entity 0: https://example.com/a?b=c (the site)"),
        "{text}"
    );
    assert!(
        text.contains("  entity 2: mailto:someone@example.com"),
        "{text}"
    );
}

#[test]
fn a_file_without_the_streams_says_zero_and_none_and_is_not_an_error() {
    let dir = scratch("none");
    let f = drawing(&dir, "plain.pvec", None, None, None);
    let v = json(&run(&["pvec", "info", s(&f), "--json"]));
    assert_eq!(v["background_fills"], 0, "{v}");
    assert_eq!(v["links"], serde_json::json!([]), "{v}");
    let text = stdout(&run(&["pvec", "info", s(&f)]));
    assert!(text.contains("Background fills: 0"), "{text}");
    assert!(text.contains("Links: 0"), "{text}");
}

#[test]
fn info_still_names_both_streams_in_the_stream_table() {
    let dir = scratch("names");
    let f = drawing(&dir, "a.pvec", Some(&[1]), Some(&two_links()), None);
    let v = json(&run(&["pvec", "info", s(&f), "--json"]));
    let names: Vec<(u64, &str)> = v["streams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["capability"].as_u64().unwrap(),
                x["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(names.contains(&(27, "background_fill")), "{names:?}");
    assert!(names.contains(&(28, "entity_link")), "{names:?}");
}

#[test]
fn validate_accepts_a_file_whose_two_streams_decode() {
    let dir = scratch("validate-ok");
    let f = drawing(&dir, "a.pvec", Some(&[1, 4]), Some(&two_links()), None);
    let out = run(&["pvec", "validate", s(&f), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    assert_eq!(v["valid"], true, "{v}");
    assert_eq!(v["undecoded_streams"], serde_json::json!([]), "{v}");
}

#[test]
fn validate_reports_a_link_stream_that_does_not_decode_and_the_file_still_conforms() {
    // One record whose URI is a file path: a checksum-valid payload the decoder refuses (COMP-29).
    let uri = b"file:///etc/passwd";
    let mut payload = 1u32.to_le_bytes().to_vec();
    payload.extend(0u32.to_le_bytes());
    payload.extend((uri.len() as u16).to_le_bytes());
    payload.extend(uri);
    payload.extend(0u16.to_le_bytes());
    assert!(
        EntityLinkStream::decode(&payload).is_err(),
        "the payload must not decode"
    );

    let dir = scratch("validate-bad");
    let f = drawing(&dir, "bad.pvec", None, None, Some(payload));
    let out = run(&["pvec", "validate", s(&f), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    let undecoded = v["undecoded_streams"].as_array().expect("an array");
    assert_eq!(undecoded.len(), 1, "{v}");
    assert_eq!(undecoded[0]["capability"], 28);
    assert_eq!(undecoded[0]["name"], "entity_link");
    let text = stdout(&run(&["pvec", "validate", s(&f)]));
    assert!(
        text.contains("stream 28 (entity_link) does not decode"),
        "{text}"
    );
}

#[test]
fn info_on_a_link_stream_that_does_not_decode_exits_1_and_names_the_stream() {
    let uri = b"javascript:alert(1)";
    let mut payload = 1u32.to_le_bytes().to_vec();
    payload.extend(0u32.to_le_bytes());
    payload.extend((uri.len() as u16).to_le_bytes());
    payload.extend(uri);
    payload.extend(0u16.to_le_bytes());
    let dir = scratch("info-bad");
    let f = drawing(&dir, "bad.pvec", None, None, Some(payload));
    let out = run(&["pvec", "info", s(&f)]);
    assert_eq!(code(&out), 1, "{}", stdout(&out));
    assert!(stderr(&out).contains("entity_link"), "{}", stderr(&out));
}

fn with_source_revision(dir: &Path, name: &str, record: Option<&SourceRevision>) -> PathBuf {
    let mut w = PvecWriter::new(Manifest {
        metres_per_unit: 0.001,
        bounds: Bounds2 {
            min: [0.0, 0.0],
            max: [100.0, 100.0],
        },
        capabilities: Vec::new(),
        producer_id: "viprs-cli-192".into(),
        producer_version: "1".into(),
    })
    .unwrap();
    let line = Polyline::new(vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 50.0, y: 0.0 }]).unwrap();
    w.push(id(0), &Curve::Polyline(line)).unwrap();
    if let Some(record) = record {
        w.source_revision(record).unwrap();
    }
    let path = dir.join(name);
    std::fs::write(&path, w.finish().unwrap()).unwrap();
    path
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn record() -> SourceRevision {
    SourceRevision::new([0xab; 32], 4096, [0x07; 32], 3, "plan-3.dwg".into())
}

#[test]
fn info_json_prints_the_source_revision_record() {
    let dir = scratch("source-revision-json");
    let f = with_source_revision(&dir, "a.pvec", Some(&record()));
    let out = run(&["pvec", "info", s(&f), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    let r = &v["source_revision"];
    assert_eq!(r["source_digest"], hex(&[0xab; 32]), "{v}");
    assert_eq!(r["source_length"], 4096, "{v}");
    assert_eq!(r["producer_params"], hex(&[0x07; 32]), "{v}");
    assert_eq!(r["source_kind"], 3, "{v}");
    assert_eq!(r["label"], "plan-3.dwg", "{v}");
}

#[test]
fn info_text_prints_the_source_revision_record_after_the_scale() {
    let dir = scratch("source-revision-text");
    let f = with_source_revision(&dir, "a.pvec", Some(&record()));
    let out = run(&["pvec", "info", s(&f)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    let line = text
        .lines()
        .find(|l| l.starts_with("Source revision:"))
        .unwrap_or_else(|| panic!("no Source revision line:\n{text}"));
    for part in [hex(&[0xab; 32]), "4096".to_owned(), "plan-3.dwg".to_owned()] {
        assert!(line.contains(&part), "{line}");
    }
    assert!(
        text.find("Scale:").unwrap() < text.find("Source revision:").unwrap(),
        "{text}"
    );
}

#[test]
fn a_file_without_the_record_prints_nothing_about_it() {
    let dir = scratch("source-revision-absent");
    let f = with_source_revision(&dir, "a.pvec", None);
    let out = run(&["pvec", "info", s(&f)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        !stdout(&out).contains("Source revision"),
        "{}",
        stdout(&out)
    );
    let out = run(&["pvec", "info", s(&f), "--json"]);
    assert!(json(&out).get("source_revision").is_none());
}
