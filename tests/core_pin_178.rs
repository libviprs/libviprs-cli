#![cfg(feature = "pvec-convert")]

use libviprs::pvec_convert::PvecConversionOutput;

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
fn the_core_pin_is_libviprs_main_33bf4341() {
    const CORE: &str = "33bf4341";
    let root = env!("CARGO_MANIFEST_DIR");
    for file in ["Cargo.toml", "Cargo.lock"] {
        let text = std::fs::read_to_string(format!("{root}/{file}")).unwrap();
        assert!(
            !text.contains("1771d642"),
            "{file} still names the core at 1771d642"
        );
        assert!(
            text.contains(&format!("rev = \"{CORE}"))
                || file == "Cargo.lock" && text.contains(&format!("libviprs?rev={CORE}")),
            "{file} does not name libviprs main {CORE}"
        );
    }
}
