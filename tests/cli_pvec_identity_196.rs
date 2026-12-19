#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_facade::{PvecReader, Resolution};
use sha2::{Digest, Sha256};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(args)
        .output()
        .expect("viprs must spawn")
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
    let dir = std::env::temp_dir().join(format!("viprs-id-196-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn drawing(dir: &Path, moved: Option<usize>) -> PathBuf {
    use acadrust::entities::Line;
    use acadrust::{CadDocument, DxfWriter, EntityType};
    let mut doc = CadDocument::new();
    for n in 0..5usize {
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

fn pdf(contents: &[&str]) -> Vec<u8> {
    let content = contents.join("\n");
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |out: &mut Vec<u8>, body: &str| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", offsets.len()).as_bytes());
    };
    object(&mut out, "<< /Type /Catalog /Pages 2 0 R >>");
    object(&mut out, "<< /Type /Pages /Kids [4 0 R] /Count 1 >>");
    object(&mut out, "<< >>");
    object(
        &mut out,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources 3 0 R /Contents 5 0 R >>",
    );
    object(
        &mut out,
        &format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    );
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
    run(&args)
}

fn page(input: &Path, out_dir: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["pvec", "convert", s(input), s(out_dir)];
    args.extend_from_slice(extra);
    run(&args)
}

fn reader(file: &Path) -> PvecReader {
    PvecReader::open(std::fs::read(file).unwrap()).expect("PVec's reader opens the artifact")
}

fn identity_of(file: &Path) -> pvec_facade::IdentityHeader {
    reader(file)
        .identity()
        .expect("the identity section reads")
        .unwrap_or_else(|| panic!("{} has no identity section", file.display()))
}

fn artifact_digest(file: &Path) -> [u8; 32] {
    reader(file)
        .descriptor()
        .unwrap()
        .artifact_digest
        .expect("the artifact has a digest")
}

fn chain_conforms(old: (&Path, &Path), new: (&Path, &Path)) {
    let files = [s(old.0), s(old.1), s(new.0), s(new.1)];
    let (outcome, _) = pvec_conformance::identity_check::dispatch(&files, false, false);
    assert_eq!(
        outcome.exit,
        pvec_conformance::exit::CONFORMS,
        "{}",
        outcome.human
    );
}

#[test]
fn a_plain_conversion_has_no_identity_and_no_id_map() {
    let dir = scratch("plain");
    let out_dir = dir.join("r0");
    let out = model(&drawing(&dir, None), &out_dir, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        reader(&out_dir.join("plan.pvec"))
            .identity()
            .unwrap()
            .is_none()
    );
    assert!(!names(&out_dir).iter().any(|n| n.ends_with(".idmap")));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_first_revision_writes_the_id_map_beside_the_artifact() {
    let dir = scratch("first");
    let out_dir = dir.join("r0");
    let out = model(&drawing(&dir, None), &out_dir, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(
        names(&out_dir),
        ["plan.pvec", "plan.pvec.idmap", "plan.pvec.report.json"]
    );
    let header = identity_of(&out_dir.join("plan.pvec"));
    assert_eq!(header.ordinal, 0);
    let map = std::fs::read(out_dir.join("plan.pvec.idmap")).unwrap();
    assert_eq!(header.id_map, sha256(&map));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_second_revision_keeps_the_lineage_and_the_ids_of_what_did_not_change() {
    let dir = scratch("second");
    let (r0, r1) = (dir.join("r0"), dir.join("r1"));
    let out = model(&drawing(&dir, None), &r0, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let (parent, parent_map) = (r0.join("plan.pvec"), r0.join("plan.pvec.idmap"));
    let moved_dir = dir.join("moved");
    std::fs::create_dir_all(&moved_dir).unwrap();
    let out = model(
        &drawing(&moved_dir, Some(2)),
        &r1,
        &[
            "--previous",
            s(&parent),
            "--previous-id-map",
            s(&parent_map),
        ],
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let (old, new) = (identity_of(&parent), identity_of(&r1.join("plan.pvec")));
    assert_eq!(new.ordinal, 1);
    assert_eq!(new.lineage, old.lineage);
    assert_eq!(new.parent, artifact_digest(&parent));

    let before = reader(&parent).stable_ids().unwrap();
    let after = reader(&r1.join("plan.pvec")).stable_ids().unwrap();
    let mut kept: Vec<u64> = before.iter().map(|(_, id)| id.get()).collect();
    let mut now: Vec<u64> = after.iter().map(|(_, id)| id.get()).collect();
    kept.sort_unstable();
    now.sort_unstable();
    assert_eq!(kept, now);

    let reader_new = reader(&r1.join("plan.pvec"));
    let verdicts: Vec<Resolution> = before
        .iter()
        .map(|(_, id)| reader_new.resolve(&old.lineage, 0, *id).unwrap())
        .collect();
    let changed = verdicts
        .iter()
        .filter(|v| matches!(v, Resolution::Changed(_)))
        .count();
    let exact = verdicts
        .iter()
        .filter(|v| matches!(v, Resolution::Exact(_)))
        .count();
    assert_eq!((changed, exact), (1, 4), "{verdicts:?}");

    chain_conforms(
        (&parent, &parent_map),
        (&r1.join("plan.pvec"), &r1.join("plan.pvec.idmap")),
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_compiles_of_the_same_inputs_are_the_same_bytes() {
    let dir = scratch("same-inputs");
    let input = drawing(&dir, None);
    let (a, b) = (dir.join("a"), dir.join("b"));
    for out_dir in [&a, &b] {
        let out = model(&input, out_dir, &["--identity"]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    }
    let paths = [
        a.join("plan.pvec"),
        a.join("plan.pvec.idmap"),
        b.join("plan.pvec"),
        b.join("plan.pvec.idmap"),
    ];
    let files = [s(&paths[0]), s(&paths[1]), s(&paths[2]), s(&paths[3])];
    let (outcome, _) = pvec_conformance::identity_check::dispatch(&files, true, false);
    assert_eq!(
        outcome.exit,
        pvec_conformance::exit::CONFORMS,
        "{}",
        outcome.human
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn spilling_gives_the_same_artifact_and_the_same_map() {
    let dir = scratch("spill");
    let input = drawing(&dir, None);
    let (plain, spilled, root) = (dir.join("plain"), dir.join("spilled"), dir.join("spill"));
    let out = model(&input, &plain, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let out = model(
        &input,
        &spilled,
        &[
            "--identity",
            "--spill-dir",
            s(&root),
            "--spill-budget",
            "4096",
        ],
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    for name in ["plan.pvec", "plan.pvec.idmap"] {
        assert_eq!(
            std::fs::read(plain.join(name)).unwrap(),
            std::fs::read(spilled.join(name)).unwrap(),
            "{name}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pdf_page_has_both_revisions() {
    let dir = scratch("pdf");
    let (first, second) = (dir.join("first"), dir.join("second"));
    let keep = "10 10 m 200 10 l S";
    let other = "20 40 m 300 40 l S";
    let moved = "20 60 m 300 60 l S";
    let (a, b) = (dir.join("a.pdf"), dir.join("b.pdf"));
    std::fs::write(&a, pdf(&[keep, other])).unwrap();
    std::fs::write(&b, pdf(&[keep, moved])).unwrap();

    let out = page(&a, &first, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(
        names(&first),
        ["a.pvec", "a.pvec.idmap", "a.pvec.report.json"]
    );
    let old = identity_of(&first.join("a.pvec"));
    assert_eq!(old.ordinal, 0);
    assert_eq!(
        old.id_map,
        sha256(&std::fs::read(first.join("a.pvec.idmap")).unwrap())
    );

    let out = page(
        &b,
        &second,
        &[
            "--previous",
            s(&first.join("a.pvec")),
            "--previous-id-map",
            s(&first.join("a.pvec.idmap")),
        ],
    );
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let new = identity_of(&second.join("b.pvec"));
    assert_eq!(new.ordinal, 1);
    assert_eq!(new.lineage, old.lineage);
    assert_eq!(new.parent, artifact_digest(&first.join("a.pvec")));
    let before: Vec<u64> = reader(&first.join("a.pvec"))
        .stable_ids()
        .unwrap()
        .iter()
        .map(|(_, id)| id.get())
        .collect();
    let after: Vec<u64> = reader(&second.join("b.pvec"))
        .stable_ids()
        .unwrap()
        .iter()
        .map(|(_, id)| id.get())
        .collect();
    assert_eq!(before.iter().filter(|id| after.contains(id)).count(), 1);
    chain_conforms(
        (&first.join("a.pvec"), &first.join("a.pvec.idmap")),
        (&second.join("b.pvec"), &second.join("b.pvec.idmap")),
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_two_previous_flags_need_each_other() {
    let dir = scratch("pairing");
    let input = drawing(&dir, None);
    let parent = dir.join("parent.pvec");
    std::fs::write(&parent, b"x").unwrap();
    for extra in [
        ["--previous", s(&parent)],
        ["--previous-id-map", s(&parent)],
    ] {
        let out_dir = dir.join("out");
        let out = model(&input, &out_dir, &extra);
        assert_eq!(code(&out), 2, "{extra:?}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("required arguments were not provided"),
            "{extra:?}: {}",
            stderr(&out)
        );
        assert!(!out_dir.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn identity_on_a_paper_layout_run_writes_an_id_map_beside_every_sheet() {
    let dir = scratch("paper");
    let sample =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vector/sample_AC1018.dwg");
    let out_dir = dir.join("sheets");
    let out = run(&["pvec", "convert", s(&sample), s(&out_dir), "--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let sheets: Vec<String> = names(&out_dir)
        .into_iter()
        .filter(|n| n.ends_with(".pvec"))
        .collect();
    assert!(sheets.len() >= 2, "{sheets:?}");
    for sheet in &sheets {
        let map = std::fs::read(out_dir.join(format!("{sheet}.idmap"))).unwrap();
        let header = identity_of(&out_dir.join(sheet));
        assert_eq!(header.ordinal, 0);
        assert_eq!(header.id_map, sha256(&map));
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_parent_the_core_refuses_exits_1_names_it_and_leaves_nothing() {
    let dir = scratch("refused");
    let input = drawing(&dir, None);
    let plain = dir.join("plain");
    let out = model(&input, &plain, &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let first = dir.join("first");
    let out = model(&input, &first, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let (parent, map) = (plain.join("plan.pvec"), first.join("plan.pvec.idmap"));
    let out_dir = dir.join("out");
    let out = model(
        &input,
        &out_dir,
        &["--previous", s(&parent), "--previous-id-map", s(&map)],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(s(&parent)), "{}", stderr(&out));
    assert_eq!(names(&out_dir), Vec::<String>::new());

    let absent = dir.join("absent.pvec");
    let out = model(
        &input,
        &out_dir,
        &["--previous", s(&absent), "--previous-id-map", s(&map)],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(s(&absent)), "{}", stderr(&out));
    assert_eq!(names(&out_dir), Vec::<String>::new());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_publish_removes_only_what_this_run_renamed() {
    let dir = scratch("publish-failure");
    let input = drawing(&dir, None);
    let out_dir = dir.join("out");
    let report = out_dir.join("plan.pvec.report.json");
    std::fs::create_dir_all(report.join("in-the-way")).unwrap();
    let old_map = out_dir.join("plan.pvec.idmap");
    std::fs::write(&old_map, b"older map").unwrap();

    let out = model(&input, &out_dir, &["--identity"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert_eq!(std::fs::read(&old_map).unwrap(), b"older map");
    assert!(report.join("in-the-way").is_dir());
    assert!(!out_dir.join("plan.pvec").exists());
    assert!(
        !names(&out_dir).iter().any(|n| n.starts_with('.')),
        "{:?}",
        names(&out_dir)
    );
    let _ = std::fs::remove_dir_all(dir);
}
