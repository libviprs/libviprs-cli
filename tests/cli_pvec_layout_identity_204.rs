#![cfg(all(feature = "pvec-convert", feature = "pvec-raster"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use pvec_facade::PvecReader;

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
    let dir =
        std::env::temp_dir().join(format!("viprs-layout-id-204-{}-{tag}", std::process::id()));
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

fn sheets(dir: &Path) -> Vec<String> {
    names(dir)
        .into_iter()
        .filter(|n| n.ends_with(".pvec"))
        .collect()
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

fn convert(out_dir: &Path, extra: &[&str]) -> Output {
    let input =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vector/sample_AC1018.dwg");
    let mut args = vec!["pvec", "convert", s(&input), s(out_dir)];
    args.extend_from_slice(extra);
    Command::new(env!("CARGO_BIN_EXE_viprs"))
        .args(&args)
        .output()
        .expect("viprs must spawn")
}

#[test]
fn two_revisions_keep_each_sheets_lineage_and_parent_digest_separately() {
    let dir = scratch("revisions");
    let (r0, r1) = (dir.join("r0"), dir.join("r1"));
    let out = convert(&r0, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let out = convert(&r1, &["--previous", s(&r0), "--previous-id-map", s(&r0)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let first = sheets(&r0);
    assert!(first.len() >= 2, "{first:?}");
    assert_eq!(sheets(&r1), first);
    let mut lineages = Vec::new();
    for sheet in &first {
        let (old, new) = (identity_of(&r0.join(sheet)), identity_of(&r1.join(sheet)));
        assert_eq!(old.ordinal, 0, "{sheet}");
        assert_eq!(new.ordinal, 1, "{sheet}");
        assert_eq!(new.lineage, old.lineage, "{sheet}");
        assert_eq!(new.parent, artifact_digest(&r0.join(sheet)), "{sheet}");
        assert!(std::fs::metadata(r1.join(format!("{sheet}.idmap"))).is_ok());
        lineages.push(old.lineage);

        let paths = [
            r0.join(sheet),
            r0.join(format!("{sheet}.idmap")),
            r1.join(sheet),
            r1.join(format!("{sheet}.idmap")),
        ];
        let files = [s(&paths[0]), s(&paths[1]), s(&paths[2]), s(&paths[3])];
        let (outcome, _) = pvec_conformance::identity_check::dispatch(&files, false, false);
        assert_eq!(
            outcome.exit,
            pvec_conformance::exit::CONFORMS,
            "{sheet}: {}",
            outcome.human
        );
    }
    lineages.sort();
    lineages.dedup();
    assert_eq!(
        lineages.len(),
        first.len(),
        "each sheet has a lineage of its own"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_sheet_missing_from_the_parent_directory_starts_a_new_lineage() {
    let dir = scratch("new-sheet");
    let (r0, r1) = (dir.join("r0"), dir.join("r1"));
    let out = convert(&r0, &["--identity", "--layout", "Layout1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let parent = sheets(&r0);
    assert_eq!(parent.len(), 1, "{parent:?}");
    let out = convert(&r1, &["--previous", s(&r0), "--previous-id-map", s(&r0)]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let all = sheets(&r1);
    assert!(all.len() >= 2, "{all:?}");
    for sheet in &all {
        let header = identity_of(&r1.join(sheet));
        if *sheet == parent[0] {
            assert_eq!(header.ordinal, 1, "{sheet}");
            assert_eq!(header.parent, artifact_digest(&r0.join(sheet)));
        } else {
            assert_eq!(header.ordinal, 0, "{sheet}");
            assert_eq!(header.parent, [0u8; 32], "{sheet}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_previous_flags_still_need_each_other_for_sheets() {
    let dir = scratch("pairing");
    let out_dir = dir.join("out");
    for extra in [["--previous", s(&dir)], ["--previous-id-map", s(&dir)]] {
        let out = convert(&out_dir, &extra);
        assert_eq!(code(&out), 2, "{extra:?}: {}", stderr(&out));
        assert!(!out_dir.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_missing_parent_directory_exits_1_naming_it_and_writes_nothing() {
    let dir = scratch("missing-parent");
    let (out_dir, absent) = (dir.join("out"), dir.join("absent"));
    let out = convert(
        &out_dir,
        &["--previous", s(&absent), "--previous-id-map", s(&absent)],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains(s(&absent)), "{}", stderr(&out));
    assert!(!out_dir.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_run_leaves_no_sheet_report_or_id_map_it_did_not_have() {
    let dir = scratch("failed");
    let (r0, r1) = (dir.join("r0"), dir.join("r1"));
    let out = convert(&r0, &["--identity", "--layout", "Layout1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let parent = sheets(&r0);
    std::fs::write(r0.join(format!("{}.idmap", parent[0])), b"junk").unwrap();

    std::fs::create_dir_all(&r1).unwrap();
    std::fs::write(r1.join("keep.txt"), b"mine").unwrap();
    let out = convert(&r1, &["--previous", s(&r0), "--previous-id-map", s(&r0)]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains(s(&r0.join(&parent[0]))),
        "{}",
        stderr(&out)
    );
    assert_eq!(names(&r1), ["keep.txt"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_run_removes_the_directory_it_made() {
    let dir = scratch("failed-dir");
    let (r0, r1) = (dir.join("r0"), dir.join("r1"));
    let out = convert(&r0, &["--identity", "--layout", "Layout1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let parent = sheets(&r0);
    std::fs::write(r0.join(format!("{}.idmap", parent[0])), b"junk").unwrap();
    let out = convert(&r1, &["--previous", s(&r0), "--previous-id-map", s(&r0)]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!r1.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_parent_sheet_without_its_id_map_fails_instead_of_starting_a_lineage() {
    let dir = scratch("no-map");
    let (r0, r1, elsewhere) = (dir.join("r0"), dir.join("r1"), dir.join("elsewhere"));
    let out = convert(&r0, &["--identity"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let parents = sheets(&r0);
    std::fs::create_dir_all(&elsewhere).unwrap();

    let out = convert(
        &r1,
        &["--previous", s(&r0), "--previous-id-map", s(&elsewhere)],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(!r1.exists());

    std::fs::remove_file(r0.join(format!("{}.idmap", parents[0]))).unwrap();
    std::fs::create_dir_all(&r1).unwrap();
    std::fs::write(r1.join("keep.txt"), b"mine").unwrap();
    let out = convert(&r1, &["--previous", s(&r0), "--previous-id-map", s(&r0)]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert_eq!(names(&r1), ["keep.txt"]);
    let _ = std::fs::remove_dir_all(dir);
}
