use std::path::PathBuf;

fn read(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} must be readable: {e}", path.display()))
}

#[test]
fn nothing_assumes_a_checkout_of_the_core_next_to_this_repo() {
    let sibling = ["..", "libviprs"].join("/");
    let offenders: Vec<_> = [
        "README.md",
        "RELEASING.md",
        "tools/gate.sh",
        ".github/workflows/ci.yml",
        "tests/pdfium_render_lockstep.rs",
    ]
    .into_iter()
    .filter(|file| read(file).contains(&sibling))
    .collect();

    assert!(
        offenders.is_empty(),
        "these files still name a sibling checkout of the core, but the manifest pins \
         the core by rev and a fresh checkout of this repo alone has to be enough: {offenders:?}"
    );
}

#[test]
fn the_ci_jobs_clone_nothing_but_this_repo() {
    let ci = read(".github/workflows/ci.yml");
    assert!(
        !ci.contains("git clone"),
        "ci.yml clones a repository; the core comes from the rev in Cargo.toml"
    );
}

#[test]
fn the_gate_clones_nothing_but_the_tree_it_is_given() {
    let gate = read("tools/gate.sh");
    assert!(
        !gate.contains("git clone"),
        "tools/gate.sh clones a repository; the core comes from the rev in Cargo.toml"
    );
}
