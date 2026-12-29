use std::path::PathBuf;

use clap::{Args, ValueEnum};

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum LayerMode {
    View,
    Print,
}

/// `viprs pdf layers`: list a PDF's optional content groups, or write a copy with some of them shown or hidden.
#[derive(Args)]
pub(crate) struct LayersArgs {
    /// The PDF to read.
    input: PathBuf,

    /// Where the rewritten PDF goes. Without it nothing is written and the groups are listed. The copy is the input
    /// followed by an incremental update that rewrites the default optional content configuration, so a conversion
    /// of a page (`viprs pvec convert OUT.pdf DIR --page N`) and a render both read the choice. An encrypted file is
    /// refused with exit 1, whatever its password.
    #[arg(value_name = "OUT")]
    output: Option<PathBuf>,

    /// Hide the group with this name. Repeatable. A name two groups share hides both. Needs OUT.
    #[arg(long, value_name = "NAME", requires = "output")]
    hide: Vec<String>,

    /// Show the group with this name. Repeatable, and it wins over --mode. Showing a group of a radio group hides
    /// the others of it unless they are named too. Needs OUT.
    #[arg(long, value_name = "NAME", requires = "output")]
    show: Vec<String>,

    /// Which usage decides the groups that are not named: `view` (what a viewer shows, the default) or `print`
    /// (what a printer prints). Needs OUT.
    #[arg(long, value_enum, requires = "output")]
    mode: Option<LayerMode>,

    /// Print the listing as JSON, `{"v": 1, "kind": "pdf-layers", "pages": [...], "layers": [...], "ocmds": [...],
    /// "rbGroups": [...], "configs": [...]}`, with the core's camelCase names for each group's `on`,
    /// `viewHidden`, `printHidden` and `resolved`. Only for the listing.
    #[arg(long, conflicts_with = "output")]
    json: bool,
}

pub(crate) fn run(args: LayersArgs) {
    #[cfg(feature = "pvec-convert")]
    {
        use libviprs::pvec::pdf_layers::{
            PdfLayerChoices, PdfLayerMode, PdfLayerOverride, apply_pdf_layers, pdf_manifest,
        };
        use serde_json::json;

        let path = args.input.display();
        let bytes = std::fs::read(&args.input)
            .unwrap_or_else(|e| crate::operational_error(&format!("cannot read {path}: {e}")));
        let manifest = pdf_manifest(&bytes)
            .unwrap_or_else(|e| crate::operational_error(&format!("{path}: {e}")));
        let Some(output) = &args.output else {
            if args.json {
                let layers: Vec<_> = manifest
                    .layers
                    .iter()
                    .map(|l| {
                        json!({
                            "id": l.id,
                            "name": l.name,
                            "intent": l.intent,
                            "on": l.on,
                            "viewHidden": l.view_hidden,
                            "printHidden": l.print_hidden,
                            "order": l.order,
                            "rbGroups": l.rb_groups,
                            "spans": l.spans,
                            "resolved": {"view": l.resolved.view, "print": l.resolved.print},
                        })
                    })
                    .collect();
                let pages: Vec<_> = manifest
                    .pages
                    .iter()
                    .map(|p| {
                        json!({
                            "page": p.page,
                            "width": p.width,
                            "height": p.height,
                            "rotationDegrees": p.rotation_degrees,
                        })
                    })
                    .collect();
                let ocmds: Vec<_> = manifest
                    .ocmds
                    .iter()
                    .map(|o| {
                        json!({
                            "id": o.id,
                            "policy": o.policy,
                            "groups": o.groups,
                            "spans": o.spans,
                            "resolved": {"view": o.resolved.view, "print": o.resolved.print},
                        })
                    })
                    .collect();
                let listing = json!({
                    "v": 1,
                    "kind": "pdf-layers",
                    "pages": pages,
                    "layers": layers,
                    "ocmds": ocmds,
                    "rbGroups": manifest.rb_groups,
                    "configs": manifest.configs,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&listing).expect("a listing is JSON")
                );
                return;
            }
            println!("PDF: {path}");
            println!("Pages: {}", manifest.pages.len());
            println!("Layers: {}", manifest.layers.len());
            for l in &manifest.layers {
                println!(
                    "  {}: {}{}{}",
                    l.name,
                    if l.on { "on" } else { "off" },
                    if l.view_hidden {
                        ", hidden in view"
                    } else {
                        ""
                    },
                    if l.print_hidden {
                        ", hidden in print"
                    } else {
                        ""
                    },
                );
            }
            for radio in &manifest.rb_groups {
                let names: Vec<&str> = radio
                    .iter()
                    .filter_map(|id| manifest.layers.iter().find(|l| l.id == *id))
                    .map(|l| l.name.as_str())
                    .collect();
                println!("Radio group: {}", names.join(", "));
            }
            for config in &manifest.configs {
                println!("Config: {config}");
            }
            return;
        };

        if std::fs::canonicalize(output)
            .is_ok_and(|o| std::fs::canonicalize(&args.input).is_ok_and(|i| i == o))
        {
            crate::usage_error(
                "OUT is the input file",
                "give a different path; the input is never rewritten in place",
            );
        }
        let mut choices = PdfLayerChoices {
            mode: match args.mode {
                Some(LayerMode::Print) => PdfLayerMode::Print,
                _ => PdfLayerMode::View,
            },
            ..PdfLayerChoices::default()
        };
        for (names, choice) in [
            (&args.hide, PdfLayerOverride::Hidden),
            (&args.show, PdfLayerOverride::Visible),
        ] {
            for name in names {
                if !manifest.layers.iter().any(|l| l.name == *name) {
                    let known: Vec<&str> =
                        manifest.layers.iter().map(|l| l.name.as_str()).collect();
                    crate::operational_error(&format!(
                        "{path} has no layer named {name:?}; its layers are {}",
                        known.join(", ")
                    ));
                }
                if choices
                    .layers
                    .insert(name.clone(), choice)
                    .is_some_and(|c| c != choice)
                {
                    crate::usage_error(
                        &format!("{name:?} is named by both --hide and --show"),
                        "name a layer once",
                    );
                }
            }
        }
        let rewritten = apply_pdf_layers(&bytes, &choices)
            .unwrap_or_else(|e| crate::operational_error(&format!("{path}: {e}")));
        std::fs::write(output, rewritten).unwrap_or_else(|e| {
            crate::operational_error(&format!("cannot write {}: {e}", output.display()))
        });
        eprintln!(
            "layers  written  {} ({} hidden, {} shown)",
            output.display(),
            args.hide.len(),
            args.show.len()
        );
    }
    #[cfg(not(feature = "pvec-convert"))]
    {
        let _ = args;
        crate::operational_error(
            "`viprs pdf layers` is not in this build; rebuild with `--features pvec-convert`",
        );
    }
}
