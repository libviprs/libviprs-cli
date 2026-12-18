//! libviprs#1752 (D1.3), moved by libviprs-cli#192: the pvec this crate takes carries the two component streams of
//! libviprs/pvec#324 and the calibration extension of #322, and it is the registry 0.2.0, not a git revision.
#![cfg(feature = "pvec-raster")]

use pvec_capabilities::{CapabilityId, Class, FORMAT_VERSION, Registry, Requirement, Version};

#[test]
fn the_pinned_registry_lists_background_fill_and_entity_link() {
    let r = Registry::v1();
    for (id, name) in [(27, "background_fill"), (28, "entity_link")] {
        let c = r
            .get(CapabilityId::new(id))
            .unwrap_or_else(|| panic!("{id} is not registered"));
        assert_eq!(c.name, name);
        assert_eq!(
            (c.class, c.requirement),
            (Class::Component, Requirement::Optional)
        );
    }
}

#[test]
fn the_pinned_format_version_is_1_4_0() {
    assert_eq!(FORMAT_VERSION, Version::new(1, 4, 0));
}

#[test]
fn the_pvec_crates_the_registry_publishes_are_registry_0_2_0_here() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    for stale in ["e1a768ba", "544afaf8"] {
        assert!(
            !manifest.contains(stale),
            "a pvec dependency still names the git revision {stale}"
        );
    }
    for name in [
        "pvec-facade",
        "pvec-capabilities",
        "pvec-container",
        "pvec-components",
        "pvec-geometry",
    ] {
        let line = manifest
            .lines()
            .find(|l| l.starts_with(&format!("{name} = ")))
            .unwrap_or_else(|| panic!("{name} is not a dependency"));
        assert!(
            line.contains("version = \"=0.2.0\"") && !line.contains("git"),
            "{name} is not the registry 0.2.0: {line}"
        );
    }
}
