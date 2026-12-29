use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

struct Sandbox {
    dir: PathBuf,
    bin: PathBuf,
    depot_log: PathBuf,
    other_log: PathBuf,
    sha: String,
}

struct DepotCall {
    args: Vec<String>,
    cwd: PathBuf,
}

impl DepotCall {
    fn has_pair(&self, key: &str, value: &str) -> bool {
        self.args.windows(2).any(|w| w[0] == key && w[1] == value)
    }

    fn script(&self) -> String {
        let after = self
            .args
            .iter()
            .position(|a| a == "--")
            .expect("a -- before the command");
        assert_eq!(self.args[after + 1], "bash", "{:?}", self.args);
        assert_eq!(self.args[after + 2], "-ec", "{:?}", self.args);
        self.args[after + 3].clone()
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn sandbox(tag: &str, subject: &str, depot_exit: i32) -> Sandbox {
    let dir = std::env::temp_dir().join(format!("viprs-hooks-135-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let repo = dir.join("repo");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    fs::write(repo.join("Cargo.toml"), "[package]\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", subject]);
    let sha = git(&repo, &["rev-parse", "HEAD"]);

    let depot_log = dir.join("depot.log");
    let other_log = dir.join("other.log");
    let script = |name: &str, body: String| {
        let p = bin.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        Command::new("chmod").arg("+x").arg(&p).status().unwrap();
    };
    script(
        "busfactory",
        format!(
            "printf '%s\\0' \"$PWD\" \"$@\" '@@END@@' >> '{}'\nexit {depot_exit}",
            depot_log.display()
        ),
    );
    for tool in [
        "ssh",
        "scp",
        "rsync",
        "docker",
        "nas.sh",
        "dh.sh",
        "cargo",
        "cargo-clippy",
        "rustup",
        "rustc",
    ] {
        script(tool, format!("echo {tool} >> '{}'", other_log.display()));
    }
    Sandbox {
        dir: repo,
        bin,
        depot_log,
        other_log,
        sha,
    }
}

impl Sandbox {
    fn run(&self, script: &str, args: &[&str], stdin: &str, env: &[(&str, &str)]) -> Output {
        let path = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap());
        let mut cmd = Command::new("bash");
        cmd.current_dir(&self.dir)
            .arg(repo_root().join(script))
            .args(args)
            .env("PATH", path)
            .env_remove("LIBVIPRS_HOOKS_SKIP_MARS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("bash runs");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(stdin.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn depot_calls(&self) -> Vec<DepotCall> {
        let log = fs::read_to_string(&self.depot_log).unwrap_or_default();
        let mut items = log.split('\0').collect::<Vec<_>>();
        items.pop();
        items
            .split(|i| *i == "@@END@@")
            .filter(|call| !call.is_empty())
            .map(|call| DepotCall {
                cwd: PathBuf::from(call[0]),
                args: call[1..].iter().map(|a| a.to_string()).collect(),
            })
            .collect()
    }

    fn other_tool_calls(&self) -> String {
        fs::read_to_string(&self.other_log).unwrap_or_default()
    }

    fn only_depot_run(&self) -> DepotCall {
        let mut calls = self.depot_calls();
        assert_eq!(
            calls.len(),
            1,
            "exactly one busfactory call, got {}",
            calls.len()
        );
        let call = calls.remove(0);
        assert_eq!(&call.args[..2], ["depot", "run"], "{:?}", call.args);
        call
    }

    fn assert_depot_only(&self, call: &DepotCall, key: &str) {
        assert!(call.has_pair("--image", "rust"), "{:?}", call.args);
        assert!(call.has_pair("--platform", "amd64"), "{:?}", call.args);
        assert!(
            call.has_pair("--project", "libviprs-cli"),
            "{:?}",
            call.args
        );
        assert!(call.has_pair("--cache-key", key), "{:?}", call.args);
        assert_eq!(
            call.cwd.canonicalize().unwrap(),
            self.dir.canonicalize().unwrap(),
            "the depot must start in the worktree"
        );
        assert_eq!(
            self.other_tool_calls(),
            "",
            "no ssh, scp, rsync, docker, nas.sh, dh.sh, cargo, rustup or rustc on the machine that commits"
        );
        let script = call.script();
        assert!(script.contains("toolchain install"), "{script}");
        assert!(script.contains("RUSTUP_TOOLCHAIN"), "{script}");
        let gate = call.args.iter().position(|a| a == "gate").unwrap();
        assert_eq!(
            call.args[gate + 1],
            "1.99.1",
            "the script reads the toolchain as its first argument: {:?}",
            call.args
        );
        assert!(
            script.contains("toolchain=$1"),
            "the script reads the toolchain from the first argument: {script}"
        );
    }

    fn push_line(&self) -> String {
        format!(
            "refs/heads/x {} refs/heads/x {}\n",
            self.sha,
            "0".repeat(40)
        )
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn in_order(script: &str, needles: &[&str]) {
    let mut from = 0;
    for needle in needles {
        let at = script[from..]
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} missing or out of order in:\n{script}"));
        from += at + needle.len();
    }
}

#[test]
fn the_hooks_are_tracked_and_executable() {
    use std::os::unix::fs::PermissionsExt;
    for f in [
        "tools/gate.sh",
        "tools/hooks/pre-commit",
        "tools/hooks/pre-push",
        "tools/install-hooks.sh",
    ] {
        let meta = fs::metadata(repo_root().join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        assert!(
            meta.permissions().mode() & 0o111 != 0,
            "{f} must be executable"
        );
    }
}

#[test]
fn pre_commit_is_one_depot_run_of_the_lint_lane() {
    let sb = sandbox("lint", "a change", 0);
    let out = sb.run("tools/hooks/pre-commit", &[], "", &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let call = sb.only_depot_run();
    sb.assert_depot_only(&call, "libviprs-cli-lint");
    assert!(call.has_pair("--profile", "lint"), "{:?}", call.args);
    let script = call.script();
    in_order(
        &script,
        &[
            "cargo fmt -- --check",
            "cargo clippy --all-targets -- -D warnings",
            "cargo clippy --all-targets --features tracing",
            "cargo clippy --all-targets --features packfile",
            "cargo clippy --all-targets --features s3",
            "cargo clippy --all-targets --features avif",
            "cargo clippy --all-targets --features svg",
            "cargo clippy --all-targets --features jxl",
            "cargo clippy --all-targets --features jp2k",
            "cargo clippy --all-targets --features jbig2",
            "cargo clippy --all-targets --features object-store-sink",
            "RUSTFLAGS= cargo clippy --all-targets --features pdfium-static",
            "cargo clippy --all-targets --features full",
            "cargo clippy --all-targets --no-default-features",
        ],
    );
    assert!(
        !script.contains("cargo test"),
        "tests belong to pre-push: {script}"
    );
    assert!(
        !script.contains("libviprs/libviprs.git"),
        "no sibling core is cloned, the tests read the pinned one from cargo metadata: {script}"
    );
}

#[test]
fn pre_push_is_one_depot_run_of_the_test_lane() {
    let sb = sandbox("test", "a change", 0);
    let out = sb.run(
        "tools/hooks/pre-push",
        &["origin", "url"],
        &sb.push_line(),
        &[],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let call = sb.only_depot_run();
    sb.assert_depot_only(&call, "libviprs-cli-test");
    assert!(call.has_pair("--profile", "unit-test"), "{:?}", call.args);
    let script = call.script();
    in_order(
        &script,
        &[
            "declared (Cargo.toml)",
            "cargo check --all-targets",
            "cargo test\n",
            "cargo test --no-default-features",
            "cargo test --features full",
            "cargo test --features jbig2 --test cli_pvec_pdf_151",
        ],
    );
    assert!(!script.contains("acadsharp"), "{script}");
    assert!(!script.contains("cargo clippy"), "{script}");
}

#[test]
fn the_depot_exit_code_is_the_hook_exit_code() {
    for code in [1, 3, 124] {
        let sb = sandbox(&format!("exit{code}"), "a change", code);
        let out = sb.run("tools/hooks/pre-commit", &[], "", &[]);
        assert_eq!(out.status.code(), Some(code), "{}", text(&out.stderr));
        let out = sb.run(
            "tools/hooks/pre-push",
            &["origin", "url"],
            &sb.push_line(),
            &[],
        );
        assert_eq!(out.status.code(), Some(code), "{}", text(&out.stderr));
    }
}

#[test]
fn a_missing_busfactory_fails_clearly_and_builds_nothing_locally() {
    let sb = sandbox("nodepot", "a change", 0);
    fs::remove_file(sb.bin.join("busfactory")).unwrap();
    let path = format!("{}:/usr/bin:/bin", sb.bin.display());
    let out = sb.run("tools/hooks/pre-commit", &[], "", &[("PATH", &path)]);
    assert!(
        !out.status.success(),
        "a gate that cannot run must not pass"
    );
    let err = text(&out.stderr);
    assert!(err.contains("busfactory"), "{err}");
    assert!(err.contains("depot"), "{err}");
    assert_eq!(
        sb.other_tool_calls(),
        "",
        "no fallback to the local machine"
    );
    assert!(sb.depot_calls().is_empty());
}

#[test]
fn the_old_host_and_container_knobs_are_gone() {
    let sb = sandbox("knobs", "a change", 0);
    let out = sb.run(
        "tools/hooks/pre-commit",
        &[],
        "",
        &[
            ("VIPRS_GATE_HOST", "ci@other.example"),
            ("VIPRS_GATE_IMAGE", "rust:1.0"),
        ],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let call = sb.only_depot_run();
    let all = call.args.join(" ");
    assert!(!all.contains("other.example"), "{all}");
    assert!(!all.contains("rust:1.0"), "{all}");
}

#[test]
fn a_red_tests_trailer_on_the_tip_compiles_and_lints_instead_of_running_tests() {
    let sb = sandbox("red", "Red tests: viprs does a thing\n\nRed-tests: 135", 0);
    let out = sb.run(
        "tools/hooks/pre-push",
        &["origin", "url"],
        &sb.push_line(),
        &[],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(
        text(&out.stderr).contains("Red-tests"),
        "{}",
        text(&out.stderr)
    );
    let call = sb.only_depot_run();
    sb.assert_depot_only(&call, "libviprs-cli-compile");
    let script = call.script();
    in_order(
        &script,
        &[
            "cargo fmt -- --check",
            "cargo clippy --all-targets --features full",
            "cargo test --no-run",
        ],
    );
    assert!(
        !script.contains("cargo test --features full"),
        "but not run: {script}"
    );
}

#[test]
fn a_subject_alone_is_not_a_red_marker() {
    let sb = sandbox("subject", "Red tests: but no trailer", 0);
    let out = sb.run(
        "tools/hooks/pre-push",
        &["origin", "url"],
        &sb.push_line(),
        &[],
    );
    assert!(out.status.success(), "{}", text(&out.stderr));
    let call = sb.only_depot_run();
    assert!(
        call.has_pair("--cache-key", "libviprs-cli-test"),
        "{:?}",
        call.args
    );
    assert!(call.script().contains("cargo test --features full"));
}

#[test]
fn the_documented_skip_skips_loudly_and_runs_nothing() {
    let sb = sandbox("skip", "a change", 1);
    for (script, args, stdin) in [
        ("tools/hooks/pre-commit", vec![], String::new()),
        (
            "tools/hooks/pre-push",
            vec!["origin", "url"],
            sb.push_line(),
        ),
    ] {
        let out = sb.run(script, &args, &stdin, &[("LIBVIPRS_HOOKS_SKIP_MARS", "1")]);
        assert!(out.status.success(), "{script}: {}", text(&out.stderr));
        assert!(
            text(&out.stderr).contains("SKIPPED"),
            "{script}: {}",
            text(&out.stderr)
        );
    }
    assert!(sb.depot_calls().is_empty());
    assert_eq!(sb.other_tool_calls(), "");
}

#[test]
fn deleting_a_branch_runs_nothing() {
    let sb = sandbox("del", "a change", 0);
    let line = format!("(delete) {} refs/heads/x {}\n", "0".repeat(40), sb.sha);
    let out = sb.run("tools/hooks/pre-push", &["origin", "url"], &line, &[]);
    assert!(out.status.success());
    assert!(sb.depot_calls().is_empty());
}

#[test]
fn clean_drops_the_cache_of_each_lane_and_nothing_else() {
    let sb = sandbox("clean", "a change", 0);
    let out = sb.run("tools/gate.sh", &["clean"], "", &[]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let calls = sb.depot_calls();
    let keys: Vec<&str> = calls
        .iter()
        .map(|c| {
            assert_eq!(&c.args[..3], ["depot", "cache", "drop"], "{:?}", c.args);
            c.args[3].as_str()
        })
        .collect();
    assert_eq!(
        keys,
        [
            "libviprs-cli-lint",
            "libviprs-cli-test",
            "libviprs-cli-compile"
        ]
    );
    assert_eq!(sb.other_tool_calls(), "");
}

#[test]
fn an_unknown_lane_prints_the_usage_and_exits_2() {
    let sb = sandbox("usage", "a change", 0);
    let out = sb.run("tools/gate.sh", &["nope"], "", &[]);
    assert_eq!(out.status.code(), Some(2));
    let err = text(&out.stderr);
    for lane in ["lint", "test", "compile", "clean"] {
        assert!(err.contains(lane), "{err}");
    }
    assert!(sb.depot_calls().is_empty());
}

#[test]
fn nothing_in_the_gate_or_the_hooks_names_ssh_docker_or_the_old_helpers() {
    for f in [
        "tools/gate.sh",
        "tools/hooks/pre-commit",
        "tools/hooks/pre-push",
    ] {
        let src = read(f);
        for word in [
            "ssh", "docker", "nas.sh", "dh.sh", "scp", "rsync", "192.168.",
        ] {
            assert!(!src.contains(word), "{f} mentions {word}");
        }
    }
}

fn cargo_cells(src: &str, ci: bool) -> std::collections::BTreeSet<String> {
    src.lines()
        .map(str::trim)
        .filter_map(|l| {
            let l = if ci {
                l.strip_prefix("- run: ")?
            } else {
                l.strip_prefix("RUSTFLAGS= ").unwrap_or(l)
            };
            l.starts_with("cargo ").then(|| l.to_string())
        })
        .collect()
}

#[test]
fn the_gate_runs_every_cargo_cell_ci_runs() {
    let ci = cargo_cells(&read(".github/workflows/ci.yml"), true);
    let gate = cargo_cells(&read("tools/gate.sh"), false);
    assert!(!ci.is_empty());
    let missing: Vec<_> = ci.difference(&gate).collect();
    let extra: Vec<_> = gate.difference(&ci).collect();
    assert!(
        missing.is_empty(),
        "CI runs these and the gate does not: {missing:#?}"
    );
    assert_eq!(
        extra,
        ["cargo test --no-run"],
        "the gate runs cells CI does not"
    );
}

#[test]
fn the_readme_documents_the_hooks() {
    let readme = read("README.md");
    for needle in [
        "tools/install-hooks.sh",
        "busfactory depot",
        "LIBVIPRS_HOOKS_SKIP_MARS",
        "Red-tests:",
    ] {
        assert!(readme.contains(needle), "README must mention `{needle}`");
    }
    for gone in [
        "VIPRS_GATE_HOST",
        "VIPRS_GATE_IMAGE",
        "VIPRS_GATE_CPUS",
        "VIPRS_GATE_MEMORY",
    ] {
        assert!(!readme.contains(gone), "README still documents {gone}");
    }
}
