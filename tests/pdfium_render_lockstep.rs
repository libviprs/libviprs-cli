use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Debug)]
struct LockedPackage {
    version: String,
    source: Option<String>,
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{} must be readable: {e}", path.display()))
}

fn lock_text() -> String {
    read(&manifest_dir().join("Cargo.lock"))
}

fn string_value(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?.trim_start();
    let rest = rest.strip_prefix('=')?.trim();
    let inner = rest.strip_prefix('"')?;
    let end = inner.find('"')?;
    Some(inner[..end].to_string())
}

fn metadata() -> &'static serde_json::Value {
    static METADATA: OnceLock<serde_json::Value> = OnceLock::new();
    METADATA.get_or_init(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let version = Command::new(&cargo)
            .arg("-vV")
            .output()
            .expect("cargo -vV runs");
        let host = String::from_utf8_lossy(&version.stdout)
            .lines()
            .find_map(|line| line.strip_prefix("host: ").map(str::to_string))
            .expect("cargo -vV names its host");
        let out = Command::new(&cargo)
            .current_dir(manifest_dir())
            .args(["metadata", "--format-version", "1", "--locked"])
            .args(["--filter-platform", &host])
            .output()
            .expect("cargo metadata runs");
        assert!(
            out.status.success(),
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).expect("cargo metadata prints JSON")
    })
}

fn package(name: &str, from_git: bool) -> &'static serde_json::Value {
    metadata()["packages"]
        .as_array()
        .expect("cargo metadata lists packages")
        .iter()
        .find(|p| {
            p["name"] == name
                && p["source"].as_str().is_some_and(|s| s.starts_with("git+")) == from_git
        })
        .unwrap_or_else(|| panic!("cargo metadata must list {name}"))
}

fn pinned_core() -> &'static serde_json::Value {
    package("libviprs", true)
}

fn stanzas(lock: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();

    for index in lock.match_indices("\n[[").map(|(at, _)| at) {
        let after = &lock[index + 3..];
        let Some(close) = after.find("]]") else {
            continue;
        };
        let header = after[..close].to_string();
        let body = &lock[index + 3 + close + 2..];
        let body = match body.find("\n[") {
            Some(at) => &body[..at],
            None => body,
        };
        out.push((header, body.to_string()));
    }

    out
}

fn locked_packages(lock: &str, wanted: &str) -> Vec<LockedPackage> {
    let mut found = Vec::new();

    for (header, body) in stanzas(lock) {
        if header != "package" {
            continue;
        }

        let mut name = None;
        let mut version = None;
        let mut source = None;
        for line in body.lines().map(str::trim) {
            if let Some(v) = string_value(line, "name") {
                name = Some(v);
            } else if let Some(v) = string_value(line, "version") {
                version = Some(v);
            } else if let Some(v) = string_value(line, "source") {
                source = Some(v);
            }
        }

        if name.as_deref() == Some(wanted) {
            found.push(LockedPackage {
                version: version.unwrap_or_else(|| {
                    panic!("the {wanted} stanza in Cargo.lock must carry a version")
                }),
                source,
            });
        }
    }

    found
}

fn unused_patches(lock: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();

    for (header, body) in stanzas(lock) {
        if header != "patch.unused" {
            continue;
        }

        let mut name = None;
        let mut source = None;
        for line in body.lines().map(str::trim) {
            if let Some(v) = string_value(line, "name") {
                name = Some(v);
            } else if let Some(v) = string_value(line, "source") {
                source = Some(v);
            }
        }

        out.push((
            name.unwrap_or_else(|| "<unnamed>".to_string()),
            source.unwrap_or_else(|| "<no source>".to_string()),
        ));
    }

    out
}

fn core_requirement(dep: &str) -> String {
    let requirements: BTreeSet<String> = pinned_core()["dependencies"]
        .as_array()
        .expect("the core lists its dependencies")
        .iter()
        .filter(|d| d["name"] == dep)
        .map(|d| {
            d["req"]
                .as_str()
                .expect("a dependency has a requirement")
                .trim_start_matches(['^', '='])
                .to_string()
        })
        .collect();

    assert_eq!(
        requirements.len(),
        1,
        "the pinned core must declare `{dep}` with one version requirement, found {requirements:?}"
    );
    requirements.into_iter().next().unwrap()
}

