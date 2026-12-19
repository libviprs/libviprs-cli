const FORK: &str = "git+https://github.com/libviprs/acadrust";
const REV: &str = "4b2fea6a5819fe18eb6d498e2aa0fa0b7d2d3927";

fn packages<'a>(lock: &'a str, name: &str) -> Vec<&'a str> {
    let wanted = format!("name = \"{name}\"");
    lock.split("[[package]]")
        .filter(|block| block.lines().any(|l| l.trim() == wanted))
        .collect()
}

fn problems(lock: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in packages(lock, "libviprs-acadrust") {
        out.push(format!(
            "the registry crate libviprs-acadrust is in the lockfile: {block}"
        ));
    }
    let forks = packages(lock, "acadrust");
    if forks.len() != 1 {
        out.push(format!(
            "expected one acadrust package, found {}",
            forks.len()
        ));
    }
    for block in forks {
        let source = block
            .lines()
            .find_map(|l| l.trim().strip_prefix("source = \""))
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or("");
        let want = format!("{FORK}?rev={REV}#{REV}");
        if source != want {
            out.push(format!("acadrust is not the fork at {REV}: {block}"));
        }
    }
    out
}

#[test]
fn the_committed_lockfile_has_one_acadrust_from_the_fork_rev_the_core_uses() {
    assert_eq!(
        problems(include_str!("../Cargo.lock")),
        Vec::<String>::new()
    );
}

#[test]
fn the_manifest_names_the_fork_and_not_the_registry_crate() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains(&format!(
            "acadrust = {{ git = \"https://github.com/libviprs/acadrust\", rev = \"{REV}\" }}"
        )),
        "Cargo.toml does not name the acadrust fork at {REV}"
    );
    assert!(
        !manifest.contains("libviprs-acadrust"),
        "Cargo.toml still names libviprs-acadrust"
    );
}

#[test]
fn the_registry_crate_beside_the_fork_is_caught() {
    let lock = format!(
        "[[package]]\nname = \"acadrust\"\nsource = \"{FORK}?rev={REV}#{REV}\"\n\n\
[[package]]\nname = \"libviprs-acadrust\"\nversion = \"0.1.0\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
    );
    assert_eq!(problems(&lock).len(), 1);
}

#[test]
fn a_missing_or_other_rev_acadrust_is_caught() {
    let none = "[[package]]\nname = \"serde\"\n";
    let other = format!("[[package]]\nname = \"acadrust\"\nsource = \"{FORK}?rev=abc#abc\"\n");
    for lock in [none, other.as_str()] {
        assert_eq!(problems(lock).len(), 1, "{lock}");
    }
}
