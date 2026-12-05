//! libviprs-cli#178: the core this crate pins carries libviprs#1785, a drawing's GEODATA as the PVEC
//! georeference and `PvecConversionOutput::notes`. Written before the pin moved, so it starts red.
#![cfg(feature = "pvec-convert")]

use libviprs::pvec_convert::PvecConversionOutput;

/// Compiles only on a core that has the field, which is what #178 is for.
fn notes_of(out: &PvecConversionOutput) -> &[String] {
    &out.notes
}

#[test]
fn the_pinned_core_has_the_notes_field() {
    let f: fn(&PvecConversionOutput) -> &[String] = notes_of;
    assert!(std::ptr::fn_addr_eq(
        f,
        notes_of as fn(&PvecConversionOutput) -> &[String]
    ));
}

#[test]
fn the_core_pin_is_past_the_geodata_merge() {
    let root = env!("CARGO_MANIFEST_DIR");
    for file in ["Cargo.toml", "Cargo.lock"] {
        let text = std::fs::read_to_string(format!("{root}/{file}")).unwrap();
        assert!(
            !text.contains("a79412a03a51"),
            "{file} still names the core before libviprs#1785"
        );
        assert!(
            text.contains("5a0149bbf741761172151a6f17779b8d66732dbb")
                || file == "Cargo.lock" && text.contains("libviprs?rev="),
            "{file} does not name the libviprs 0.7.0 release commit 5a0149bb"
        );
    }
}
