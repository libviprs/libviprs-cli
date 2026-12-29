use std::collections::HashSet;
use std::path::Path;

use pvec_capabilities::Registry;
use pvec_components::{BackgroundFillStream, EntityLinkStream, check_residual};
use pvec_container::integrity::DigestStatus;
use pvec_container::source::MemorySource;
use pvec_container::{ContainerReader, ReadError, ReaderConfig};
use pvec_facade::components::{
    FontClass, FontFace, HatchStream, LayerStream, LineStyleStream, ProvenanceStream, SkipReason,
    Stream, TextFontStream, TextStream,
};
use pvec_facade::unstable::{
    Calibration, CrsKind, EffectiveScale, FitMethod, Provenance, ScaleClaim, recalibrate_file,
};
use pvec_facade::{PvecReader, Resolution, StableId};
use serde_json::{Value, json};

use super::{CalibrateArgs, ResolveArgs};
use crate::operational_error;
use crate::pvec_raster::imp::{chain, open_pvec, read_file};

fn provenance_name(p: &Provenance) -> &'static str {
    match p {
        Provenance::DeclaredUnit => "declared-unit",
        Provenance::PlanScale { .. } => "plan-scale",
        Provenance::Measured { .. } => "measured",
        Provenance::Georeference => "georeference",
        Provenance::Manual => "manual",
        _ => "other",
    }
}

fn crs_kind_name(kind: CrsKind) -> &'static str {
    match kind {
        CrsKind::Projected => "projected",
        CrsKind::Geographic => "geographic",
        CrsKind::Engineering => "engineering",
        _ => "other",
    }
}

fn skip_reason_name(reason: SkipReason) -> &'static str {
    match reason {
        SkipReason::UnknownCapability => "unknown-capability",
        SkipReason::NotImplemented => "not-implemented",
        SkipReason::IncompatibleVersion => "incompatible-version",
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn text_records(streams: &[Stream]) -> Result<Vec<TextStream>, String> {
    streams
        .iter()
        .filter(|s| s.capability == TextStream::CAPABILITY)
        .map(|s| TextStream::decode(&s.payload).map_err(|e| format!("the text stream: {e}")))
        .collect()
}

fn text_fonts(streams: &[Stream]) -> Result<Vec<TextFontStream>, String> {
    streams
        .iter()
        .filter(|s| s.capability == TextFontStream::CAPABILITY)
        .map(|s| {
            TextFontStream::decode(&s.payload).map_err(|e| format!("the text_font stream: {e}"))
        })
        .collect()
}

fn class_name(class: FontClass) -> &'static str {
    match class {
        FontClass::Unknown => "unknown",
        FontClass::Sans => "sans",
        FontClass::Serif => "serif",
        FontClass::Monospace => "monospace",
        FontClass::Script => "script",
        FontClass::Symbol => "symbol",
        FontClass::Stroke => "stroke",
        _ => "other",
    }
}

fn face_json(face: &FontFace) -> Value {
    json!({
        "class": class_name(face.class),
        "bold": face.bold,
        "italic": face.italic,
        "narrow": face.narrow,
        "weight": face.weight,
        "width": face.width,
        "name": face.name,
    })
}

