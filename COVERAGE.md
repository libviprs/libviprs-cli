# viprs coverage of libviprs and pvec

I keep this file as the map of what `viprs` exposes against what the two libraries it sits on can do. It is the follow-up to EPIC Q (#63), which brought the CLI level with libviprs 0.5.0. Since then libviprs grew DWG and PDF to PVec conversion and the CLI started reading `.pvec` files through PVec's own facade, so I re-audited both libraries against `viprs` at `b32a5b3` (2026-11-23), and again for CV2.1 (#150) against libviprs `4b443f2f` (2026-11-24), the pin this file now describes. The epic that closes the gaps is #147.

Status words:

- **covered**: a command or flag reaches it and a test drives it.
- **partial**: reachable, but some public options of it are not.
- **missing**: public in the library, no way to reach it from `viprs`. The task id says which epic task closes it.
- **not-CLI**: deliberately left out, with the reason.

## Pins

| Dependency | Pinned rev | Upstream main | What the difference holds |
|---|---|---|---|
| libviprs | `2019401a` (libviprs main, the merge of the 0.9.0 cut, libviprs#1976; before that `33bf4341`, the merge of libviprs#1955, `0193bfc1`, the merge of libviprs#1948, `1771d642`, the merge of epic E into main at E4.6, `785c8a7b`, the libviprs `v0.7.0` tag, which followed `7dad31bd`, main with GEODATA (libviprs#1785) for libviprs-cli#178, and the older pins the 0.7.0 changelog lists) | `2019401a` | `2019401a` is `33bf4341` plus 55 commits of main and the 0.9.0 cut: the PVec crates at `=0.2.1` and acadrust `=0.7.0` from the registry (libviprs#1956), the package allowlist (libviprs#1963), the `text_font` stream for PDF pages and for DWG and DXF text styles (libviprs#1960, #1961, #1962), dots and white fills in the PDF converter (libviprs#1957, #1958), an ATTRIB drawn from its own geometry and MTEXT height codes (libviprs#1969 to #1972) and `keep_rows(false)` dropping a finished sheet's diagnostics (libviprs#1973). The v0.9.0 tag does not exist yet, so the pin is the commit and not the tag name. The identity items the 0.9.0 changelog lists (`IdentityOptions`, `IdentitySummary`, `InstancePath::child_at`) were already in `33bf4341` (libviprs#1834, #1947). From `785c8a7b` the pin carries libviprs#1816 to #1976: the source revision record on write (libviprs#1840), stable entity ids (libviprs#1870, #1878, #1883, #1894, #1896), streamed DWG conversion (libviprs#1838, #1841, #1887, #1904, #1905), the PVec sink streaming to a staging file (libviprs#1867, #1889), fixed-point u8 convolution (libviprs#1882, #1909, #1937), `dwg-acadsharp` moved out to an unpublished crate (libviprs#1826), the registry PVec and acadrust crates (libviprs#1822, #1827, #1941) and the `pdfium-8212` build (libviprs#1824). |
| pvec (facade, capabilities, container, components, geometry) | `=0.2.1` from the registry; `pvec-interchange`, `pvec-conformance` and `pvec-testkit` stay git dependencies at `59928238`, the v0.2.1 tag commit, because 0.2.1 does not publish them (moved from `6a292ee1`, the v0.2.0 tag commit) | `59928238` | pvec#542 to #552: weak ids in the identity section (pvec#542), the `text_font` capability 32 (pvec#552) and format 1.7.0. Before that pvec#323 to #541: the source revision record and the descriptor (pvec#361, #393), the identity section and its resolver (pvec#377, #439, #449, #450, #463, #465), capabilities 29 and 30 (pvec#438, #472) and the `pvec-interchange` rows for them (pvec#533). `tests/pvec_rev_lockstep_150.rs` fails if this crate and the pinned core ever name different PVec versions, and `tests/pvec_1752_pin.rs` holds the registry versions. |

The pin is its own commit (the first of CV2.1), gated on its own, so a regression bisects to the pin and not to a command. The pvec pin stays with the core's; when the core moves it, the same test says so.

## Cargo features

| libviprs feature | viprs feature | Status |
|---|---|---|
| `dwg-acadrust` (core default) | `dwg-acadrust` (default) | covered |
| `pdfium`, `pdfium-static` | same names | covered |
| `svg`, `jxl`, `jp2k`, `avif` | same names | covered |
| `packfile`, `tracing` | same names | covered |
| `object-store-sink`, `s3` | same names | covered (see the object store row) |
| `pvec-raster`, `pvec-convert` | same names (default) | covered |
| `pvec-write`, `pvec-normalized`, `pvec-spline` | through `pvec-convert` and `dwg-acadrust` | covered |
| `pvec-raster-thumbnail` | `pvec-raster-thumbnail` (in `full`, not in `default`) | covered (CV2.1) |
| none (`pvec-interchange` is PVec's, not the core's) | `pvec-export` (in `full`, not in `default`) | covered (CV2.5) |
| `jbig2` | `jbig2` (not in `default`, and not in `full` until the core records its 24 clean fuzz hours) | covered (CV2.2); without it a PDF page that needs the decoder exits 1 and names the feature |
| `serde` | none | not-CLI: it only widens the Rust API; every viprs `--json` output is its own schema |
| `test-util` | none | not-CLI: a sink that sleeps on purpose, for stress tests |

## Image ops (vips families)

| Area | Status |
|---|---|
| 171 op commands across arithmetic, composite, resample, colour, draw, bands, conversion, convolution, morphology, histogram, mosaicing, freqfilt, create, extract, matrix and core | covered: every non-excluded `OP_MAP.md` row is registered, including the `8afc3ae5` re-audit residue (`remainder`, `sobel`, `scharr`, `prewitt`, `canny`, `matrixmultiply`, `join`) |
| 26 `EXCLUDED` rows | not-CLI, each with its reason in `OP_MAP.md` (builders, accessors, `downscale_*` helpers) |

## Codecs

| Capability | viprs | Status |
|---|---|---|
| JPEG save (`Q`, subsample) and load (`shrink`) | `jpegsave`, `jpegload` | covered |
| JPEG restart interval | none | not-CLI: `jpegsave_buffer_restart` is a refusal stub in the core |
| PNG save: deflate level, interlace, palette | `pngsave` | covered |
| PNG bilevel save (`encode_png_bilevel`) | `pngsave --bitdepth 1` on a one-band image, as vips does | covered (CV1.5) |
| TIFF save: none, LZW, deflate; load: page, max-pages | `tiffsave`, `tiffload` | covered |
| TIFF JPEG, CCITT and JPEG 2000 compression, tiled, pyramid, sub-IFD, BigTIFF | none | not-CLI: refusal stubs in the core (`save_tiff_tiled`, `save_bigtiff`, `unsupported_compression`) |
| WebP save (lossless) and load (page, n) | `webpsave`, `webpload` | covered |
| WebP save `keep` (metadata chunks) | `webpsave --keep` (`none`, the default, or `all`) | covered (CV2.3) |
| GIF save (dither, bitdepth, interlace) and load (page, n, max-pages) | `gifsave`, `gifload` | covered |
| JPEG XL save (lossless) | `jxlsave` | covered |
| JPEG XL load `page`, `n` (`decode_jxl_with`) | `jxlload --page --n` | covered (CV1.5) |
| JPEG 2000 save lossless with tile size; load | `jp2ksave`, `jp2kload` | covered |
| JPEG 2000 lossy (`Compression::Lossy { ratio }`) | `jp2ksave --ratio N`, a hidden viprs extension because vips takes a `Q` | covered (CV1.5) |
| Radiance save `exposure`, `aspect` | `radsave --exposure --aspect` (hidden viprs extensions) | covered (CV1.5) |
| Radiance, FITS, CSV, matrix, PPM load and save; Ultra HDR load and save (`Q`, gain map shrink) | the vips-named loaders and savers | covered |
| OpenEXR, NIfTI, Analyze, Matlab, AVIF, SVG (dpi, scale, unlimited) load | the vips-named loaders | covered |
| `.v` read and write | every op OUT, `copy` | covered |
| Metadata fields (`get_fields`, `get_field`) | `viprs info --fields`, the `vipsheader -a` view | covered (CV1.5) |
| Setting arbitrary metadata fields | none | not-CLI: vips has no CLI for it either; `copy` covers the typed ones |
| HEIF/HEIC save, OpenSlide, ImageMagick, `dzsave_buffer` | none | not-CLI: `foreign_stubs`, refusal stubs |
| `decode_file_sequential` | none | not-CLI: a documented alias of `decode_file` |
| Load cache knobs | none | not-CLI: one process per command, there is nothing to reuse |
| Header probe (`probe_file`, `probe_bytes`) | `info`, the pyramid pre-flight | covered |

## PDF

| Capability | viprs | Status |
|---|---|---|
| `pdf_info` (with password), `page_rotate` | `info`, `pdf info`, `pdf rotation` | covered |
| Embedded image extract (dpi, sizing, background, password) | `pdf extract`, `pyramid` | covered |
| PDFium render (budgeted) | `pyramid --render`, `pdf extract --dpi --render-budget` | covered |
| `PdfiumStripSource` streaming render and `BudgetPolicy::AutoAdjustDpi` | `pyramid --render --render-stream`, `--min-dpi`, into a tile tree under `--memory-budget` | covered (CV2.3) |

## Pyramid engine

| Capability | viprs `pyramid` | Status |
|---|---|---|
| Planner: tile size, overlap, centre, deep-zoom/xyz/google | flags | covered |
| Zoomify and IIIF layouts, `with_iiif_id` | `plan`, and `pyramid --layout zoomify` or `iiif` with `--iiif-id` into a directory or an object store | covered (CV2.3) |
| Plan queries (peak memory, DZI manifest, sidecars, tile path, tile rect) | `plan` | covered |
| Concurrency, buffer size, memory budget, parallel, region | flags | covered |
| Explicit `EngineKind` (monolithic, streaming, MapReduce, MapReduce hot cache) | `--engine` | covered (CV2.3) |
| Background colour (`with_background_rgb`) | `--background R,G,B` | covered (CV2.3) |
| Blank tiles (emit, placeholder, tolerance, drop) | flags | covered |
| Failure policy and retry (count, initial backoff) | `--on-failure`, `--retries` | covered |
| Retry multiplier and jitter | `--retry-multiplier`, `--no-retry-jitter` | covered (CV2.3) |
| Resume, overwrite, verify, checkpoint every/root | flags | covered |
| Dedupe (blanks, all), checksums (emit, verify, blake3, sha256), manifest source hash | flags | covered |
| Observers and events | `--events text|json` | covered |
| Cancel token | SIGINT | covered |
| `raster_verify`, `pyramid_verify`, `verify_from_strip_source`, `verify_output` | `verify` | covered |
| Custom `WorkExecutor`, `Extensions`, `RetryingSink`, `MemorySink` | none | not-CLI: in-process composition API |

## Sinks and storage

| Capability | viprs | Status |
|---|---|---|
| Filesystem tree (manifest, checksums, dedupe, resume) | `--storage directory` | covered |
| PMTiles sink (layout, ordered emission, dedupe window, geo transform) | `--storage pmtiles` | covered |
| PMTiles writer metadata (name, description, attribution), internal compression, bounds, centre | `--pmtiles-name`, `--pmtiles-description`, `--pmtiles-attribution`, `--pmtiles-internal-compression`, `--pmtiles-bounds`, `--pmtiles-centre` | covered (CV2.3) |
| PMTiles tile compression | set from `--format` | not-CLI: the field describes the stored blobs, and PNG, JPEG and WebP tiles are compressed already, so a flag could only mislabel them |
| Packfile (tar, tar.gz, zip) | `--packfile`, `packfile://` | covered |
| Object store sink (key prefix, image name) | the object-store key layout written into a directory; `object-store://`, with `s3://` as a deprecated alias | covered (CV2.3) |
| Network object store (S3, HTTP) | none | not-CLI: the core ships no network transport by design (libviprs#1119); upload the directory with `aws s3 sync` or `rclone` |
| PVec raster sink | `--storage pvec` | covered |
| `PvecWriter::with_spill` for the raster sink (the encoded tiles in files, the finish inside a budget; libviprs#1867, #1889) | `pyramid --storage pvec --spill-dir DIR --spill-budget BYTES`; `pmtiles to-pvec` builds through `write_rasters` and `publish(bytes)` and takes neither | covered (libviprs-cli#198) |

## PMTiles

| Capability | viprs `pmtiles` | Status |
|---|---|---|
| Reader (header, metadata, tiles, bounds, geo transform) | `info`, `tile` | covered |
| Validation | `verify` (its own walk, stricter than go-pmtiles) | covered |
| Directory to archive (`migrate_to_pmtiles`) | `pack` | covered |
| Archive to tree | `extract` | covered |
| Archive into a `.pvec` | `to-pvec` | covered |
| `ObjectStoreRangeReader` | none | not-CLI: the core ships no network object store (libviprs#1119) |

## Geo

`GeoTransform` pixel-to-geo, geo-to-pixel and tile centre: covered by `viprs geo`.

## CAD and vector tiles

| Capability | viprs `vector` | Status |
|---|---|---|
| `list_views`, `convert`, `report`, `inspect`, `check` | `views`, `build`, `report`, `info`, `validate` | covered |
| Provider choice and hardened limits | `--provider`, `--hardened` | covered |
| `TilerConfig` knobs past max zoom and deadline (extent, buffer, margin, deviation, simplify, cull, min text, per-tile and per-level caps, max primitives, max tile bytes, oversize policy, max text bytes) | `build`, `report`: one flag each (`--extent` ... `--oversize`) | covered (CV2.4) |
| `AcadrustDecoder::with_limits` (`SourceLimits`) | `views`, `build`, `report`: one flag per limit, layered over `--hardened` | covered (CV2.4) |
| `display_text` (MTEXT escapes) | none | not-CLI: a helper the tiler already applies |

## PVec inside libviprs

| Capability | viprs `pvec` | Status |
|---|---|---|
| DWG to `.pvec` per paper layout, one layout, or model space; stem; unit; geometry only; regions | `convert` | covered |
| `PvecConversion::identity`, `PdfConversion::identity`, `PvecConversionOutput::id_map`, `PdfConversionOutput::id_map` (stable entity ids on write; the map is not embedded, so the caller keeps it) | `pvec convert --identity`, `--previous PARENT.pvec --previous-id-map PARENT.pvec.idmap` for `--model` and a PDF page, writing `<stem>.pvec.idmap`; a paper-layout run writes `<sheet>.pvec.idmap` beside every sheet | covered (libviprs-cli#196); paper sheets too (libviprs-cli#204, on `PvecLayoutSet::identity`): `--previous` and `--previous-id-map` name directories of parent sheets, looked up by file name |
| `PvecConversion::source_revision`, `PvecLayoutSet::source_revision`, `PdfConversion::source_revision` (the source revision record on write, libviprs#1840) | `pvec convert --source-revision LABEL` (sheets, `--model`, a PDF page) and `plot --format pvec --source-revision LABEL`; a usage error for `plot --format pdf\|pmtiles` | covered (libviprs-cli#195) |
| `PvecConversion::annotations` (TEXT, MTEXT and the rest into the text stream, HATCH and SOLID into the hatch stream) | `convert --annotations` | covered (CV2.1) |
| `PvecConversion::texts`, `PvecConversion::fills` (the text stream and the hatch stream, each without the other) | `convert --texts`, `convert --fills`; both refuse `--geometry-only`, `--texts --fills` is `--annotations` | covered (libviprs-cli#212) |
| `PvecConversion::element_rules` (layer, block, colour and lineweight rules for the regions step) | `convert --regions --element-rule` | covered (CV2.1) |
| `PvecConversion::thumbnail`, `pvec::thumbnail` (a PNG of a sheet, strokes only) | `convert --thumbnail` (sheets only, a usage error with `--model` because the core does not cap the height), `pvec thumbnail` (caps width and height; feature `pvec-raster-thumbnail`) | covered (CV2.1) |
| `recalibrate` (set, replace or remove the scale record) | `pvec calibrate`, through the facade's `recalibrate_file` | covered (CV1.4) |
| `PdfConversion` (a PDF page to `.pvec`, image limits) | `convert PAGE.pdf OUT --page N`, with `--max-images`, `--max-image-bytes`, `--max-image-stream-bytes`, `--max-image-pixels` and `--max-pixels-per-image` (needs `pvec-raster` too) | covered (CV2.2) |
| `ConversionProfile`, `CapabilityPolicy`, `allowed_capabilities` | `convert --profile`, `--capability-policy`, `--allow-capability` | covered (CV2.2) |
| Calibration at convert time (`Calibration`, `ScaleClaim`, georeference sidecar import) | `convert --scale`, `--plan-scale` with `--paper-unit`, `--measured` with `--distance`, `--scale-note`, `--scale-uncertainty`, `--georef-sidecar` | covered (CV2.2); a georeference itself (control points, a CRS) is not stated by any flag, since the core fits one only from a PDF viewport |
| `ViewProfile` knobs, `SourceLimits`, `LeafConfig`, `SpillConfig`, `RegionConfig` tuning | `convert --off-layers` ... `--layer-visible` (the view rules), `--max-block-depth` ... `--max-name-bytes` (one flag per limit), `--leaf-capacity` and `--tier0-max-error`, `--spill-dir` and `--spill-budget`, `--region-gap` ... `--region-keep-unlabelled` | covered (CV2.2) |
| `paper_sheets` (list paper layouts without converting) | `pvec layouts` | covered (CV2.1) |
| `PdfPlot` (DWG layouts to a PDF), `PlotSettings` with `PlotDevice`, PC3 and plot style files (`load_pc3`, `load_plot_style`, the 1 MiB and 8 MiB caps and their codes) | `viprs plot --format pdf` with `--ctb`, `--pc3`, `--layout`; model space is a PVEC only, because the core's PDF plot takes paper layouts | covered (CV2.6, #157) |
| `cad::plot_defaults` (`config_dir`, `store`, `load`, `clear`, `PlotDefaultFile`, `PlotDefaultsError` and its codes), `default_plot_style()`, `default_pc3()` | `viprs plot-defaults write\|set\|show\|clear`, and the per-file walk of `viprs plot` (flag, `LIBVIPRS_PLOT_CTB` / `LIBVIPRS_PLOT_PC3`, stored default, built-in), with `--no-defaults` and `--ctb none` | covered (#162); a `.pc3` of the classic compressed kind is refused by `set` (the core reads only the JSON kind as a device) |
| `PdfPlot::hyperlinks`, `PdfPlot::references()` (`PlotReferences`, `ReferencedFile`, `SupportKind`) | `viprs plot --no-hyperlinks`, `--references [--json]` | covered (libviprs-cli#173) |
| `PdfPlot::all_layers` and `ole_previews`, `cad::plot_files::PlotImageBudget` (`plot-file-too-many-pixels`), `PlotDefaultFile::Images` | `viprs plot --all-layers`, `--ole-previews`, `--images DIR`, `--image NAME=FILE`, the `LIBVIPRS_PLOT_IMAGES` walk and `viprs plot-defaults set\|show\|clear --images` | covered (#166) |
| `PvecConversion::ole_previews` and the staged images directory (`PlotImageBudget`) on a PVEC plot | `viprs plot --format pvec --ole-previews` and `--image NAME=FILE` (`--all-layers` stays PDF only; pmtiles refuses both, exit 2) | covered (#221) |
| `PdfPlot::xrefs` and `underlays`, `PlotDefaultFile::Xrefs` and `Underlays` | `viprs plot --xrefs DIR`, `--underlays DIR`, the `LIBVIPRS_PLOT_XREFS` / `LIBVIPRS_PLOT_UNDERLAYS` walks and `viprs plot-defaults set\|show\|clear --xrefs\|--underlays` | covered (#167) |
| `PdfPlot::fonts`, `PlotDefaultFile::Fonts` | `viprs plot --fonts DIR`, the `LIBVIPRS_PLOT_FONTS` walk, `viprs plot-defaults set\|show\|clear --fonts` and `--references` with the directory | covered (#176) |
| `PvecConversionOutput::notes`, the GEODATA georeference of a model-space conversion (libviprs#1785), `report.sheet.notes`, `report.xrefs.notes` | `pvec convert` and `plot --format pvec` print each as `note: ...` and a `georeference: EPSG:... (from the drawing's GEODATA)` line; `pvec info` shows the georeference | covered (libviprs-cli#179). Model space has no sheet summary, so the core's refused-link notes are not surfaced there |
| `PvecConversion::hyperlinks` (capability 28), `PdfPlot::hyperlinks` | `--hyperlinks` and `--no-hyperlinks` on `pvec convert`, `plot --format pdf` and `plot --format pvec`; the setter is only called with a flag, so the library default decides (libviprs#1788 flips it on for a PVEC) | covered (libviprs-cli#181) |
| `PvecConversion::{xrefs, underlays, fonts, images}` | `pvec convert --xrefs\|--underlays\|--fonts\|--images DIR` (flags only) and the same on `plot --format pvec` with the `LIBVIPRS_PLOT_*` and stored walks | covered (libviprs-cli#182) |
| `PvecConversion::references` with the xrefs directory | `plot --references --xrefs DIR` | covered (libviprs-cli#180). Underlays are not in the core's list |
| `PmTilesPlot` (one raster archive per sheet, `RasterLimits`) | `plot --format pmtiles --dpi`, needs `pdfium`; strokes only, since the core gives it no text or fill switch; the CLI writes the `sheets.json` index the core leaves out | covered (CV2.6) |
| `PvecLayoutSet` and `PvecConversion` with a plot style table, plot settings and layer state | `plot --format pvec [--model] [--layer-state]` | covered (CV2.6) |
| `cad_manifest`, `CadChoices`, `apply_choices`, `check_layer_state`, `LayerStateNotFound` | `plot --layer-state NAME` (unknown name exits 1 listing the drawing's states) | covered (CV2.6); the manifest as text or JSON is `plot --manifest` and `pvec convert --manifest`, and `CadChoices` files (per-layer and per-viewport overrides, text switches, a layer state) are `--choices FILE.json` on both (libviprs-cli#211); the choices file's `unit` is not read |
| `resolve_visibility` | only through `apply_choices` (`--choices`); the resolved answer per layer is not printed | missing, later |
| `pdf_manifest`, `apply_pdf_layers`, `PdfLayerChoices` (a PDF's optional content groups and their default configuration) | `pdf layers FILE [--json]`, `pdf layers FILE OUT --hide --show --mode` | covered (libviprs-cli#211); a page conversion and a render read the rewritten file |
| `PvecConversion::{plot_settings, plot_style_table}` | `plot --format pvec --ctb --pc3` (not on `pvec convert`) | covered (CV2.6) |
| `deadline`, `cancel` and `observer` on `PvecConversion`, `PvecLayoutSet`, `PdfPlot` and `PmTilesPlot`; the `code()` strings of the error types | `plot` wires all three (`--deadline SECONDS`, `--progress`, Ctrl-C) and prints the codes; `pvec convert` still has only SIGINT | covered for `plot` (CV2.6), partial for `pvec convert` |
| Raster pyramids into `.pvec` | `pyramid --storage pvec`, `pmtiles to-pvec`, `pvec rasters` | covered |
| `drift`, `dump` | none | not-CLI: fixture regression tooling (the `pvec_drift` example) |
| `libviprs::wire` (`JobDescriptor`, `TileBatch`), serde on `EngineEvent` | none | not-CLI: a distributed-run envelope behind `serde` (libviprs#1874); the CLI runs a pyramid in one process and `--events json` has its own v1 schema |
| `Flattened::{distinct_blocks, prototype_leaves, max_depth}`, `pvec::identity::{entity_key, pdf_entity_key, EntityKey}`, `write_geometry_keyed`, `write_geometry_streamed` | none | not-CLI: byte-model inputs and building blocks the two conversions already call (libviprs#1836, #1838, #1870, #1883) |
| `Raster::try_conv_integer_unrouted` | none | not-CLI: a `#[doc(hidden)]` bench accessor (libviprs#1946) |

## PVec facade and crates

| Capability | viprs | Status |
|---|---|---|
| `PvecReader::manifest`, `entity_count`, the stream list (name, version, size) and skipped streams | `pvec info` | covered (CV1.1) |
| Layer and text streams decoded | `pvec info` (layer names, text count), `pvec text`, `pvec validate` | covered (CV1.1, CV1.2, CV1.3) |
| Line style, hatch and provenance streams decoded | `pvec validate` decodes them, no test writes one | partial |
| Paint order, stroke and fill paint, clip, semantic class streams | `pvec info` lists them by name; nothing decodes them | partial |
| Background fill (27) and entity link (28) streams | `pvec info` (count and link list), `pvec validate` (decoded) | covered (libviprs-cli#172) |
| `PvecReader::identity` (`IdentityHeader`) and `descriptor` (`artifact_digest`, `format`) | `pvec info` (an `Identity:` line, `Artifact digest:` and `Format:`, and `identity`, `artifact_digest` and `format` in `--json`) | covered (libviprs-cli#197) |
| `PvecReader::stable_ids`, `PvecReader::resolve` (`Resolution`) | `pvec ids`, `pvec resolve` | covered (libviprs-cli#197) |
| `PvecReader::{calibration, georeference, effective_scale}` | `pvec info` (scale with its provenance, the georeference object) | covered (CV1.1) |
| PVec's validation: container structure and limits, block checksums, artifact digest (`ContainerReader::{validate, verify_artifact_digest}`) | `pvec validate`, held to PVec's own validator in the tests | covered (CV1.2) |
| Each raster's tiles (`validate_raster`) and the CAL-11 residual (`check_residual`), reported without failing the file | `pvec validate` | covered (CV1.2) |
| `TextStream` records | `pvec text` | covered (CV1.3) |
| `TextFontStream` (capability 32: faces and runs), the faces of a DWG's text styles | `pvec info` (`Text faces`, `Font runs`, `faces`), `pvec text --faces` and the `face` of `--json`, `pvec validate`, and the `text faces: N, font runs: M` line of `pvec convert` and `plot --format pvec` | covered (libviprs-cli#208) |
| `PdfImageReport::text_faces`, `PdfImageReport::text_font_runs` | none | not-CLI: they count the faces `pdf_page_to_pvec` writes, and `pvec convert` goes through `PdfConversion`, which writes no text stream at the pinned rev, so both are 0 for every page it converts (libviprs-cli#208) |
| `IdentitySummary` of the conversion report (libviprs#1953), `PvecReader::weak_ids` (pvec#542) | `pvec convert --identity` and `plot` print `identity: revision N, carried A, ...`; `pvec ids --weak`, the `weak` of `pvec ids --json` and `pvec info` (`Identity: ..., weak N`, `identity.weak`) | covered (libviprs-cli#209) |
| `PvecLayoutSet::keep_rows(false)` (libviprs#1704, #1973) | called by `pvec convert` and `plot --format pvec`, no flag | covered (libviprs-cli#210) |
| `recalibrate_file` | `pvec calibrate` | covered (CV1.4) |
| Raster placements and tiles | `pvec rasters` | covered |
| `PickIndex` (point, rect, nearest) | `pvec pick` | covered (CV2.5) |
| `Tessellate` against an error budget | `pvec tessellate` (`--error`, or `--error-px` with `--units-per-pixel`) | covered (CV2.5) |
| `pvec-interchange` exports (GML, GeoPackage, MVT, PMTiles, STEP, fidelity report) | `pvec export`, with `--report` (feature `pvec-export`, in `full`) | covered (CV2.5; a new optional direct dependency at the core's pvec rev, +1 package in the normal tree) |
| Streaming API (spatial directory, Tier 0, viewport queries) | none | not-CLI: incremental loading for a viewer; a one-shot command has no viewport. `pvec info` reports whether the directory exists |
| `pvec-scene` paint plan | none | not-CLI: PVec ships no rasteriser, so there is no `.pvec` to image path to expose (owner question) |
| `pvec-wasm` | none | not-CLI: the browser ABI |
| PVec's own `pvec` binary: `inspect`, `validate`, `calibrate`, `dump-manifest`, `capabilities` | `pvec info`, `pvec validate`, `pvec calibrate`, `pvec info --json`, `pvec info` (manifest capabilities and skipped streams) | covered (CV1.1, CV1.2, CV1.4) |
| PVec's own `pvec tessellate` | `pvec tessellate` | covered (CV2.5) |
| `pvec compare-step` | none | not in this epic: it needs an external OpenCASCADE evaluator report |
| `pvec bench-open` | none | not-CLI: a benchmark, which only runs through the Mercury queue |
| `pvec identity check`, `pvec identity rebuild` (PVec's `pvec-conformance`, pvec#466, #438) | none | not-CLI: they live in a crate 0.2.0 does not publish, and PVec's own `pvec` binary ships them; `identity_check` is a test oracle here instead |
| `pvec migrate --layout` (pvec#445, #495, #519) | none | not-CLI: 0.2.0 has one layout, and `migrate --layout new` is `MIGRATE-01` because capability 31 was withdrawn |
| `HostBudget`, `Accountant`, `ByteClass`, `Limits` (`pvec_facade::unstable`, pvec#362, #381) | none | not-CLI: a reader byte budget for a one-shot command is not worth an unstable API |
| The plan contract and prefetch margin (pvec#363, #389, #396) | none | not-CLI: viewer streaming, like the streaming API above |
| `PickIndex::fill_from_reader`, `fill_region` (pvec#447), `tessellate_into`, `TessScratch`, `TessellationReport` (pvec#360) | none | not-CLI: same answers as the loops `pvec pick` and `pvec tessellate` run, and the grid fill returns a count only, so `pick` would lose its per-entity skipped list |

## Examples and binaries

libviprs has no binaries. Its five examples (`dwg_gate0`, `pvec_components_cost`, `pvec_drift`, `pvec_writer_memory`, `text_policy_measure`) are measurement and fixture tools, so they are not-CLI. PVec's only user-facing binary is the `pvec` CLI in `pvec-conformance`, mapped above.
