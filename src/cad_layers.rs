use std::convert::Infallible;
use std::path::{Path, PathBuf};

#[cfg(feature = "pvec-convert")]
use libviprs::pvec::ViewProfile;

pub(crate) fn any_path(text: &str) -> Result<PathBuf, Infallible> {
    Ok(PathBuf::from(text))
}

#[cfg(feature = "pvec-convert")]
const MAX_CHOICES_BYTES: u64 = 1 << 20;

#[cfg(feature = "pvec-convert")]
static LOADED: std::sync::OnceLock<(
    libviprs::pvec_convert::CadManifest,
    libviprs::pvec_convert::CadChoices,
)> = std::sync::OnceLock::new();

#[cfg(feature = "pvec-convert")]
pub(crate) fn print_manifest(drawing: &Path, json: bool) {
    use libviprs::cad::CadSource;
    use libviprs::pvec::dwg_acadrust::AcadrustProvider;
    use libviprs::pvec_convert::cad_manifest;

    if !drawing.is_file() {
        crate::operational_error(&format!(
            "{} does not exist or is not a file",
            drawing.display()
        ));
    }
    let manifest = cad_manifest::<AcadrustProvider>(CadSource::Path(drawing)).unwrap_or_else(|e| {
        crate::operational_error(&format!(
            "{} ({})",
            crate::vector::with_causes(&e),
            e.code()
        ))
    });
    if json {
        let mut listing = serde_json::Map::new();
        listing.insert("v".into(), 1.into());
        listing.insert("kind".into(), "cad-manifest".into());
        if let serde_json::Value::Object(fields) =
            serde_json::to_value(&manifest).expect("a manifest is JSON")
        {
            listing.extend(fields);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&listing).expect("a listing is JSON")
        );
        return;
    }
    println!("Drawing: {}", drawing.display());
    println!(
        "Model space: {} entities, {} texts",
        manifest.model_space.entity_count, manifest.model_space.text_count
    );
    println!("Layers: {}", manifest.layers.len());
    for l in &manifest.layers {
        println!(
            "  {}: {}, {}, {}, {}; model {}, paper {}, text {}",
            l.name,
            if l.on { "on" } else { "off" },
            if l.frozen { "frozen" } else { "thawed" },
            if l.locked { "locked" } else { "unlocked" },
            if l.plot { "plots" } else { "no plot" },
            l.entity_count.model,
            l.entity_count.paper,
            l.entity_count.text,
        );
    }
    println!("Layouts: {}", manifest.layouts.len());
    for l in &manifest.layouts {
        let kind = match &l.skip {
            None => "sheet".to_owned(),
            Some(why) => format!("skipped ({why})"),
        };
        let paper = l.paper.as_ref().map_or(String::new(), |p| {
            format!(", paper {:.0} x {:.0} mm", p.width_mm, p.height_mm)
        });
        println!(
            "  {} {}: {kind}{paper}, {} paper entities",
            l.tab, l.name, l.paper_entity_count
        );
        for v in &l.viewports {
            println!(
                "    viewport {}/{}: {}, frozen layers {}",
                l.name,
                v.id,
                v.status,
                if v.frozen_layers.is_empty() {
                    "none".to_owned()
                } else {
                    v.frozen_layers.join(", ")
                }
            );
        }
    }
    println!("Layer states: {}", manifest.layer_states.len());
    for st in &manifest.layer_states {
        println!("  {}{}", st.name, if st.hidden { " (hidden)" } else { "" });
    }
    for w in &manifest.warnings {
        println!("warning: {}: {}", w.code, w.detail);
    }
}

#[cfg(not(feature = "pvec-convert"))]
pub(crate) fn print_manifest(_: &Path, _: bool) {
    crate::operational_error(
        "`--manifest` is not in this build; rebuild with `--features pvec-convert`",
    );
}

#[cfg(feature = "pvec-convert")]
pub(crate) fn load(drawing: &Path, file: &Path, model: bool) {
    use libviprs::cad::CadSource;
    use libviprs::pvec::dwg_acadrust::AcadrustProvider;
    use libviprs::pvec_convert::{CadChoices, CadMode, cad_manifest, check_layer_state};

    let size = std::fs::metadata(file)
        .unwrap_or_else(|e| {
            crate::operational_error(&format!("cannot read {}: {e}", file.display()))
        })
        .len();
    if size > MAX_CHOICES_BYTES {
        crate::operational_error(&format!(
            "{} is {size} bytes; a choices file is at most {MAX_CHOICES_BYTES}",
            file.display()
        ));
    }
    let bytes = std::fs::read(file).unwrap_or_else(|e| {
        crate::operational_error(&format!("cannot read {}: {e}", file.display()))
    });
    let choices: CadChoices = serde_json::from_slice(&bytes)
        .unwrap_or_else(|e| crate::operational_error(&format!("{}: {e}", file.display())));
    let (wants, asked) = if model {
        (CadMode::Model, "model")
    } else {
        (CadMode::Layouts, "layouts")
    };
    if choices.mode != wants {
        crate::usage_error(
            &format!(
                "{} says mode {:?}, and this run is {asked}",
                file.display(),
                if model { "layouts" } else { "model" }
            ),
            &format!("set \"mode\": \"{asked}\" in the file, or change `--model`"),
        );
    }
    let manifest = cad_manifest::<AcadrustProvider>(CadSource::Path(drawing)).unwrap_or_else(|e| {
        crate::operational_error(&format!(
            "{} ({})",
            crate::vector::with_causes(&e),
            e.code()
        ))
    });
    if let Err(e) = check_layer_state(&manifest, &choices) {
        crate::operational_error(&format!("{} ({})", e, e.code()));
    }
    let viewports: Vec<String> = manifest
        .layouts
        .iter()
        .flat_map(|l| {
            l.viewports
                .iter()
                .map(move |v| format!("{}/{}", l.name, v.id))
        })
        .collect();
    let mut unknown: Vec<String> = Vec::new();
    let layer_names = choices
        .layers
        .keys()
        .chain(choices.viewports.values().flat_map(|m| m.keys()));
    for name in layer_names {
        if !manifest
            .layers
            .iter()
            .any(|l| l.name.eq_ignore_ascii_case(name))
        {
            unknown.push(format!("layer {name:?}"));
        }
    }
    for key in choices.viewports.keys() {
        if !viewports.contains(key) {
            unknown.push(format!("viewport {key:?}"));
        }
    }
    if !unknown.is_empty() {
        crate::operational_error(&format!(
            "{} names what {} does not have: {}",
            file.display(),
            drawing.display(),
            unknown.join(", ")
        ));
    }
    let _ = LOADED.set((manifest, choices));
}

#[cfg(feature = "pvec-convert")]
pub(crate) fn apply(profile: ViewProfile) -> ViewProfile {
    match LOADED.get() {
        Some((manifest, choices)) => {
            libviprs::pvec_convert::apply_choices(profile, manifest, choices)
        }
        None => profile,
    }
}
