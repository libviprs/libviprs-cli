//! libviprs-cli#167, `viprs plot` with `--xrefs DIR` and `--underlays DIR`, walked like `--ctb`, `--pc3` and `--images`.
//!
//! Per kind: the flag, then `LIBVIPRS_PLOT_XREFS` / `LIBVIPRS_PLOT_UNDERLAYS` (a directory), then the
//! directory stored with `viprs plot-defaults set --xrefs|--underlays DIR`, then none, with `--no-defaults`
//! skipping the variable and the stored one and `--xrefs none` (and `--underlays none`) switching a stored one off for a run.
//! Every drawing is built here, every config directory is a scratch one, and the real binary is run. No network.
//!
//! `--fonts DIR` joins them in libviprs-cli#176 (the core's `PdfPlot::fonts` and `PlotDefaultFile::Fonts`, libviprs#1744): the same
//! walk with `LIBVIPRS_PLOT_FONTS`, `fonts.dir`, and the font notes the core makes, written before the flag so every cell starts red.

#![cfg(feature = "pvec-convert")]
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use acadrust::entities::{Insert, Line, Text};
use acadrust::objects::ObjectType;
use acadrust::tables::{BlockRecord, TextStyle};
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgWriter, EntityType};

const SHEET: &str = "Sheet A";

/// The three kinds: flag, variable, and the name the stored default and the notes use.
const KINDS: [(&str, &str, &str); 3] = [
    ("--xrefs", "LIBVIPRS_PLOT_XREFS", "xrefs"),
    ("--underlays", "LIBVIPRS_PLOT_UNDERLAYS", "underlays"),
    ("--fonts", "LIBVIPRS_PLOT_FONTS", "fonts"),
];

