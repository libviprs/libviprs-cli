//! libviprs-cli#211, the drawing half: `viprs plot --manifest` and `viprs pvec convert --manifest` list a drawing's
//! layers, layouts, viewports and layer states without converting, and `--choices FILE.json` applies a
//! `CadChoices` document, per layer and per viewport. Every cell reads what a conversion wrote (the entity count
//! of the artifact), not an exit code. The drawing is written here with acadrust and is tiny.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn viprs() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_viprs"));
    cmd.env_remove("LIBVIPRS_PLOT_CTB")
        .env_remove("LIBVIPRS_PLOT_PC3")
        .env(
            "LIBVIPRS_CONFIG_DIR",
            std::env::temp_dir().join(format!("viprs-cad-211-no-config-{}", std::process::id())),
        );
    cmd
}

fn run(args: &[&str]) -> Output {
    viprs().args(args).output().expect("viprs must spawn")
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("the process must exit normally")
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viprs-cad-211-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[cfg(feature = "pvec-convert")]
fn drawing(dir: &Path) -> PathBuf {
    use acadrust::entities::{Line, Viewport};
    use acadrust::objects::ObjectType;
    use acadrust::tables::Layer;
    use acadrust::types::Vector3;
    use acadrust::{CadDocument, DxfWriter, EntityType};
    let mut doc = CadDocument::new();
    for name in ["WALLS", "ANNO"] {
        doc.layers
            .add(Layer::new(name))
            .expect("the layer is added");
    }
    doc.assign_table_entry_handles();
    for (n, name) in ["WALLS", "ANNO"].into_iter().enumerate() {
        let y = n as f64 * 5.0;
        let mut line = Line::from_coords(0.0, y, 0.0, 10.0, y, 0.0);
        line.common.layer = name.into();
        doc.add_entity(EntityType::Line(line))
            .expect("the line is added");
    }
    doc.add_layout("SHEET_A").expect("the layout is added");
    let mut window = Viewport::with_size(Vector3::new(100.0, 100.0, 0.0), 80.0, 60.0);
    window.id = 2;
    window.view_height = 30.0;
    window.view_center = Vector3::new(5.0, 5.0, 0.0);
    doc.add_entity_to_layout(EntityType::Viewport(Box::new(window)), "SHEET_A")
        .expect("the viewport is added");
    for object in doc.objects.values_mut() {
        if let ObjectType::Layout(l) = object
            && l.name == "SHEET_A"
        {
            l.paper_size = "ISO_A3_(420.00_x_297.00_MM)".into();
            l.paper_width = 420.0;
            l.paper_height = 297.0;
            l.plot_paper_units = 1;
            l.plot_type = 5;
            l.plot_scale_numerator = 1.0;
            l.plot_scale_denominator = 1.0;
            l.plot_rotation = 0;
            l.plot_margin_left = 0.0;
            l.plot_margin_bottom = 0.0;
            l.plot_origin_x = 0.0;
            l.plot_origin_y = 0.0;
        }
    }
    let path = dir.join("plan.dxf");
    std::fs::write(
        &path,
        DxfWriter::new(&doc).write_to_vec().expect("the DXF writes"),
    )
    .unwrap();
    path
}

fn artifact_entities(dir: &Path, name: &str) -> u64 {
    let out = run(&["pvec", "info", s(&dir.join(name)), "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("info --json is JSON");
    json["entities"].as_u64().expect("an entity count")
}

fn sheet_entities(dir: &Path) -> u64 {
    let name = listing(dir)
        .into_iter()
        .find(|n| n.ends_with(".pvec") && n.contains("SHEET_A"))
        .unwrap_or_else(|| panic!("no sheet in {:?}", listing(dir)));
    artifact_entities(dir, &name)
}

fn write_choices(dir: &Path, name: &str, body: serde_json::Value) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_vec(&body).unwrap()).unwrap();
    path
}

#[cfg(feature = "pvec-convert")]
fn viewport_key(drawing: &Path) -> String {
    let out = run(&["plot", s(drawing), "--manifest", "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("--json prints JSON");
    let layout = json["layouts"]
        .as_array()
        .expect("layouts")
        .iter()
        .find(|l| l["name"] == "SHEET_A")
        .unwrap_or_else(|| panic!("no SHEET_A in {json}"));
    let window = layout["viewports"]
        .as_array()
        .expect("viewports")
        .iter()
        .find(|v| v["status"] != "paper")
        .unwrap_or_else(|| panic!("no window in {layout}"));
    format!("SHEET_A/{}", window["id"].as_str().expect("an id"))
}

#[cfg(feature = "pvec-convert")]
#[test]
fn plot_manifest_lists_the_drawing_and_writes_nothing() {
    let dir = scratch("plot-manifest");
    let dxf = drawing(&dir);
    let before = listing(&dir);
    let out = run(&["plot", s(&dxf), "--manifest"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    for needle in ["WALLS", "ANNO", "SHEET_A"] {
        assert!(
            stdout(&out).contains(needle),
            "{needle} in:\n{}",
            stdout(&out)
        );
    }
    assert_eq!(listing(&dir), before);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn the_json_manifest_has_layers_layouts_and_viewports() {
    let dir = scratch("manifest-json");
    let dxf = drawing(&dir);
    let out = run(&["plot", s(&dxf), "--manifest", "--json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).expect("--json prints JSON");
    assert_eq!(json["v"], 1, "{json}");
    assert_eq!(json["kind"], "cad-manifest", "{json}");
    let names: Vec<&str> = json["layers"]
        .as_array()
        .expect("layers")
        .iter()
        .map(|l| l["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"WALLS") && names.contains(&"ANNO"),
        "{names:?}"
    );
    let walls = json["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "WALLS")
        .unwrap();
    assert_eq!(walls["entityCount"]["model"], 1, "{walls}");
    assert!(json["layerStates"].is_array(), "{json}");
    assert!(viewport_key(&dxf).starts_with("SHEET_A/"));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn convert_manifest_lists_the_drawing_and_makes_no_directory() {
    let dir = scratch("convert-manifest");
    let dxf = drawing(&dir);
    let out_dir = dir.join("out");
    for extra in [&[][..], &["--json"][..]] {
        let mut args = vec!["pvec", "convert", s(&dxf), "--manifest"];
        args.extend_from_slice(extra);
        let out = run(&args);
        assert_eq!(code(&out), 0, "{extra:?}: {}", stderr(&out));
        assert!(
            stdout(&out).contains("WALLS"),
            "{extra:?}: {}",
            stdout(&out)
        );
        assert!(!out_dir.exists());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn choices_hide_a_layer_in_model_space() {
    let dir = scratch("model-choices");
    let dxf = drawing(&dir);
    let base = dir.join("base");
    let out = run(&[
        "pvec",
        "convert",
        s(&dxf),
        s(&base),
        "--model",
        "--unit",
        "m",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(artifact_entities(&base, "plan.pvec"), 2);

    let choices = write_choices(
        &dir,
        "choices.json",
        serde_json::json!({"schema": 1, "mode": "model", "layers": {"anno": "hidden"}}),
    );
    let hidden = dir.join("hidden");
    let out = run(&[
        "pvec",
        "convert",
        s(&dxf),
        s(&hidden),
        "--model",
        "--unit",
        "m",
        "--choices",
        s(&choices),
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(artifact_entities(&hidden, "plan.pvec"), 1);

    let plotted = dir.join("plotted");
    let out = run(&[
        "plot",
        s(&dxf),
        s(&plotted),
        "--format",
        "pvec",
        "--model",
        "--unit",
        "m",
        "--choices",
        s(&choices),
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(artifact_entities(&plotted, "plan.pvec"), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn a_viewport_override_changes_the_entity_count_of_a_sheet() {
    let dir = scratch("viewport-choices");
    let dxf = drawing(&dir);
    let key = viewport_key(&dxf);
    let base = dir.join("base");
    let out = run(&["pvec", "convert", s(&dxf), s(&base), "--layout", "SHEET_A"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let before = sheet_entities(&base);

    let choices = write_choices(
        &dir,
        "choices.json",
        serde_json::json!({"schema": 1, "mode": "layouts", "viewports": {key: {"WALLS": "hidden"}}}),
    );
    let hidden = dir.join("hidden");
    let out = run(&[
        "pvec",
        "convert",
        s(&dxf),
        s(&hidden),
        "--layout",
        "SHEET_A",
        "--choices",
        s(&choices),
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sheet_entities(&hidden), before - 1);

    let plotted = dir.join("plotted");
    let out = run(&[
        "plot",
        s(&dxf),
        s(&plotted),
        "--format",
        "pvec",
        "--layout",
        "SHEET_A",
        "--choices",
        s(&choices),
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert_eq!(sheet_entities(&plotted), before - 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn a_choices_file_the_drawing_does_not_fit_is_refused_and_writes_nothing() {
    let dir = scratch("bad-choices");
    let dxf = drawing(&dir);
    let cases = [
        (
            "wrong-mode",
            serde_json::json!({"schema": 1, "mode": "layouts"}),
            2,
            "model",
        ),
        (
            "unknown-layer",
            serde_json::json!({"schema": 1, "mode": "model", "layers": {"NOPE": "hidden"}}),
            1,
            "NOPE",
        ),
        (
            "unknown-viewport",
            serde_json::json!({"schema": 1, "mode": "model", "viewports": {"SHEET_A/99": {"WALLS": "hidden"}}}),
            1,
            "SHEET_A/99",
        ),
        (
            "unknown-field",
            serde_json::json!({"schema": 1, "mode": "model", "colour": 1}),
            1,
            "colour",
        ),
    ];
    for (tag, body, want, needle) in cases {
        let choices = write_choices(&dir, &format!("{tag}.json"), body);
        let out_dir = dir.join(format!("out-{tag}"));
        let out = run(&[
            "pvec",
            "convert",
            s(&dxf),
            s(&out_dir),
            "--model",
            "--unit",
            "m",
            "--choices",
            s(&choices),
        ]);
        assert_eq!(code(&out), want, "{tag}: {}", stderr(&out));
        assert!(stderr(&out).contains(needle), "{tag}: {}", stderr(&out));
        assert!(!out_dir.exists(), "{tag}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(feature = "pvec-convert")]
#[test]
fn the_new_flags_refuse_what_they_cannot_combine_with() {
    let dir = scratch("usage");
    let dxf = drawing(&dir);
    let choices = write_choices(
        &dir,
        "c.json",
        serde_json::json!({"schema": 1, "mode": "model"}),
    );
    let out_dir = dir.join("out");
    let cases: [Vec<&str>; 5] = [
        vec![
            "plot",
            s(&dxf),
            s(&out_dir),
            "--format",
            "pvec",
            "--model",
            "--choices",
            s(&choices),
            "--layer-state",
            "X",
        ],
        vec![
            "pvec",
            "convert",
            s(&dxf),
            s(&out_dir),
            "--model",
            "--unit",
            "m",
            "--choices",
            s(&choices),
            "--layer-hidden",
            "X",
        ],
        vec!["plot", s(&dxf)],
        vec!["pvec", "convert", s(&dxf)],
        vec!["plot", s(&dxf), "--json"],
    ];
    for args in cases {
        let out = run(&args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(
            !stderr(&out).contains("unexpected argument"),
            "{args:?} names a flag that does not exist yet: {}",
            stderr(&out)
        );
        assert!(!out_dir.exists(), "{args:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_help_names_the_flags() {
    for command in [["plot", "--help"], ["pvec", "convert"]] {
        let mut args = command.to_vec();
        if command[0] == "pvec" {
            args.push("--help");
        }
        let out = run(&args);
        assert_eq!(code(&out), 0, "{}", stderr(&out));
        for needle in ["--manifest", "--choices"] {
            assert!(
                stdout(&out).contains(needle),
                "{args:?}: {needle} in:\n{}",
                stdout(&out)
            );
        }
    }
}
