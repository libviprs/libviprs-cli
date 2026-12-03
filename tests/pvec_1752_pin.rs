//! libviprs#1752 (D1.3): the pvec this crate pins carries the two component streams of libviprs/pvec#324 and the
//! calibration extension of #322. Written before the pin moved, so it starts red.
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
fn the_core_this_crate_pins_names_the_same_pvec() {
    // the lockstep test reads the core's manifest; this one holds the number the 1752 move is about
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    assert!(
        !manifest.contains("e1a768ba"),
        "a pvec dependency still names the pre-324 revision"
    );
}