/// Runs viprs with none of the variables the walks read, a HOME that does not exist, then `env`.
fn go(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_viprs"));
    cmd.args(args);
    for var in [
        "LIBVIPRS_CONFIG_DIR",
        "LIBVIPRS_PLOT_CTB",
        "LIBVIPRS_PLOT_PC3",
        "LIBVIPRS_PLOT_IMAGES",
        "LIBVIPRS_PLOT_XREFS",
        "LIBVIPRS_PLOT_UNDERLAYS",
        "LIBVIPRS_PLOT_FONTS",
        "XDG_CONFIG_HOME",
        "APPDATA",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", "/nonexistent-viprs-167-home");
    cmd.envs(env.iter().copied());
    cmd.output().expect("viprs must spawn")
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("the process must exit normally")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-plot-167-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A drawing with one layout, one line and one INSERT of an attached xref whose stored path is
/// `C:\Projects\X\xrefs\core.dwg`.
fn drawing(dir: &Path) -> PathBuf {
    let mut doc = CadDocument::new();
    let layout = doc.add_layout(SHEET).expect("layout");
    let Some(ObjectType::Layout(l)) = doc.objects.get_mut(&layout) else {
        panic!("the layout object");
    };
    l.paper_size = "ISO_A3_(420.00_x_297.00_MM)".into();
    l.paper_width = 420.0;
    l.paper_height = 297.0;
    l.plot_paper_units = 1;
    l.plot_type = 5;
    l.plot_scale_numerator = 1.0;
    l.plot_scale_denominator = 1.0;
    let mut xref = BlockRecord::new("core");
    xref.flags.is_xref = true;
    xref.xref_path = "C:\\Projects\\X\\xrefs\\core.dwg".into();
    doc.block_records.add(xref).expect("xref block");
    doc.add_entity_to_layout(
        EntityType::Insert(Insert::new("core", Vector3::new(0.0, 0.0, 0.0))),
        SHEET,
    )
    .expect("insert");
    let line = Line::from_coords(10.0, 10.0, 0.0, 60.0, 10.0, 0.0);
    doc.add_entity_to_layout(EntityType::Line(line), SHEET)
        .expect("line");
    let path = dir.join("plan.dwg");
    fs::write(&path, DwgWriter::write_to_vec(&doc).expect("write")).unwrap();
    path
}

/// `viprs plot` of the drawing into `dir/out.pdf` with `extra` flags and `env`.
fn plot(dir: &Path, extra: &[&str], env: &[(&str, &str)]) -> (Output, PathBuf) {
    let dwg = dir.join("plan.dwg");
    let out_pdf = dir.join("out.pdf");
    let mut args = vec![
        "plot",
        s(&dwg),
        s(&out_pdf),
        "--unit",
        "mm",
        "--layout",
        SHEET,
        "--ctb",
        "none",
    ];
    args.extend(extra);
    (go(&args, env), out_pdf)
}

/// A scratch directory with the drawing, one directory per kind, and a config directory that does not exist yet.
fn setup(tag: &str) -> (PathBuf, PathBuf) {
    let dir = scratch(tag);
    drawing(&dir);
    for (_, _, name) in KINDS {
        fs::create_dir_all(dir.join(name)).unwrap();
    }
    (dir.clone(), dir.join("cfg"))
}

// ---- the flags and the notes --------------------------------------------------------------------------

#[test]
fn each_flag_is_accepted_and_the_notes_name_the_directory_and_the_flag() {
    for (flag, _, name) in KINDS {
        let (dir, _) = setup(&format!("flag-{name}"));
        let d = dir.join(name);
        let (out, pdf) = plot(&dir, &[flag, s(&d)], &[]);
        assert_eq!(code(&out), 0, "{flag}: {}", stderr(&out));
        assert!(pdf.is_file(), "{flag}: no PDF written");
        let err = stderr(&out);
        assert!(
            err.contains(&format!("note: {name} directory: {}", d.display())),
            "{flag}: no directory note in {err}"
        );
        assert!(
            err.contains(&format!("note: {name} from: {flag} {}", d.display())),
            "{flag}: no source note in {err}"
        );
    }
}

#[test]
fn with_no_directory_each_kind_says_none() {
    let (dir, cfg) = setup("none");
    let (out, _) = plot(&dir, &[], &[("LIBVIPRS_CONFIG_DIR", s(&cfg))]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    for (_, _, name) in KINDS {
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: none")),
            "{name}: {}",
            stderr(&out)
        );
    }
}

#[test]
fn the_variable_is_the_second_level_and_the_note_names_it() {
    for (_, var, name) in KINDS {
        let (dir, _) = setup(&format!("env-{name}"));
        let d = dir.join(name);
        let (out, _) = plot(&dir, &[], &[(var, s(&d))]);
        assert_eq!(code(&out), 0, "{var}: {}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: {}", d.display())),
            "{var}: {}",
            stderr(&out)
        );
        assert!(
            stderr(&out).contains(var),
            "{var} is not named: {}",
            stderr(&out)
        );
    }
}

#[test]
fn the_stored_default_is_the_third_level_and_show_and_clear_know_it() {
    for (flag, _, name) in KINDS {
        let (dir, _) = setup(&format!("stored-{name}"));
        let cfg = dir.join("cfg");
        let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
        let d = fs::canonicalize(dir.join(name)).unwrap();
        let set = go(&["plot-defaults", "set", flag, s(&d)], &env);
        assert_eq!(code(&set), 0, "{}", stderr(&set));
        let stored = cfg.join("plot").join(format!("{name}.dir"));
        assert_eq!(
            fs::read_to_string(&stored).unwrap().trim_end(),
            d.to_str().unwrap(),
            "the stored default is the canonical absolute path"
        );
        let (out, _) = plot(&dir, &[], &env);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: {}", d.display())),
            "{}",
            stderr(&out)
        );
        let show = go(&["plot-defaults", "show"], &env);
        assert_eq!(code(&show), 0, "{}", stderr(&show));
        assert!(
            stdout(&show).contains(&format!("{name} directory: stored default")),
            "{}",
            stdout(&show)
        );
        let json = go(&["plot-defaults", "show", "--json"], &env);
        assert!(
            stdout(&json).contains(&format!("\"{name}\"")) && stdout(&json).contains("\"stored\""),
            "{}",
            stdout(&json)
        );
        let clear = go(&["plot-defaults", "clear", flag], &env);
        assert_eq!(code(&clear), 0, "{}", stderr(&clear));
        assert!(!stored.exists(), "clear {flag} left {}", stored.display());
    }
}