pub(crate) fn info(file: &Path, as_json: bool) {
    fn refused(file: &Path, what: &str, e: &dyn std::error::Error) -> ! {
        operational_error(&format!(
            "reading the {what} of {}: {}",
            file.display(),
            chain(e)
        ))
    }
    let reader = open_pvec(file);
    let manifest = reader.manifest();
    let entities = reader
        .entity_count()
        .unwrap_or_else(|e| refused(file, "entities", &e));
    let (streams, skipped) = reader
        .streams()
        .unwrap_or_else(|e| refused(file, "streams", &e));
    let layers: Vec<String> = streams
        .iter()
        .filter(|s| s.capability == LayerStream::CAPABILITY)
        .map(|s| LayerStream::decode_at(s.version, &s.payload))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|e| refused(file, "layer table", &e))
        .into_iter()
        .flat_map(|t| t.names)
        .collect();
    let texts: usize = text_records(&streams)
        .unwrap_or_else(|e| operational_error(&format!("reading {}: {e}", file.display())))
        .iter()
        .map(|t| t.records.len())
        .sum();
    let fonts = text_fonts(&streams)
        .unwrap_or_else(|e| operational_error(&format!("reading {}: {e}", file.display())));
    let faces: Vec<&FontFace> = fonts.iter().flat_map(|f| &f.faces).collect();
    let font_runs: usize = fonts.iter().map(|f| f.runs.len()).sum();
    let rasters = reader
        .raster_placements()
        .unwrap_or_else(|e| refused(file, "raster stream", &e))
        .len();
    let background_fills: usize = streams
        .iter()
        .filter(|s| s.capability == BackgroundFillStream::CAPABILITY)
        .map(|s| BackgroundFillStream::decode(&s.payload))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|e| refused(file, "background_fill stream", &e))
        .iter()
        .map(|b| b.hatches.len())
        .sum();
    let links: Vec<_> = streams
        .iter()
        .filter(|s| s.capability == EntityLinkStream::CAPABILITY)
        .map(|s| EntityLinkStream::decode(&s.payload))
        .collect::<Result<Vec<_>, _>>()
        .unwrap_or_else(|e| refused(file, "entity_link stream", &e))
        .into_iter()
        .flat_map(|t| t.links)
        .collect();
    let calibration = reader
        .calibration()
        .unwrap_or_else(|e| refused(file, "calibration", &e));
    let scale = reader
        .effective_scale()
        .unwrap_or_else(|e| refused(file, "calibration", &e));
    let descriptor = reader
        .descriptor()
        .unwrap_or_else(|e| refused(file, "source revision", &e));
    let source_revision = descriptor.source;
    let identity = reader
        .identity()
        .unwrap_or_else(|e| refused(file, "identity section", &e));
    let weak_ids = reader
        .weak_ids()
        .unwrap_or_else(|e| refused(file, "weak ids", &e))
        .len();
    let artifact_digest = descriptor.artifact_digest.map(|d| hex(&d));
    let format = format!(
        "{}.{}.{}",
        descriptor.format.0, descriptor.format.1, descriptor.format.2
    );
    let spatial_index = reader
        .spatial_directory()
        .unwrap_or_else(|e| refused(file, "spatial directory", &e))
        .is_some();

    let registry = Registry::v1();
    let name = |id| registry.get(id).map_or("unknown", |c| c.name);
    let note = calibration
        .as_ref()
        .and_then(|c| c.scale.as_ref())
        .map(|s| s.note.clone());
    let georeference = calibration.as_ref().and_then(|c| c.georeference.as_ref());

    if as_json {
        let scale = match scale {
            EffectiveScale::Calibration {
                metres_per_source_unit,
                provenance,
                uncertainty,
            } => json!({
                "source": "calibration",
                "metres_per_unit": metres_per_source_unit,
                "provenance": provenance_name(&provenance),
                "uncertainty": uncertainty,
                "note": note,
            }),
            EffectiveScale::Manifest { metres_per_unit } => {
                json!({ "source": "manifest", "metres_per_unit": metres_per_unit })
            }
            _ => json!({ "source": "unknown" }),
        };
        let georeference = georeference.map_or(Value::Null, |g| {
            json!({
                "crs_id": g.crs_id,
                "crs_kind": crs_kind_name(g.crs_kind),
                "method": match g.method {
                    FitMethod::Declared => "declared",
                    FitMethod::Fitted => "fitted",
                    FitMethod::Manual => "manual",
                    _ => "other",
                },
                "source_to_crs": g.source_to_crs,
                "control_points": g.control_points.len(),
                "residual_max": g.residual_max,
            })
        });
        let streams: Vec<Value> = streams
            .iter()
            .map(|s| {
                json!({
                    "capability": s.capability.get(),
                    "name": name(s.capability),
                    "version": s.version.to_string(),
                    "bytes": s.payload.len(),
                })
            })
            .collect();
        let skipped: Vec<Value> = skipped
            .iter()
            .map(|s| {
                json!({
                    "capability": s.capability.get(),
                    "name": name(s.capability),
                    "version": s.version.to_string(),
                    "reason": skip_reason_name(s.reason),
                })
            })
            .collect();
        let capabilities: Vec<u32> = manifest.capabilities.iter().map(|c| c.get()).collect();
        let mut document = json!({
            "v": 1,
            "kind": "pvec",
            "path": file.display().to_string(),
            "producer_id": manifest.producer_id,
            "producer_version": manifest.producer_version,
            "metres_per_unit": manifest.metres_per_unit,
            "bounds": { "min": manifest.bounds.min, "max": manifest.bounds.max },
            "capabilities": capabilities,
            "entities": entities,
            "streams": streams,
            "skipped": skipped,
            "layers": layers,
            "text_records": texts,
            "text_faces": faces.len(),
            "text_font_runs": font_runs,
            "faces": faces.iter().map(|f| face_json(f)).collect::<Vec<Value>>(),
            "background_fills": background_fills,
            "links": links
                .iter()
                .map(|l| json!({
                    "entity": l.entity.index(),
                    "uri": l.uri,
                    "description": l.description,
                }))
                .collect::<Vec<Value>>(),
            "rasters": rasters,
            "spatial_index": spatial_index,
            "scale": scale,
            "georeference": georeference,
        });
        document["identity"] = identity.as_ref().map_or(Value::Null, |h| {
            json!({
                "lineage": hex(&h.lineage),
                "ordinal": h.ordinal,
                "parent": hex(&h.parent),
                "next_id": h.next_id,
                "scheme": h.scheme,
                "id_map": hex(&h.id_map),
                "page_encoding": h.page_encoding,
                "flags": h.flags,
                "weak": weak_ids,
            })
        });
        document["artifact_digest"] = json!(artifact_digest);
        document["format"] = json!(format);
        if let Some(r) = &source_revision {
            document["source_revision"] = json!({
                "source_digest": hex(&r.source_digest),
                "source_length": r.source_length,
                "producer_params": hex(&r.producer_params),
                "source_kind": r.source_kind,
                "label": r.label,
            });
        }
        println!("{document}");
        return;
    }

    println!("File: {}", file.display());
    println!(
        "Producer: {} {}",
        manifest.producer_id, manifest.producer_version
    );
    println!("Unit: {} m per unit", manifest.metres_per_unit);
    println!(
        "Bounds: {},{} to {},{}",
        manifest.bounds.min[0],
        manifest.bounds.min[1],
        manifest.bounds.max[0],
        manifest.bounds.max[1]
    );
    if manifest.capabilities.is_empty() {
        println!("Capabilities: none");
    } else {
        let ids: Vec<String> = manifest
            .capabilities
            .iter()
            .map(|c| format!("{} ({})", c.get(), name(*c)))
            .collect();
        println!("Capabilities: {}", ids.join(", "));
    }
    println!("Entities: {entities}");
    println!("Streams: {}", streams.len());
    for s in &streams {
        println!(
            "  {} ({}) v{}, {} bytes",
            name(s.capability),
            s.capability.get(),
            s.version,
            s.payload.len()
        );
    }
    println!("Skipped streams: {}", skipped.len());
    for s in &skipped {
        println!(
            "  {} ({}) v{}: {}",
            name(s.capability),
            s.capability.get(),
            s.version,
            skip_reason_name(s.reason)
        );
    }
    if layers.is_empty() {
        println!("Layers: none");
    } else {
        println!("Layers: {}", layers.join(", "));
    }
    println!("Text records: {texts}");
    println!("Text faces: {}", faces.len());
    println!("Font runs: {font_runs}");
    println!("Background fills: {background_fills}");
    println!("Links: {}", links.len());
    for l in &links {
        if l.description.is_empty() {
            println!("  entity {}: {}", l.entity.index(), l.uri);
        } else {
            println!(
                "  entity {}: {} ({})",
                l.entity.index(),
                l.uri,
                l.description
            );
        }
    }
    println!("Rasters: {rasters}");
    println!(
        "Spatial index: {}",
        if spatial_index { "yes" } else { "no" }
    );
    match scale {
        EffectiveScale::Calibration {
            metres_per_source_unit,
            provenance,
            ..
        } => println!(
            "Scale: {metres_per_source_unit} m per unit (calibration, {})",
            provenance_name(&provenance)
        ),
        EffectiveScale::Manifest { metres_per_unit } => {
            println!("Scale: {metres_per_unit} m per unit (manifest)");
        }
        _ => println!("Scale: unknown"),
    }
    if let Some(r) = &source_revision {
        println!(
            "Source revision: {} bytes, sha256 {}, params {}, kind {}, label {:?}",
            r.source_length,
            hex(&r.source_digest),
            hex(&r.producer_params),
            r.source_kind,
            r.label
        );
    }
    match &identity {
        Some(h) => println!(
            "Identity: lineage {}, revision {}, parent {}, next id {}, scheme {}, weak {weak_ids}",
            hex(&h.lineage),
            h.ordinal,
            hex(&h.parent),
            h.next_id,
            h.scheme
        ),
        None => println!("Identity: none"),
    }
    println!(
        "Artifact digest: {}",
        artifact_digest.as_deref().unwrap_or("none")
    );
    println!("Format: {format}");
    match georeference {
        Some(g) => println!(
            "Georeference: {} ({}, {} control points)",
            g.crs_id,
            crs_kind_name(g.crs_kind),
            g.control_points.len()
        ),
        None => println!("Georeference: none"),
    }
}

