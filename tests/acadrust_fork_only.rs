//! libviprs-cli#192: acadrust comes from the registry as `libviprs-acadrust` at the version the core takes.
//!
//! The core commits no `Cargo.lock`, so only this crate can hold the real resolution: the committed
//! lockfile has `libviprs-acadrust` from the registry at 0.1.0, and no package named `acadrust` at all,
//! neither the old git fork nor the upstream registry crate.

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const VERSION: &str = "0.1.0";

fn packages<'a>(lock: &'a str, name: &str) -> Vec<&'a str> {
    let wanted = format!("name = \"{name}\"");
    lock.split("[[package]]")
        .filter(|block| block.lines().any(|l| l.trim() == wanted))
        .collect()
}

fn problems(lock: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in packages(lock, "acadrust") {
        out.push(format!(
            "a package named acadrust is in the lockfile: {block}"
        ));
    }
    let ours = packages(lock, "libviprs-acadrust");
    if ours.is_empty() {
        out.push("the lockfile has no libviprs-acadrust; the default reader is gone".to_owned());
    }
    for block in ours {
        let line = |key: &str| {
            block
                .lines()
                .find_map(|l| l.trim().strip_prefix(key))
                .and_then(|s| s.strip_suffix('"'))
                .map(str::to_owned)
        };
        if line("source = \"").as_deref() != Some(CRATES_IO) {
            out.push(format!("libviprs-acadrust is not from crates.io: {block}"));
        }
        if line("version = \"").as_deref() != Some(VERSION) {
            out.push(format!("libviprs-acadrust is not {VERSION}: {block}"));
        }
    }
    out
}

#[test]
fn the_committed_lockfile_has_libviprs_acadrust_from_the_registry_and_no_other_acadrust() {
    assert_eq!(
        problems(include_str!("../Cargo.lock")),
        Vec::<String>::new()
    );
}

#[test]
fn the_old_git_fork_is_caught() {
    let lock = "[[package]]\nname = \"acadrust\"\nversion = \"0.6.8\"\n\
source = \"git+https://github.com/libviprs/acadrust?rev=61bfc1c6ed6b9284f64df1b682ac29dab4082c80#61bfc1c6\"\n\n\
[[package]]\nname = \"libviprs-acadrust\"\nversion = \"0.1.0\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    assert_eq!(problems(lock).len(), 1);
}

#[test]
fn a_missing_wrong_version_or_git_libviprs_acadrust_is_caught() {
    let none = "[[package]]\nname = \"serde\"\n";
    let old = "[[package]]\nname = \"libviprs-acadrust\"\nversion = \"0.0.9\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    let git = "[[package]]\nname = \"libviprs-acadrust\"\nversion = \"0.1.0\"\n\
source = \"git+https://github.com/libviprs/acadrust?rev=abc#abc\"\n";
    for lock in [none, old, git] {
        assert_eq!(problems(lock).len(), 1, "{lock}");
    }
}