#[test]
fn clear_with_no_flag_removes_both_and_clear_one_leaves_the_other() {
    let (dir, cfg) = setup("clear");
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    for (flag, _, name) in KINDS {
        let d = fs::canonicalize(dir.join(name)).unwrap();
        assert_eq!(code(&go(&["plot-defaults", "set", flag, s(&d)], &env)), 0);
    }
    assert_eq!(
        code(&go(&["plot-defaults", "clear", "--underlays"], &env)),
        0
    );
    assert!(cfg.join("plot/xrefs.dir").is_file());
    assert!(cfg.join("plot/fonts.dir").is_file());
    assert!(!cfg.join("plot/underlays.dir").exists());
    assert_eq!(code(&go(&["plot-defaults", "clear"], &env)), 0);
    assert!(!cfg.join("plot/xrefs.dir").exists());
    assert!(!cfg.join("plot/fonts.dir").exists());
}

#[test]
fn the_flag_beats_the_variable_beats_the_stored_default_and_no_defaults_skips_the_last_two() {
    for (flag, var, name) in KINDS {
        let (dir, _) = setup(&format!("walk-{name}"));
        let cfg = dir.join("cfg");
        let stored = fs::canonicalize(dir.join(name)).unwrap();
        let envdir = dir.join("by-env");
        let flagdir = dir.join("by-flag");
        fs::create_dir_all(&envdir).unwrap();
        fs::create_dir_all(&flagdir).unwrap();
        let cfg_env = ("LIBVIPRS_CONFIG_DIR", s(&cfg));
        assert_eq!(
            code(&go(&["plot-defaults", "set", flag, s(&stored)], &[cfg_env])),
            0
        );
        let (out, _) = plot(&dir, &[], &[cfg_env, (var, s(&envdir))]);
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: {}", envdir.display())),
            "variable over stored: {}",
            stderr(&out)
        );
        let (out, _) = plot(&dir, &[flag, s(&flagdir)], &[cfg_env, (var, s(&envdir))]);
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: {}", flagdir.display())),
            "flag over variable: {}",
            stderr(&out)
        );
        let (out, _) = plot(&dir, &["--no-defaults"], &[cfg_env, (var, s(&envdir))]);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: none")),
            "--no-defaults: {}",
            stderr(&out)
        );
        let (out, _) = plot(
            &dir,
            &["--no-defaults", flag, s(&flagdir)],
            &[cfg_env, (var, s(&envdir))],
        );
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: {}", flagdir.display())),
            "--no-defaults never skips a flag: {}",
            stderr(&out)
        );
    }
}

#[test]
fn none_switches_a_stored_default_off_for_one_run() {
    for (flag, _, name) in KINDS {
        let (dir, _) = setup(&format!("off-{name}"));
        let cfg = dir.join("cfg");
        let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
        let d = fs::canonicalize(dir.join(name)).unwrap();
        assert_eq!(code(&go(&["plot-defaults", "set", flag, s(&d)], &env)), 0);
        let (out, _) = plot(&dir, &[flag, "none"], &env);
        assert_eq!(code(&out), 0, "{flag} none: {}", stderr(&out));
        assert!(
            stderr(&out).contains(&format!("note: {name} directory: none")),
            "{}",
            stderr(&out)
        );
    }
}

// ---- refusals -----------------------------------------------------------------------------------------

#[test]
fn a_variable_or_flag_naming_a_missing_directory_exits_1_and_writes_nothing() {
    for (flag, var, name) in KINDS {
        let (dir, _) = setup(&format!("missing-{name}"));
        let gone = dir.join("gone");
        let (out, pdf) = plot(&dir, &[], &[(var, s(&gone))]);
        assert_eq!(code(&out), 1, "{var}: {}", stderr(&out));
        assert!(!pdf.exists(), "{var}: a PDF was written");
        let (out, pdf) = plot(&dir, &[flag, s(&gone)], &[]);
        assert_eq!(code(&out), 1, "{flag}: {}", stderr(&out));
        assert!(!pdf.exists(), "{flag}: a PDF was written");
    }
}

