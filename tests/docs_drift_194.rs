use std::fs;

fn read(name: &str) -> String {
    fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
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
fn the_pin_entry_promises_only_what_a_viprs_conversion_shows() {
    let changelog = read("CHANGELOG.md");
    let start = changelog.find("## [Unreleased]").unwrap();
    let end = changelog.find("## [0.7.0]").unwrap();
    let entry = changelog[start..end]
        .lines()
        .find(|l| l.contains("libviprs-cli#213"))
        .expect("[Unreleased] has the pin entry");
    let seen = entry
        .split("A user sees the bump")
        .nth(1)
        .and_then(|rest| rest.split(". ").next())
        .unwrap_or_else(|| panic!("the pin entry does not say what a user sees: {entry}"));
    for change in ["dots", "white fills", "text_font"] {
        assert!(
            !seen.contains(change),
            "the pin entry says a user sees {change:?}, which only the core's pdf_page_to_pvec writes and no viprs command calls: {seen}"
        );
    }
    assert!(
        entry.contains("pdf_page_to_pvec"),
        "the pin entry does not say where the PDF converter changes went: {entry}"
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
    assert!(core.contains("| `2019401a`"), "libviprs row: {core}");
    let pvec = row("| pvec (");
    assert!(pvec.contains("=0.2.1"), "pvec row: {pvec}");
    assert!(pvec.contains("59928238"), "pvec row: {pvec}");
}

#[test]
fn the_docs_say_the_core_moved_to_the_0_9_0_line_and_acadrust_to_the_registry() {
    let changelog = read("CHANGELOG.md");
    let start = changelog.find("## [Unreleased]").unwrap();
    let end = changelog.find("## [0.7.0]").unwrap();
    let section = &changelog[start..end];
    for needle in [
        "libviprs-cli#213",
        "2019401a",
        "=0.2.1",
        "acadrust =0.7.0",
        "59928238",
    ] {
        assert!(
            section.contains(needle),
            "[Unreleased] does not mention {needle}"
        );
    }
    let coverage = read("COVERAGE.md");
    assert!(
        !coverage.contains("| `PvecConversion::{images, xref}` (DWG images, external references) | none | missing, later |"),
        "COVERAGE.md still lists images and xref as missing"
    );
    for name in ["README.md", ".github/workflows/release.yml"] {
        let text = read(name);
        assert!(
            !text.contains("libviprs/acadrust") && !text.contains("public git fork"),
            "{name} still names the acadrust fork"
        );
    }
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
    let start = changelog.find("## [Unreleased]").unwrap();
    let end = changelog.find("## [0.7.0]").unwrap();
    let section = &changelog[start..end];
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

#[test]
fn coverage_does_not_call_the_pdf_face_counts_covered() {
    let coverage = read("COVERAGE.md");
    let row = coverage
        .lines()
        .find(|l| l.contains("PdfImageReport::text_faces"))
        .expect("COVERAGE.md has a row for PdfImageReport::text_faces");
    assert!(
        !row.contains("covered"),
        "pvec convert goes through PdfConversion, which writes no text stream, so nothing reads the PDF face counts: {row}"
    );
}