fn pdfium_render_problems(lock: &str, required: &str) -> Vec<String> {
    let locked = locked_packages(lock, "pdfium-render");
    if locked.len() != 1 {
        return vec![format!(
            "Cargo.lock must record exactly one pdfium-render, found {}: {locked:#?}",
            locked.len()
        )];
    }

    let pkg = &locked[0];
    let mut problems = Vec::new();

    match pkg.source.as_deref() {
        Some(source) if source.starts_with("registry+") => {}
        other => problems.push(format!(
            "pdfium-render must resolve from the registry, not a fork; got {other:?}. \
             The core crate retired the libviprs/pdfium-render fork when upstream \
             released 0.9.4 with the thread-safe bindings reinstated."
        )),
    }

    if pkg.version != required {
        problems.push(format!(
            "the pinned core declares pdfium-render {required} but this crate's lockfile \
             resolves {}. The fork existed because ThreadSafePdfiumBindings segfaulted under \
             concurrent access to a shared Pdfium, so the two crates linking the same copy \
             is a soundness property.",
            pkg.version
        ));
    }

    problems
}

fn major_minor(version: &str) -> (u64, u64) {
    let mut parts = version.split('.').map(|p| {
        p.parse::<u64>()
            .unwrap_or_else(|_| panic!("{version} must be a Rust version"))
    });
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}

#[test]
fn cargo_recorded_no_ignored_patch() {
    let unused = unused_patches(&lock_text());

    assert!(
        unused.is_empty(),
        "Cargo.lock records {} ignored [patch] entr{}, so the `[patch]` table in \
         Cargo.toml is claiming something that is not happening:\n{}\n\
         This is issue #45's failure mode exactly. Either the patch is obsolete \
         and the table should go, or the patched crate left the graph and the \
         build is linking something nobody chose.",
        unused.len(),
        if unused.len() == 1 { "y" } else { "ies" },
        unused
            .iter()
            .map(|(name, source)| format!("  {name}  <-  {source}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
}

#[test]
fn the_core_read_here_is_the_rev_the_manifest_pins() {
    let manifest = read(&manifest_dir().join("Cargo.toml"));
    let rev = manifest
        .lines()
        .find(|l| l.starts_with("libviprs = {"))
        .and_then(|l| l.split("rev = \"").nth(1))
        .and_then(|r| r.split('"').next())
        .expect("Cargo.toml pins the libviprs dependency by rev");

    let source = pinned_core()["source"]
        .as_str()
        .expect("the core has a source");
    assert!(
        source.ends_with(&format!("#{rev}")),
        "cargo resolves the core to {source}, not to the rev {rev} the manifest pins"
    );
    assert!(
        Path::new(
            pinned_core()["manifest_path"]
                .as_str()
                .expect("the core has a manifest path")
        )
        .is_file(),
        "the checkout of the pinned core must be on disk"
    );
}

#[test]
fn pdfium_render_resolves_from_the_registry_at_the_core_version() {
    let problems = pdfium_render_problems(&lock_text(), &core_requirement("pdfium-render"));

    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_lockfile_with_another_pdfium_render_than_the_core_is_caught() {
    let required = core_requirement("pdfium-render");
    let lock = lock_text();
    let locked = format!("name = \"pdfium-render\"\nversion = \"{required}\"");
    assert!(
        lock.contains(&locked),
        "the lockfile must carry pdfium-render {required} for this check to mean anything"
    );

    let moved = lock.replacen(&locked, "name = \"pdfium-render\"\nversion = \"0.0.1\"", 1);
    let problems = pdfium_render_problems(&moved, &required);

    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("0.0.1"), "{problems:?}");
}

#[test]
fn the_pinned_core_needs_no_newer_rust_than_this_crate_declares() {
    let core = pinned_core()["rust_version"]
        .as_str()
        .expect("the pinned core declares a rust-version");
    let own = package("libviprs-cli", false)["rust_version"]
        .as_str()
        .expect("this crate declares a rust-version");

    assert!(
        major_minor(core) <= major_minor(own),
        "libviprs needs Rust {core}, above the {own} this crate declares"
    );
}