#[test]
fn a_stored_default_that_is_not_a_directory_any_more_is_plot_default_unreadable() {
    for (flag, _, name) in KINDS {
        let (dir, _) = setup(&format!("gone-{name}"));
        let cfg = dir.join("cfg");
        let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
        let d = dir.join(format!("moved-{name}"));
        fs::create_dir_all(&d).unwrap();
        let d = fs::canonicalize(&d).unwrap();
        assert_eq!(code(&go(&["plot-defaults", "set", flag, s(&d)], &env)), 0);
        fs::remove_dir(&d).unwrap();
        let (out, pdf) = plot(&dir, &[], &env);
        assert_eq!(code(&out), 1, "{}", stderr(&out));
        assert!(
            stderr(&out).contains("plot-default-unreadable"),
            "{}",
            stderr(&out)
        );
        assert!(!pdf.exists());
    }
}

#[test]
fn plot_defaults_set_needs_a_directory_that_exists() {
    for (flag, _, _) in KINDS {
        let (dir, cfg) = setup("set-bad");
        let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
        let out = go(&["plot-defaults", "set", flag, s(&dir.join("nope"))], &env);
        assert_eq!(code(&out), 1, "{flag}: {}", stderr(&out));
        assert!(!cfg.exists(), "{flag}: stored something");
    }
}

#[test]
fn a_flag_without_a_value_is_a_usage_mistake() {
    for (flag, _, _) in KINDS {
        let out = go(&["plot", "a.dwg", "a.pdf", flag], &[]);
        assert_eq!(code(&out), 2, "{flag}: {}", stderr(&out));
        // The flag has to exist and want a value: "unexpected argument" is the flag not being there.
        assert!(
            !stderr(&out).contains("unexpected argument"),
            "{flag} is not a flag yet: {}",
            stderr(&out)
        );
    }
}

#[test]
fn the_flags_belong_to_a_pdf_plot_and_say_so() {
    for (flag, _, name) in KINDS {
        let (dir, _) = setup(&format!("fmt-{name}"));
        let d = dir.join(name);
        let dwg = dir.join("plan.dwg");
        let out = go(
            &[
                "plot",
                s(&dwg),
                s(&dir.join("sheets")),
                "--format",
                "pmtiles",
                "--ctb",
                "none",
                flag,
                s(&d),
            ],
            &[],
        );
        assert_eq!(code(&out), 2, "{flag}: {}", stderr(&out));
        assert!(stderr(&out).contains("--format pdf"), "{}", stderr(&out));
    }
}

// ---- what the core does with the directories ----------------------------------------------------------

#[test]
fn an_xref_the_directory_does_not_hold_is_named_in_a_plot_note_with_its_stored_path() {
    let (dir, _) = setup("xref-missing");
    let d = dir.join("xrefs");
    let (out, _) = plot(&dir, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("note: xref-not-found"),
        "{}",
        stderr(&out)
    );
    assert!(stderr(&out).contains("core.dwg"), "{}", stderr(&out));
}

#[cfg(unix)]
#[test]
fn an_xref_the_core_refuses_exits_1_with_a_plot_file_code_and_writes_nothing() {
    // A symlink that leaves the directory is refused by the core's lookup, whatever it points at.
    let (dir, _) = setup("xref-bad");
    let d = dir.join("xrefs");
    let outside = dir.join("outside.dwg");
    fs::write(&outside, b"this is not a drawing").unwrap();
    std::os::unix::fs::symlink(&outside, d.join("core.dwg")).unwrap();
    let (out, pdf) = plot(&dir, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("plot-file-"), "{}", stderr(&out));
    assert!(!pdf.exists());
}

