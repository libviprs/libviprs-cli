use std::path::{Path, PathBuf};

const PVEC_REPO: &str = "https://github.com/libviprs/pvec";

fn pvec_pins(manifest: &str) -> Vec<(String, String)> {
    manifest
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let name = l.split('=').next()?.trim().to_owned();
            if !name.starts_with("pvec-") {
                return None;
            }
            if l.contains(&format!("git = \"{PVEC_REPO}\"")) {
                let rev = l.split("rev = \"").nth(1)?.split('"').next()?;
                return Some((name, format!("git:{rev}")));
            }
            let version = l.split("version = \"").nth(1)?.split('"').next()?;
            Some((name, version.to_owned()))
        })
        .collect()
}

fn core_rev(manifest: &str) -> String {
    let line = manifest
        .lines()
        .find(|l| l.starts_with("libviprs = {"))
        .expect("Cargo.toml has a libviprs dependency");
    line.split("rev = \"")
        .nth(1)
        .and_then(|r| r.split('"').next())
        .expect("the libviprs dependency is pinned by rev")
        .to_owned()
}

fn pinned_core_manifest(rev: &str) -> PathBuf {
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cargo")))
        .expect("CARGO_HOME or HOME is set");
    let checkouts = home.join("git/checkouts");
    for repo in std::fs::read_dir(&checkouts)
        .unwrap_or_else(|e| panic!("{} must be readable: {e}", checkouts.display()))
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("libviprs-"))
    {
        for short in std::fs::read_dir(repo.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = short.file_name().to_string_lossy().into_owned();
            let manifest = short.path().join("Cargo.toml");
            let is_core = std::fs::read_to_string(&manifest)
                .is_ok_and(|t| t.contains("name = \"libviprs\"\n"));
            if name.len() >= 7 && rev.starts_with(&name) && is_core {
                return manifest;
            }
        }
    }
    panic!(
        "no cargo checkout of libviprs {rev} under {}",
        checkouts.display()
    );
}

#[test]
fn every_pvec_pin_here_is_the_one_the_pinned_core_names() {
    let mine = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("Cargo.toml is readable");
    let rev = core_rev(&mine);
    let core_path = pinned_core_manifest(&rev);
    let core = std::fs::read_to_string(&core_path).expect("the pinned core's manifest is readable");
    let theirs = pvec_pins(&core);
    let registry: Vec<&(String, String)> =
        theirs.iter().filter(|(_, p)| p.starts_with('=')).collect();
    assert!(
        !registry.is_empty(),
        "the core at {rev} names no registry PVec crate"
    );

    let mine = pvec_pins(&mine);
    assert!(!mine.is_empty(), "this crate names no PVec dependency");
    let git_revs: Vec<&str> = theirs
        .iter()
        .filter_map(|(_, p)| p.strip_prefix("git:"))
        .collect();
    for (name, have) in &mine {
        match theirs.iter().find(|(n, _)| n == name) {
            Some((_, want)) => assert_eq!(
                have,
                want,
                "{name} is {have} here, and the core at {rev} ({}) has {want}",
                core_path.display()
            ),
            None => {
                let rev_here = have.strip_prefix("git:").unwrap_or_else(|| {
                    panic!("{name} is the registry {have} here and the core does not name it")
                });
                assert!(
                    git_revs.contains(&rev_here),
                    "{name} is at git {rev_here}, which is not a revision the core names: {git_revs:?}"
                );
            }
        }
    }
}

#[test]
fn the_reader_finds_registry_and_git_pins_and_ignores_the_rest() {
    let text = "\
pvec-geometry = { version = \"=0.2.0\" }
# pvec-old = { version = \"=0.1.0\" }
acadrust = { package = \"libviprs-acadrust\", version = \"=0.1.0\" }
pvec-interchange = { git = \"https://github.com/libviprs/pvec\", rev = \"abc123\" }
pvec-facade = { package = \"pvec-facade\", version = \"=0.2.0\", features = [\"x\"] }
";
    assert_eq!(
        pvec_pins(text),
        [
            ("pvec-geometry".to_owned(), "=0.2.0".to_owned()),
            ("pvec-interchange".to_owned(), "git:abc123".to_owned()),
            ("pvec-facade".to_owned(), "=0.2.0".to_owned()),
        ]
    );
    assert_eq!(
        core_rev(
            "libviprs = { git = \"https://github.com/libviprs/libviprs\", rev = \"4b44\", default-features = false }"
        ),
        "4b44"
    );
}
