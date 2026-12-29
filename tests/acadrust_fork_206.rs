const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
const VERSION: &str = "0.7.0";

fn packages<'a>(lock: &'a str, name: &str) -> Vec<&'a str> {
    let wanted = format!("name = \"{name}\"");
    lock.split("[[package]]")
        .filter(|block| block.lines().any(|l| l.trim() == wanted))
        .collect()
}

fn field<'a>(block: &'a str, key: &str) -> &'a str {
    block
        .lines()
        .find_map(|l| l.trim().strip_prefix(&format!("{key} = \"")))
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or("")
}

fn problems(lock: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in packages(lock, "libviprs-acadrust") {
        out.push(format!(
            "the registry crate libviprs-acadrust is in the lockfile: {block}"
        ));
    }
    let found = packages(lock, "acadrust");
    if found.len() != 1 {
        out.push(format!(
            "expected one acadrust package, found {}",
            found.len()
        ));
    }
    for block in found {
        if field(block, "source") != REGISTRY || field(block, "version") != VERSION {
            out.push(format!("acadrust is not the registry {VERSION}: {block}"));
        }
    }
    out
}

#[test]
fn the_committed_lockfile_has_one_acadrust_from_the_registry_the_core_uses() {
    assert_eq!(
        problems(include_str!("../Cargo.lock")),
        Vec::<String>::new()
    );
}

#[test]
fn the_manifest_names_the_registry_acadrust_and_not_the_fork() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains(&format!("acadrust = \"={VERSION}\"")),
        "Cargo.toml does not name the registry acadrust ={VERSION}"
    );
    assert!(
        !manifest.contains("libviprs/acadrust"),
        "Cargo.toml still names the acadrust fork"
    );
    assert!(
        !manifest.contains("libviprs-acadrust"),
        "Cargo.toml still names libviprs-acadrust"
    );
}

#[test]
fn the_registry_crate_beside_the_one_acadrust_is_caught() {
    let lock = format!(
        "[[package]]\nname = \"acadrust\"\nversion = \"{VERSION}\"\nsource = \"{REGISTRY}\"\n\n\
[[package]]\nname = \"libviprs-acadrust\"\nversion = \"0.1.0\"\nsource = \"{REGISTRY}\"\n"
    );
    assert_eq!(problems(&lock).len(), 1);
}

#[test]
fn a_missing_forked_or_other_version_acadrust_is_caught() {
    let none = "[[package]]\nname = \"serde\"\n".to_owned();
    let fork = "[[package]]\nname = \"acadrust\"\nversion = \"0.7.0\"\n\
source = \"git+https://github.com/libviprs/acadrust?rev=abc#abc\"\n"
        .to_owned();
    let other =
        format!("[[package]]\nname = \"acadrust\"\nversion = \"0.6.0\"\nsource = \"{REGISTRY}\"\n");
    for lock in [&none, &fork, &other] {
        assert_eq!(problems(lock).len(), 1, "{lock}");
    }
}
