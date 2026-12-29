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
fn the_pinned_format_version_is_1_7_0() {
    assert_eq!(FORMAT_VERSION, Version::new(1, 7, 0));
}

#[test]
fn the_pvec_crates_the_registry_publishes_are_registry_0_2_1_here() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    for stale in ["e1a768ba", "544afaf8", "6a292ee1"] {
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
            line.contains("version = \"=0.2.1\"") && !line.contains("git"),
            "{name} is not the registry 0.2.1: {line}"
        );
    }
}