pub(crate) fn validate(file: &Path, as_json: bool) {
    let bytes = read_file(file);
    let opened = ContainerReader::open(MemorySource::new(bytes.clone()), ReaderConfig::default())
        .and_then(|reader| {
            let checked = reader.validate()?;
            let digest = reader.verify_artifact_digest()?;
            Ok((reader, checked, digest))
        });
    let (reader, checked, digest) = match opened {
        Ok(parts) => parts,
        Err(e) => {
            let (rule, reason) = (e.rule(), e.to_string());
            if as_json {
                println!(
                    "{}",
                    json!({
                        "v": 1,
                        "kind": "pvec",
                        "path": file.display().to_string(),
                        "valid": false,
                        "rule": rule,
                        "error": reason,
                    })
                );
            }
            operational_error(&format!(
                "{} is not a valid .pvec ({rule}): {reason}",
                file.display()
            ));
        }
    };
    let digest = match digest {
        DigestStatus::Verified => "verified",
        DigestStatus::NotWritten => "not_written",
    };
    let rasters: Vec<(u32, Option<ReadError>)> = reader
        .rasters()
        .into_iter()
        .map(|id| (id, reader.validate_raster(id).err()))
        .collect();
    let (cal_status, cal_rule, cal_message, residual) = match reader.calibration() {
        Ok(None) => ("absent", None, None, None),
        Ok(Some(c)) => match c.georeference.as_ref().map(check_residual).transpose() {
            Ok(residual) => ("ok", None, None, residual),
            Err(e) => (
                "refused",
                Some(e.rule().to_string()),
                Some(e.to_string()),
                None,
            ),
        },
        Err(e) => ("refused", Some(e.rule()), Some(e.to_string()), None),
    };

    let registry = Registry::v1();
    let name = |id| registry.get(id).map_or("unknown", |c| c.name);
    let mut undecoded: Vec<(Option<u32>, &str, String)> = Vec::new();
    let (streams, skipped_streams) = match PvecReader::open(bytes).and_then(|r| r.streams()) {
        Ok((streams, skipped)) => {
            for s in &streams {
                let decoded = match s.capability {
                    c if c == LayerStream::CAPABILITY => {
                        LayerStream::decode_at(s.version, &s.payload).map(drop)
                    }
                    c if c == LineStyleStream::CAPABILITY => {
                        LineStyleStream::decode(&s.payload).map(drop)
                    }
                    c if c == TextStream::CAPABILITY => TextStream::decode(&s.payload).map(drop),
                    c if c == TextFontStream::CAPABILITY => {
                        let text = streams
                            .iter()
                            .find(|t| t.capability == TextStream::CAPABILITY)
                            .map_or_else(
                                || {
                                    Ok(TextStream {
                                        records: Vec::new(),
                                    })
                                },
                                |t| TextStream::decode(&t.payload),
                            );
                        match (TextFontStream::decode(&s.payload), text) {
                            (Ok(fonts), Ok(text)) => fonts.validate(&text),
                            (Err(e), _) => Err(e),
                            (Ok(_), Err(_)) => Ok(()),
                        }
                    }
                    c if c == HatchStream::CAPABILITY => HatchStream::decode(&s.payload).map(drop),
                    c if c == ProvenanceStream::CAPABILITY => {
                        ProvenanceStream::decode(&s.payload).map(drop)
                    }
                    c if c == BackgroundFillStream::CAPABILITY => {
                        BackgroundFillStream::decode(&s.payload).map(drop)
                    }
                    c if c == EntityLinkStream::CAPABILITY => {
                        EntityLinkStream::decode(&s.payload).map(drop)
                    }
                    _ => Ok(()),
                };
                if let Err(e) = decoded {
                    undecoded.push((Some(s.capability.get()), name(s.capability), e.to_string()));
                }
            }
            (streams.len(), skipped.len())
        }
        Err(e) => {
            undecoded.push((None, "components", chain(&e)));
            (0, 0)
        }
    };

    if as_json {
        let rasters: Vec<Value> = rasters
            .iter()
            .map(|(id, e)| {
                json!({
                    "raster": id,
                    "status": if e.is_some() { "skipped" } else { "ok" },
                    "rule": e.as_ref().map(ReadError::rule),
                    "message": e.as_ref().map(ToString::to_string),
                })
            })
            .collect();
        let undecoded: Vec<Value> = undecoded
            .iter()
            .map(|(capability, name, message)| {
                json!({ "capability": capability, "name": name, "message": message })
            })
            .collect();
        println!(
            "{}",
            json!({
                "v": 1,
                "kind": "pvec",
                "path": file.display().to_string(),
                "valid": true,
                "blocks": checked.blocks,
                "entities": checked.entities,
                "skipped_blocks": checked.skipped.len(),
                "artifact_digest": digest,
                "streams": streams,
                "skipped_streams": skipped_streams,
                "undecoded_streams": undecoded,
                "rasters": rasters,
                "calibration": {
                    "status": cal_status,
                    "rule": cal_rule,
                    "message": cal_message,
                    "residual": residual,
                },
            })
        );
        return;
    }

    let refused_rasters = rasters.iter().filter(|(_, e)| e.is_some()).count();
    println!(
        "{}: valid, {} blocks, {} entities, {streams} streams ({skipped_streams} skipped), {} \
         rasters ({refused_rasters} skipped), artifact digest {}",
        file.display(),
        checked.blocks,
        checked.entities,
        rasters.len(),
        digest.replace('_', " ")
    );
    for (id, e) in rasters
        .iter()
        .filter_map(|(id, e)| e.as_ref().map(|e| (id, e)))
    {
        println!("raster {id} skipped ({}): {e}", e.rule());
    }
    match (cal_status, cal_rule, cal_message) {
        ("refused", Some(rule), Some(message)) => {
            println!("calibration refused ({rule}): {message}");
        }
        ("ok", ..) => println!("calibration: ok"),
        _ => println!("calibration: none"),
    }
    for (capability, name, message) in &undecoded {
        match capability {
            Some(id) => println!("stream {id} ({name}) does not decode: {message}"),
            None => println!("the component streams do not read: {message}"),
        }
    }
}