#[test]
fn an_xref_file_that_is_no_drawing_exits_1_naming_the_open_failure_and_writes_nothing() {
    let (dir, _) = setup("xref-garbage");
    let d = dir.join("xrefs");
    fs::write(d.join("core.dwg"), b"this is not a drawing").unwrap();
    let (out, pdf) = plot(&dir, &["--xrefs", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("OPEN_FAILED"), "{}", stderr(&out));
    assert!(!pdf.exists());
}

// ---- fonts: what the core does with the directory -----------------------------------------------------

/// A shapes 1.0 file with one glyph, 'L'.
fn shx() -> Vec<u8> {
    let mut v = b"AutoCAD-86 shapes 1.0\r\n\x1a".to_vec();
    let info: Vec<u8> = [b"TINY\0".as_slice(), &[10, 3, 0, 0]].concat();
    let l: Vec<u8> = [b"L\0".as_slice(), &[0xA4, 0x50, 2, 8, 0, 0xF6, 0]].concat();
    for n in [0u16, 76, 2] {
        v.extend_from_slice(&n.to_le_bytes());
    }
    for (n, d) in [(0u16, &info), (76, &l)] {
        v.extend_from_slice(&n.to_le_bytes());
        v.extend_from_slice(&(d.len() as u16).to_le_bytes());
    }
    v.extend_from_slice(&info);
    v.extend_from_slice(&l);
    v
}

/// Replaces the drawing with one whose only entity is a TEXT in a style naming `font` (and `big`).
fn text_drawing(dir: &Path, font: &str, big: &str) {
    let mut doc = CadDocument::new();
    let layout = doc.add_layout(SHEET).expect("layout");
    let Some(ObjectType::Layout(l)) = doc.objects.get_mut(&layout) else {
        panic!("the layout object");
    };
    l.paper_size = "ISO_A3_(420.00_x_297.00_MM)".into();
    l.paper_width = 420.0;
    l.paper_height = 297.0;
    l.plot_paper_units = 1;
    l.plot_type = 5;
    l.plot_scale_numerator = 1.0;
    l.plot_scale_denominator = 1.0;
    let mut style = TextStyle::new("S1");
    style.font_file = font.into();
    style.big_font_file = big.into();
    doc.text_styles.add(style).expect("style");
    let mut t = Text::with_value("LL", Vector3::new(20.0, 20.0, 0.0)).with_height(10.0);
    t.style = "S1".into();
    doc.add_entity_to_layout(EntityType::Text(t), SHEET)
        .expect("text");
    fs::write(
        dir.join("plan.dwg"),
        DwgWriter::write_to_vec(&doc).expect("write"),
    )
    .unwrap();
}

#[test]
fn a_font_the_directory_holds_is_used_and_not_noted_as_substituted() {
    let (dir, _) = setup("font-ok");
    text_drawing(&dir, "tiny.shx", "");
    let d = dir.join("fonts");
    fs::write(d.join("tiny.shx"), shx()).unwrap();
    let (out, pdf) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(pdf.is_file());
    assert!(
        !stderr(&out).contains("font-substituted"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_font_the_directory_does_not_hold_is_a_plot_note_and_the_plot_goes_on() {
    let (dir, _) = setup("font-missing");
    text_drawing(&dir, "gone.shx", "");
    let d = dir.join("fonts");
    fs::write(d.join("tiny.shx"), shx()).unwrap();
    let (out, pdf) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(pdf.is_file());
    assert!(
        stderr(&out).contains("note: font-substituted gone.shx"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_big_font_the_directory_does_not_hold_is_a_plot_note() {
    let (dir, _) = setup("font-big");
    text_drawing(&dir, "tiny.shx", "bigf.shx");
    let d = dir.join("fonts");
    fs::write(d.join("tiny.shx"), shx()).unwrap();
    let (out, _) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("note: big-font-not-found bigf.shx"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_font_that_is_there_and_bad_exits_1_with_a_plot_file_code_and_writes_nothing() {
    let (dir, _) = setup("font-bad");
    text_drawing(&dir, "tiny.shx", "");
    let d = dir.join("fonts");
    fs::write(d.join("tiny.shx"), b"definitely not a compiled font file").unwrap();
    let (out, pdf) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-unreadable"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[test]
fn a_font_over_the_core_cap_exits_1_with_plot_file_too_large() {
    let (dir, _) = setup("font-big-file");
    text_drawing(&dir, "tiny.shx", "");
    let d = dir.join("fonts");
    let f = fs::File::create(d.join("tiny.shx")).unwrap();
    f.set_len(libviprs::cad::plot_files::MAX_PLOT_FONT_BYTES as u64 + 1)
        .unwrap();
    let (out, pdf) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(
        stderr(&out).contains("plot-file-too-large"),
        "{}",
        stderr(&out)
    );
    assert!(!pdf.exists());
}

#[cfg(unix)]
#[test]
fn a_font_that_is_a_link_out_of_the_directory_exits_1_and_writes_nothing() {
    let (dir, _) = setup("font-link");
    text_drawing(&dir, "tiny.shx", "");
    let d = dir.join("fonts");
    let outside = dir.join("outside.shx");
    fs::write(&outside, shx()).unwrap();
    std::os::unix::fs::symlink(&outside, d.join("tiny.shx")).unwrap();
    let (out, pdf) = plot(&dir, &["--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    assert!(stderr(&out).contains("plot-file-"), "{}", stderr(&out));
    assert!(!pdf.exists());
}

#[test]
fn the_stored_fonts_directory_is_what_a_plot_reads_the_fonts_from() {
    let (dir, _) = setup("font-stored");
    text_drawing(&dir, "tiny.shx", "");
    let cfg = dir.join("cfg");
    let env = [("LIBVIPRS_CONFIG_DIR", s(&cfg))];
    let d = fs::canonicalize(dir.join("fonts")).unwrap();
    fs::write(d.join("tiny.shx"), b"not a font").unwrap();
    assert_eq!(
        code(&go(&["plot-defaults", "set", "--fonts", s(&d)], &env)),
        0
    );
    let (out, _) = plot(&dir, &[], &env);
    assert_eq!(
        code(&out),
        1,
        "the stored directory is read: {}",
        stderr(&out)
    );
    assert!(
        stderr(&out).contains("plot-file-unreadable"),
        "{}",
        stderr(&out)
    );
    // --fonts none ignores it for the run.
    let (out, _) = plot(&dir, &["--fonts", "none"], &env);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
}

#[test]
fn references_lists_the_fonts_a_style_names_and_says_where_the_fonts_directory_found_them() {
    let (dir, _) = setup("font-refs");
    text_drawing(&dir, "tiny.shx", "bigf.shx");
    let d = dir.join("fonts");
    fs::write(d.join("tiny.shx"), shx()).unwrap();
    let (out, pdf) = plot(&dir, &["--references", "--json", "--fonts", s(&d)], &[]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(&out)));
    let files = v["files"].as_array().expect("files");
    let font = files
        .iter()
        .find(|f| f["kind"] == "font" && f["stored"] == "tiny.shx")
        .unwrap_or_else(|| panic!("no tiny.shx row: {v}"));
    assert!(
        font["resolved"]
            .as_str()
            .is_some_and(|p| p.ends_with("tiny.shx")),
        "{v}"
    );
    let big = files
        .iter()
        .find(|f| f["kind"] == "big-font" && f["stored"] == "bigf.shx")
        .unwrap_or_else(|| panic!("no bigf.shx row: {v}"));
    assert!(big["resolved"].is_null(), "{v}");
    assert!(!pdf.exists(), "--references must write nothing");
}

// ---- the docs -----------------------------------------------------------------------------------------

#[test]
fn readme_and_changelog_name_the_new_flags() {
    let read = |f: &str| fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(f)).unwrap();
    let readme = read("README.md");
    for needle in [
        "--xrefs",
        "--underlays",
        "LIBVIPRS_PLOT_XREFS",
        "LIBVIPRS_PLOT_UNDERLAYS",
        "plot-defaults set --xrefs",
        "xref-not-found",
        "--fonts",
        "LIBVIPRS_PLOT_FONTS",
        "plot-defaults set --fonts",
        "font-substituted",
    ] {
        assert!(
            readme.contains(needle),
            "README.md does not mention {needle}"
        );
    }
    assert!(
        read("CHANGELOG.md").contains("--fonts"),
        "CHANGELOG.md does not mention --fonts"
    );
}
