//! libviprs-cli#178, moved by libviprs-cli#192: the core this crate pins carries libviprs#1785, a drawing's
//! GEODATA as the PVEC georeference and `PvecConversionOutput::notes`, and is libviprs main 1771d642.
#![cfg(feature = "pvec-convert")]

use libviprs::pvec_convert::PvecConversionOutput;

const CORE: &str = "1771d642";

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
fn the_core_pin_is_libviprs_main_1771d642() {
    let root = env!("CARGO_MANIFEST_DIR");
    for file in ["Cargo.toml", "Cargo.lock"] {
        let text = std::fs::read_to_string(format!("{root}/{file}")).unwrap();
        assert!(
            !text.contains("785c8a7b"),
            "{file} still names the core at 785c8a7b"
        );
        assert!(
            text.contains(&format!("rev = \"{CORE}"))
                || file == "Cargo.lock" && text.contains(&format!("libviprs?rev={CORE}")),
            "{file} does not name libviprs main {CORE}"
        );
    }
}