pub(crate) fn text(file: &Path, as_json: bool, with_faces: bool) {
    let reader = open_pvec(file);
    let (streams, _) = reader.streams().unwrap_or_else(|e| {
        operational_error(&format!(
            "reading the streams of {}: {}",
            file.display(),
            chain(&e)
        ))
    });
    let tables = text_records(&streams)
        .unwrap_or_else(|e| operational_error(&format!("reading {}: {e}", file.display())));
    let fonts = text_fonts(&streams)
        .unwrap_or_else(|e| operational_error(&format!("reading {}: {e}", file.display())));
    let mut faces: Vec<Option<&FontFace>> = Vec::new();
    for (n, table) in tables.iter().enumerate() {
        let mut of_table: Vec<Option<&FontFace>> = vec![None; table.records.len()];
        if let Some(font) = fonts.get(n) {
            for run in &font.runs {
                let covered = of_table
                    .iter_mut()
                    .skip(run.first as usize)
                    .take(run.count as usize);
                for slot in covered {
                    *slot = font.faces.get(run.face as usize);
                }
            }
        }
        faces.extend(of_table);
    }
    let records = tables.iter().flat_map(|t| &t.records).zip(faces);
    if as_json {
        let text: Vec<Value> = records
            .map(|(r, face)| {
                json!({
                    "entity": r.entity.index(),
                    "x": r.x,
                    "y": r.y,
                    "height": r.height,
                    "rotation": r.rotation,
                    "text": r.text,
                    "face": face.map_or(Value::Null, face_json),
                })
            })
            .collect();
        println!("{}", json!({ "v": 1, "kind": "pvec", "text": text }));
        return;
    }
    for (r, face) in records {
        let escaped = r
            .text
            .replace('\\', "\\\\")
            .replace('\t', "\\t")
            .replace('\n', "\\n")
            .replace('\r', "\\r");
        print!(
            "{}\t{}\t{}\t{}\t{}\t{escaped}",
            r.entity.index(),
            r.x,
            r.y,
            r.height,
            r.rotation
        );
        if with_faces {
            match face {
                Some(f) => {
                    let flags: String = [(f.bold, 'b'), (f.italic, 'i'), (f.narrow, 'n')]
                        .into_iter()
                        .filter_map(|(on, letter)| on.then_some(letter))
                        .collect();
                    print!(
                        "\t{}\t{}\t{}\t{}",
                        class_name(f.class),
                        if flags.is_empty() { "-" } else { &flags },
                        f.weight,
                        f.name
                    );
                }
                None => print!("\t-\t-\t-\t-"),
            }
        }
        println!();
    }
}

