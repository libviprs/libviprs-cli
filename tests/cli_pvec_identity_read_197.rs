#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_facade::{PvecReader, Resolution};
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-id-197-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn drawing(dir: &Path, moved: Option<usize>, removed: Option<usize>) -> PathBuf {
    use acadrust::entities::Line;
    use acadrust::{CadDocument, DxfWriter, EntityType};
    std::fs::create_dir_all(dir).unwrap();
    let mut doc = CadDocument::new();
    for n in 0..5usize {
        if removed == Some(n) {
            continue;
        }
        let y = n as f64 * 10.0;
        let end = if moved == Some(n) { 25.0 } else { 10.0 };
        doc.add_entity(EntityType::Line(Line::from_coords(
            0.0, y, 0.0, end, y, 0.0,
        )))
        .expect("the line is added");
    }
    let path = dir.join("plan.dxf");
    std::fs::write(
        &path,
        DxfWriter::new(&doc).write_to_vec().expect("the DXF writes"),
    )
    .unwrap();
    path
}

fn convert(input: &Path, out_dir: &Path, extra: &[&str]) -> PathBuf {
    let mut args = vec![
        "pvec",
        "convert",
        s(input),
        s(out_dir),
        "--model",
        "--unit",
        "m",
    ];
    args.extend_from_slice(extra);
    let out = run(&args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    out_dir.join("plan.pvec")
}

fn reader(file: &Path) -> PvecReader {
    PvecReader::open(std::fs::read(file).unwrap()).expect("PVec's reader opens the artifact")
}

struct Lineage {
    first: PathBuf,
    second: PathBuf,
}

fn two_revisions(tag: &str) -> (PathBuf, Lineage) {
    let dir = scratch(tag);
    let first = convert(
        &drawing(&dir.join("d0"), None, None),
        &dir.join("r0"),
        &["--identity"],
    );
    let second = convert(
        &drawing(&dir.join("d1"), Some(2), Some(4)),
        &dir.join("r1"),
        &[
            "--previous",
            s(&first),
            "--previous-id-map",
            s(&dir.join("r0/plan.pvec.idmap")),
        ],
    );
    (dir, Lineage { first, second })
}

#[test]
fn info_text_prints_identity_digest_and_format() {
    let (dir, l) = two_revisions("info-text");
    for (file, ordinal) in [(&l.first, 0), (&l.second, 1)] {
        let out = run(&["pvec", "info", s(file)]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        let text = stdout(&out);
        let r = reader(file);
        let h = r.identity().unwrap().unwrap();
        assert_eq!(h.ordinal, ordinal);
        let identity = format!(
            "Identity: lineage {}, revision {}, parent {}, next id {}, scheme {}, weak {}",
            hex(&h.lineage),
            h.ordinal,
            hex(&h.parent),
            h.next_id,
            h.scheme,
            r.weak_ids().unwrap().len()
        );
        assert!(text.lines().any(|l| l == identity), "{identity}\n{text}");
        let d = r.descriptor().unwrap();
        let digest = format!("Artifact digest: {}", hex(&d.artifact_digest.unwrap()));
        assert!(text.lines().any(|l| l == digest), "{digest}\n{text}");
        let format = format!("Format: {}.{}.{}", d.format.0, d.format.1, d.format.2);
        assert!(text.lines().any(|l| l == format), "{format}\n{text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn info_json_has_identity_artifact_digest_and_format() {
    let (dir, l) = two_revisions("info-json");
    let out = run(&["pvec", "info", s(&l.second), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    let r = reader(&l.second);
    let h = r.identity().unwrap().unwrap();
    let d = r.descriptor().unwrap();
    let id = &v["identity"];
    assert_eq!(id["lineage"], hex(&h.lineage), "{v}");
    assert_eq!(id["ordinal"], 1, "{v}");
    assert_eq!(id["parent"], hex(&h.parent), "{v}");
    assert_eq!(id["next_id"], h.next_id, "{v}");
    assert_eq!(id["scheme"], h.scheme, "{v}");
    assert_eq!(id["id_map"], hex(&h.id_map), "{v}");
    assert_eq!(id["page_encoding"], h.page_encoding, "{v}");
    assert_eq!(id["flags"], h.flags, "{v}");
    assert_eq!(id["weak"], r.weak_ids().unwrap().len(), "{v}");
    assert_eq!(
        v["artifact_digest"],
        hex(&d.artifact_digest.unwrap()),
        "{v}"
    );
    assert_eq!(
        v["format"],
        format!("{}.{}.{}", d.format.0, d.format.1, d.format.2),
        "{v}"
    );
    let first_digest = reader(&l.first)
        .descriptor()
        .unwrap()
        .artifact_digest
        .unwrap();
    assert_eq!(id["parent"], hex(&first_digest), "{v}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_file_with_no_identity_says_none_and_null() {
    let dir = scratch("none");
    let plain = convert(&drawing(&dir.join("d"), None, None), &dir.join("r"), &[]);
    let out = run(&["pvec", "info", s(&plain)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out).lines().any(|l| l == "Identity: none"),
        "{}",
        stdout(&out)
    );
    let out = run(&["pvec", "info", s(&plain), "--json"]);
    let v = json(&out);
    assert!(v.get("identity").is_some_and(Value::is_null), "{v}");
    assert!(v["artifact_digest"].is_string(), "{v}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_digest_info_prints_is_the_one_validate_verifies() {
    let (dir, l) = two_revisions("digest");
    let out = run(&["pvec", "validate", s(&l.second), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(json(&out)["artifact_digest"], "verified");
    let out = run(&["pvec", "info", s(&l.second), "--json"]);
    let digest = reader(&l.second)
        .descriptor()
        .unwrap()
        .artifact_digest
        .unwrap();
    assert_eq!(json(&out)["artifact_digest"], hex(&digest));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ids_lists_each_entity_with_its_stable_id() {
    let (dir, l) = two_revisions("ids");
    let want: Vec<(u32, u64)> = reader(&l.second)
        .stable_ids()
        .unwrap()
        .iter()
        .map(|(e, id)| (e.index(), id.get()))
        .collect();
    assert_eq!(want.len(), 4);
    let out = run(&["pvec", "ids", s(&l.second)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let got: Vec<(u32, u64)> = stdout(&out)
        .lines()
        .map(|line| {
            let (e, id) = line.split_once('\t').unwrap_or_else(|| panic!("{line:?}"));
            (e.parse().unwrap(), id.parse().unwrap())
        })
        .collect();
    assert_eq!(got, want);
    let out = run(&["pvec", "ids", s(&l.second), "--json"]);
    let v = json(&out);
    assert_eq!(v["v"], 1, "{v}");
    let rows: Vec<(u64, u64)> = v["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["entity"].as_u64().unwrap(), r["id"].as_u64().unwrap()))
        .collect();
    let want_json: Vec<(u64, u64)> = want.iter().map(|(e, id)| (u64::from(*e), *id)).collect();
    assert_eq!(rows, want_json);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ids_of_a_file_without_identity_prints_nothing() {
    let dir = scratch("ids-none");
    let plain = convert(&drawing(&dir.join("d"), None, None), &dir.join("r"), &[]);
    let out = run(&["pvec", "ids", s(&plain)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(stdout(&out), "");
    let out = run(&["pvec", "ids", s(&plain), "--json"]);
    assert_eq!(json(&out)["ids"], Value::Array(Vec::new()));
    let _ = std::fs::remove_dir_all(dir);
}

fn verdicts(file: &Path, lineage: &str, seen: &str, ids: &[u64]) -> Vec<String> {
    let mut args = vec![
        "pvec",
        "resolve",
        s(file),
        "--lineage",
        lineage,
        "--seen",
        seen,
    ];
    let ids: Vec<String> = ids.iter().map(u64::to_string).collect();
    args.extend(ids.iter().map(String::as_str));
    args.push("--json");
    let out = run(&args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    v["results"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .map(|r| r["resolution"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn resolve_says_exact_changed_gone_and_unknown() {
    let (dir, l) = two_revisions("resolve");
    let old = reader(&l.first);
    let old_ids: Vec<u64> = old
        .stable_ids()
        .unwrap()
        .iter()
        .map(|(_, id)| id.get())
        .collect();
    let lineage = hex(&old.identity().unwrap().unwrap().lineage);
    let got = verdicts(&l.second, &lineage, "0", &old_ids);
    let count = |word: &str| got.iter().filter(|g| *g == word).count();
    assert_eq!(
        (
            count("exact"),
            count("changed"),
            count("gone"),
            count("unknown")
        ),
        (3, 1, 1, 0),
        "{got:?}"
    );
    let new = reader(&l.second);
    let lineage_bytes = old.identity().unwrap().unwrap().lineage;
    let from_facade: Vec<&str> = old_ids
        .iter()
        .map(|id| {
            match new
                .resolve(&lineage_bytes, 0, pvec_facade::StableId::new(*id))
                .unwrap()
            {
                Resolution::Exact(_) => "exact",
                Resolution::Changed(_) => "changed",
                Resolution::Gone => "gone",
                _ => "other",
            }
        })
        .collect();
    assert_eq!(got, from_facade);

    let elsewhere = verdicts(&l.second, &"00".repeat(16), "0", &old_ids);
    assert!(elsewhere.iter().all(|w| w == "unknown"), "{elsewhere:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn resolve_text_has_one_line_per_id() {
    let (dir, l) = two_revisions("resolve-text");
    let old = reader(&l.first);
    let ids: Vec<String> = old
        .stable_ids()
        .unwrap()
        .iter()
        .map(|(_, id)| id.get().to_string())
        .collect();
    let lineage = hex(&old.identity().unwrap().unwrap().lineage);
    let mut args = vec![
        "pvec",
        "resolve",
        s(&l.second),
        "--lineage",
        &lineage,
        "--seen",
        "0",
    ];
    args.extend(ids.iter().map(String::as_str));
    let out = run(&args);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let text = stdout(&out);
    assert_eq!(text.lines().count(), ids.len(), "{text}");
    for (line, id) in text.lines().zip(&ids) {
        assert!(line.starts_with(&format!("{id}\t")), "{line}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn resolve_on_a_file_without_identity_is_unknown() {
    let dir = scratch("resolve-none");
    let plain = convert(&drawing(&dir.join("d"), None, None), &dir.join("r"), &[]);
    let got = verdicts(&plain, &"ab".repeat(16), "0", &[0, 1]);
    assert_eq!(got, ["unknown", "unknown"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bad_arguments_are_usage_errors() {
    let (dir, l) = two_revisions("usage");
    let good = "ab".repeat(16);
    for args in [
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            "xyz",
            "--seen",
            "0",
            "1",
        ],
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            "abcd",
            "--seen",
            "0",
            "1",
        ],
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            &"zz".repeat(16),
            "--seen",
            "0",
            "1",
        ],
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            &good,
            "--seen",
            "x",
            "1",
        ],
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            &good,
            "--seen",
            "0",
            "one",
        ],
        vec![
            "pvec",
            "resolve",
            s(&l.second),
            "--lineage",
            &good,
            "--seen",
            "0",
        ],
        vec!["pvec", "resolve", s(&l.second), "--seen", "0", "1"],
        vec!["pvec", "resolve", s(&l.second), "--lineage", &good, "1"],
    ] {
        let out = run(&args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(stdout(&out).is_empty(), "{args:?}");
        assert!(
            !stderr(&out).contains("unrecognized subcommand"),
            "{args:?}: {}",
            stderr(&out)
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}
