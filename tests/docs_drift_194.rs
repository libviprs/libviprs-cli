use std::fs;

fn read(name: &str) -> String {
    fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn unreleased(changelog: &str) -> &str {
    let start = changelog.find("## [Unreleased]").unwrap();
    let end = changelog.find("## [0.7.0]").unwrap();
    &changelog[start..end]
}

#[test]
fn the_readme_points_at_the_pdfium_build_the_core_uses() {
    let readme = read("README.md");
    assert!(
        !readme.contains("pdfium-8085"),
        "README.md still names pdfium-8085"
    );
    assert!(
        readme.contains("pdfium-8212"),
        "README.md does not name pdfium-8212"
    );
}

#[test]
fn the_coverage_pins_table_names_the_current_pins() {
    let coverage = read("COVERAGE.md");
    let row = |name: &str| {
        coverage
            .lines()
            .find(|l| l.starts_with(name))
            .unwrap_or_else(|| panic!("COVERAGE.md has no pins row starting {name}"))
            .to_string()
    };
    let core = row("| libviprs |");
    assert!(core.contains("| `1771d642`"), "libviprs row: {core}");
    let pvec = row("| pvec (");
    assert!(pvec.contains("=0.2.0"), "pvec row: {pvec}");
    assert!(pvec.contains("6a292ee1"), "pvec row: {pvec}");
}

#[test]
fn the_release_notes_and_workflow_name_the_real_default_set() {
    let releasing = read("RELEASING.md");
    let workflow = read(".github/workflows/release.yml");
    for (name, text) in [("RELEASING.md", &releasing), ("release.yml", &workflow)] {
        for feature in ["dwg-acadrust", "pvec-convert"] {
            assert!(text.contains(feature), "{name} does not name {feature}");
        }
        assert!(
            !text.contains("public git dependencies") && !text.contains("its git dependencies"),
            "{name} still calls the PVec dependencies git dependencies"
        );
    }
    assert!(!workflow.contains("default = [\"pdfium\", \"pvec-raster\"]"));
}

#[test]
fn the_changelog_and_readme_say_what_pvec_info_prints_for_the_source_revision() {
    let changelog = read("CHANGELOG.md");
    let section = unreleased(&changelog);
    for needle in [
        "libviprs-cli#193",
        "Source revision",
        "source_revision",
        "descriptor",
    ] {
        assert!(
            section.contains(needle),
            "[Unreleased] does not mention {needle}"
        );
    }
    let readme = read("README.md");
    for needle in ["Source revision:", "source_revision"] {
        assert!(
            readme.contains(needle),
            "README.md does not mention {needle}"
        );
    }
}

#[test]
fn the_readme_resume_paragraph_names_the_refs_file() {
    let readme = read("README.md");
    assert!(readme.contains(".libviprs-job.refs"));
    assert!(readme.contains("libviprs#1892"));
}

#[test]
fn coverage_records_the_decisions_not_to_expose() {
    let coverage = read("COVERAGE.md");
    for needle in [
        "libviprs::wire",
        "pvec identity check",
        "pvec identity rebuild",
        "pvec migrate",
        "HostBudget",
    ] {
        assert!(
            coverage.contains(needle),
            "COVERAGE.md has no row for {needle}"
        );
    }
}