pub(crate) fn ids(file: &Path, as_json: bool, weak_only: bool) {
    let reader = open_pvec(file);
    let ids = reader.stable_ids().unwrap_or_else(|e| {
        operational_error(&format!(
            "reading the stable ids of {}: {}",
            file.display(),
            chain(&e)
        ))
    });
    let weak: HashSet<u64> = if as_json || weak_only {
        reader
            .weak_ids()
            .unwrap_or_else(|e| {
                operational_error(&format!(
                    "reading the weak ids of {}: {}",
                    file.display(),
                    chain(&e)
                ))
            })
            .iter()
            .map(|id| id.get())
            .collect()
    } else {
        HashSet::new()
    };
    let rows = ids
        .iter()
        .filter(|(_, id)| !weak_only || weak.contains(&id.get()));
    if as_json {
        let rows: Vec<Value> = rows
            .map(|(entity, id)| {
                json!({ "entity": entity.index(), "id": id.get(), "weak": weak.contains(&id.get()) })
            })
            .collect();
        println!("{}", json!({ "v": 1, "kind": "pvec", "ids": rows }));
        return;
    }
    for (entity, id) in rows {
        println!("{}\t{}", entity.index(), id.get());
    }
}

pub(crate) fn resolve(args: &ResolveArgs) {
    let reader = open_pvec(&args.file);
    let results: Vec<(u64, &'static str, Option<u64>)> = args
        .ids
        .iter()
        .map(|&id| {
            let answer = reader
                .resolve(&args.lineage, args.seen, StableId::new(id))
                .unwrap_or_else(|e| {
                    operational_error(&format!(
                        "resolving {id} in {}: {}",
                        args.file.display(),
                        chain(&e)
                    ))
                });
            match answer {
                Resolution::Exact(e) => (id, "exact", Some(u64::from(e.index()))),
                Resolution::Changed(e) => (id, "changed", Some(u64::from(e.index()))),
                Resolution::Successor(s) => (id, "successor", Some(s.get())),
                Resolution::Gone => (id, "gone", None),
                Resolution::Unknown => (id, "unknown", None),
                _ => (id, "other", None),
            }
        })
        .collect();
    if args.json {
        let rows: Vec<Value> = results
            .iter()
            .map(|(id, word, detail)| {
                let mut row = json!({ "id": id, "resolution": word });
                if let Some(n) = detail {
                    row[if *word == "successor" {
                        "successor"
                    } else {
                        "entity"
                    }] = json!(n);
                }
                row
            })
            .collect();
        println!(
            "{}",
            json!({
                "v": 1,
                "kind": "pvec",
                "lineage": hex(&args.lineage),
                "seen": args.seen,
                "results": rows,
            })
        );
        return;
    }
    for (id, word, detail) in &results {
        match detail {
            Some(n) => println!("{id}\t{word}\t{n}"),
            None => println!("{id}\t{word}"),
        }
    }
}

pub(crate) fn calibrate(args: &CalibrateArgs) {
    let file = &args.file;
    let current = open_pvec(file).calibration().unwrap_or_else(|e| {
        operational_error(&format!(
            "reading the calibration of {}: {}",
            file.display(),
            chain(&e)
        ))
    });
    let (georeference, external_id, ext) = current
        .map(|c| (c.georeference, c.external_id, c.ext))
        .unwrap_or_default();
    let claim = |metres_per_source_unit, provenance| ScaleClaim {
        metres_per_source_unit,
        provenance,
        uncertainty: args.uncertainty,
        note: args.note.clone().unwrap_or_default(),
    };
    let scale = match (
        args.scale,
        args.plan_scale,
        args.paper_unit,
        args.measured,
        args.distance,
    ) {
        (Some(metres), ..) => Some(claim(metres, Provenance::Manual)),
        (None, Some((numerator, denominator)), Some(paper), ..) => Some(claim(
            paper * f64::from(denominator) / f64::from(numerator),
            Provenance::PlanScale {
                numerator,
                denominator,
                paper_metres_per_unit: paper,
            },
        )),
        (None, None, _, Some([x0, y0, x1, y1]), Some(distance)) => Some(claim(
            distance / (x1 - x0).hypot(y1 - y0),
            Provenance::Measured {
                p0: [x0, y0],
                p1: [x1, y1],
                distance_metres: distance,
            },
        )),
        _ => None,
    };
    let said = scale.as_ref().map(|s| {
        format!(
            "{} m per unit ({})",
            s.metres_per_source_unit,
            provenance_name(&s.provenance)
        )
    });
    let dropped_id =
        (scale.is_none() && georeference.is_none() && ext.is_none() && !external_id.is_empty())
            .then(|| external_id.clone());
    let calibration =
        (scale.is_some() || georeference.is_some() || ext.is_some()).then_some(Calibration {
            scale,
            georeference,
            external_id,
            ext,
        });
    recalibrate_file(file, calibration.as_ref()).unwrap_or_else(|e| {
        operational_error(&format!("calibrating {}: {}", file.display(), chain(&e)))
    });
    match said {
        Some(said) => println!("Calibrated {}: {said}", file.display()),
        None => println!("Removed the scale record from {}", file.display()),
    }
    if let Some(id) = dropped_id {
        eprintln!(
            "Note: the external id {id:?} went with it; a calibration with no scale and no \
             georeference cannot be stored (CAL-09)"
        );
    }
}
