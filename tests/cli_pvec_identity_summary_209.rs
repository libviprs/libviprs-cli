#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_facade::{Bounds2, Curve, EntityId, Manifest, PvecReader, PvecWriter};
use pvec_geometry::{Point2, Polyline};
use serde_json::{Value, json};

#[track_caller]
fn ok(args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(args)
        .output()
        .expect("viprs must spawn");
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
    let dir = std::env::temp_dir().join(format!("viprs-id-209-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn id(n: u32) -> EntityId {
    EntityId::new(n).unwrap()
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

fn summary_line(report: &Value) -> String {
    let i = &report["identity"];
    format!(
        "identity: revision {}, carried {}, changed {}, retired {}, allocated {}, weak {}",
        i["ordinal"], i["carried"], i["changed"], i["retired"], i["allocated"], i["weak"]
    )
}

fn report_of(artifact: &Path) -> Value {
    let path = format!("{}.report.json", s(artifact));
    serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
        .expect("the report is JSON")
}

fn model(input: &Path, out_dir: &Path, extra: &[&str]) -> Output {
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
    ok(&args)
}

fn identity_lines(err: &str) -> Vec<&str> {
    err.lines()
        .filter(|l| l.contains("identity: revision"))
        .collect()
}

#[test]
fn a_second_revision_prints_what_carried_changed_retired_and_was_allocated() {
    let dir = scratch("model");
    let first = model(
        &drawing(&dir.join("d0"), None, None),
        &dir.join("r0"),
        &["--identity"],
    );
    let first_report = report_of(&dir.join("r0/plan.pvec"));
    let err = stderr(&first);
    let lines: Vec<&str> = identity_lines(&err).into_iter().map(str::trim).collect();
    assert_eq!(
        lines,
        [format!("model  {}", summary_line(&first_report))],
        "{err}"
    );

    let second = model(
        &drawing(&dir.join("d1"), Some(2), Some(4)),
        &dir.join("r1"),
        &[
            "--previous",
            s(&dir.join("r0/plan.pvec")),
            "--previous-id-map",
            s(&dir.join("r0/plan.pvec.idmap")),
        ],
    );
    let report = report_of(&dir.join("r1/plan.pvec"));
    assert_eq!(report["identity"]["ordinal"], 1, "{report}");
    assert!(
        report["identity"]["retired"].as_u64().unwrap() >= 1,
        "{report}"
    );
    assert!(
        report["identity"]["changed"].as_u64().unwrap() >= 1,
        "{report}"
    );
    let err = stderr(&second);
    let lines: Vec<&str> = identity_lines(&err).into_iter().map(str::trim).collect();
    assert_eq!(
        lines,
        [format!("model  {}", summary_line(&report))],
        "{err}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nothing_is_printed_without_an_identity_flag() {
    let dir = scratch("none");
    let out = model(&drawing(&dir.join("d"), None, None), &dir.join("r"), &[]);
    assert!(!stderr(&out).contains("identity:"), "{}", stderr(&out));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_paper_layout_run_prints_one_summary_for_each_sheet_it_wrote() {
    let dir = scratch("sheets");
    let input =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vector/sample_AC1018.dwg");
    let out_dir = dir.join("r0");
    let out = ok(&["pvec", "convert", s(&input), s(&out_dir), "--identity"]);
    let mut sheets: Vec<PathBuf> = std::fs::read_dir(&out_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "pvec"))
        .collect();
    sheets.sort();
    assert!(sheets.len() >= 2, "{sheets:?}");
    let err = stderr(&out);
    let lines = identity_lines(&err);
    assert_eq!(lines.len(), sheets.len(), "{err}");
    for sheet in &sheets {
        let line = summary_line(&report_of(sheet));
        assert!(
            lines.iter().any(|l| l.trim_end().ends_with(&line)),
            "{line}\n{err}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pdf_page_with_twin_curves_prints_its_summary_and_counts_weak_ids() {
    let dir = scratch("pdf");
    let pdf = dir.join("page.pdf");
    let bytes = {
        let content = "0 0 m 100 100 l S\n0 0 m 100 100 l S\n200 200 m 300 250 l S\n";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Contents 4 0 R >>"
                .to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (n, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", n + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
        );
        for at in &offsets {
            out.extend_from_slice(format!("{at:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                offsets.len() + 1
            )
            .as_bytes(),
        );
        out
    };
    std::fs::write(&pdf, bytes).unwrap();
    let out_dir = dir.join("out");
    let out = ok(&["pvec", "convert", s(&pdf), s(&out_dir), "--identity"]);
    let artifact = out_dir.join("page.pvec");
    let report = report_of(&artifact);
    assert!(
        report["identity"]["weak"].as_u64().unwrap() >= 2,
        "{report}"
    );
    let err = stderr(&out);
    let expected = format!("page 1  {}", summary_line(&report));
    assert!(
        err.lines().any(|l| l.trim_end() == expected),
        "{expected}\n{err}"
    );
    let weak = PvecReader::open(std::fs::read(&artifact).unwrap())
        .unwrap()
        .weak_ids()
        .unwrap();
    let listed = stdout(&ok(&["pvec", "ids", s(&artifact), "--weak"]));
    let ids: Vec<u64> = listed
        .lines()
        .map(|l| l.split('\t').nth(1).unwrap().parse().unwrap())
        .collect();
    assert_eq!(
        ids,
        weak.iter().map(|w| w.get()).collect::<Vec<_>>(),
        "{listed}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

fn weak_drawing(dir: &Path, weak: &[&[u8]]) -> PathBuf {
    let mut w = PvecWriter::new(Manifest {
        metres_per_unit: 1.0,
        bounds: Bounds2 {
            min: [0.0, 0.0],
            max: [100.0, 100.0],
        },
        capabilities: Vec::new(),
        producer_id: "viprs-cli-209".into(),
        producer_version: "1".into(),
    })
    .unwrap();
    w.identity(5, b"plan", None).unwrap();
    if !weak.is_empty() {
        w.weak(weak).unwrap();
    }
    for n in 0..4u32 {
        let y = f64::from(n) * 10.0;
        let line = Polyline::new(vec![Point2 { x: 0.0, y }, Point2 { x: 5.0, y }]).unwrap();
        w.push_keyed(id(n), format!("k{n}").as_bytes(), &Curve::Polyline(line))
            .unwrap();
    }
    let (bytes, _map) = w.finish_with_id_map().unwrap();
    let path = dir.join(format!("weak-{}.pvec", weak.len()));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn id_of(file: &Path, entity: u32) -> u64 {
    PvecReader::open(std::fs::read(file).unwrap())
        .unwrap()
        .stable_ids()
        .unwrap()
        .into_iter()
        .find(|(e, _)| e.index() == entity)
        .unwrap()
        .1
        .get()
}

#[test]
fn ids_keeps_two_columns_and_weak_lists_only_the_weak_entities() {
    let dir = scratch("ids");
    let f = weak_drawing(&dir, &[b"k1", b"k3"]);
    let all = stdout(&ok(&["pvec", "ids", s(&f)]));
    assert_eq!(all.lines().count(), 4, "{all}");
    assert!(all.lines().all(|l| l.split('\t').count() == 2), "{all}");
    let weak = stdout(&ok(&["pvec", "ids", s(&f), "--weak"]));
    assert_eq!(weak, format!("1\t{}\n3\t{}\n", id_of(&f, 1), id_of(&f, 3)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ids_json_rows_carry_weak_and_the_flag_filters_them() {
    let dir = scratch("ids-json");
    let f = weak_drawing(&dir, &[b"k1", b"k3"]);
    let v = json_of(&ok(&["pvec", "ids", s(&f), "--json"]));
    let weak: Vec<bool> = v["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["weak"].as_bool().unwrap())
        .collect();
    assert_eq!(weak, [false, true, false, true], "{v}");
    let v = json_of(&ok(&["pvec", "ids", s(&f), "--weak", "--json"]));
    assert_eq!(
        v["ids"],
        json!([
            {"entity": 1, "id": id_of(&f, 1), "weak": true},
            {"entity": 3, "id": id_of(&f, 3), "weak": true},
        ]),
        "{v}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn info_adds_the_weak_count_to_the_identity_line_and_the_json() {
    let dir = scratch("info");
    let f = weak_drawing(&dir, &[b"k1", b"k3"]);
    let text = stdout(&ok(&["pvec", "info", s(&f)]));
    let line = text.lines().find(|l| l.starts_with("Identity:")).unwrap();
    assert!(line.ends_with(", scheme 5, weak 2"), "{line}");
    let v = json_of(&ok(&["pvec", "info", s(&f), "--json"]));
    assert_eq!(v["identity"]["weak"], 2, "{v}");
    let solid = weak_drawing(&dir, &[]);
    let text = stdout(&ok(&["pvec", "info", s(&solid)]));
    let line = text.lines().find(|l| l.starts_with("Identity:")).unwrap();
    assert!(line.ends_with(", scheme 5, weak 0"), "{line}");
    assert_eq!(stdout(&ok(&["pvec", "ids", s(&solid), "--weak"])), "");
    let _ = std::fs::remove_dir_all(dir);
}
