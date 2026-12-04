//! libviprs-cli#183: the README, the CHANGELOG and COVERAGE.md say what the 0.7.0 CLI exposes of libviprs main
//! 7dad31bd: every flag of #179 to #182, the GEODATA line, and the pin. Written before the docs, so it starts red.

use std::fs;

fn read(name: &str) -> String {
    fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn the_readme_names_every_new_flag_and_the_georeference_line() {
    let readme = read("README.md");
    for needle in [
        "--hyperlinks",
        "--no-hyperlinks",
        "libviprs-cli#179",
        "geodata-not-applied",
        "georeference: EPSG:",
        "libviprs-cli#180",
        "libviprs-cli#181",
        "libviprs-cli#182",
        "pvec convert",
    ] {
        assert!(
            readme.contains(needle),
            "README.md does not mention {needle}"
        );
    }
}

#[test]
fn the_changelog_has_a_line_for_each_issue() {
    let changelog = read("CHANGELOG.md");
    for n in [178, 179, 180, 181, 182] {
        assert!(
            changelog.contains(&format!("libviprs-cli#{n}")),
            "CHANGELOG.md has no line for #{n}"
        );
    }
}

#[test]
fn coverage_has_a_row_for_each_core_item_and_the_new_pin() {
    let coverage = read("COVERAGE.md");
    for needle in [
        "PvecConversionOutput::notes",
        "PvecConversion::hyperlinks",
        "PvecConversion::{xrefs, underlays, fonts, images}",
        "plot --references --xrefs",
        "7dad31bd",
    ] {
        assert!(coverage.contains(needle), "COVERAGE.md has no {needle}");
    }
}
