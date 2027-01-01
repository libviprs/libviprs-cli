# Changelog

Notable changes to `viprs` land here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
the `version` in `Cargo.toml`.

## [Unreleased]

### Added

- `--ole-previews` and `--image NAME=FILE` on `viprs plot --format pvec` (libviprs-cli#221, on the core's `PvecConversion::ole_previews` and the staged images directory a PDF plot uses), so the `.pvec` of a sheet draws the OLE tables and the logo the PDF of the same command does. `--all-layers` stays PDF only, and `--format pmtiles` refuses both new flags (exit 2).
- A conversion with an identity flag prints the identity summary of the report, `identity: revision N, carried A, changed B, retired C, allocated D, weak E`, on stderr for `--model`, a PDF page and each paper sheet written (libviprs-cli#209, on `IdentitySummary`, libviprs#1953); `viprs pvec ids FILE --weak` lists only the weak entities, its `--json` rows get a `weak` boolean, and `viprs pvec info` ends the `Identity:` line with `, weak N` and has `identity.weak` in the JSON (PVec 0.2.1, `PvecReader::weak_ids`). The plain `pvec ids` output is the two columns it was.
- `viprs pvec info`, `text`, `validate` and `convert` read the text_font stream, capability 32 (libviprs-cli#208, on libviprs#1961 and #1962 and PVec 0.2.1): `info` prints `Text faces: N` and `Font runs: M` and `--json` has `text_faces`, `text_font_runs` and `faces`; `pvec text --json` gives each record a `face` (`null` when no run names it, so the JSON has a new key) and `pvec text --faces` appends class, flags, weight and name to the lines, which stay what they were without the flag; `validate` decodes stream 32 and checks its runs against the text stream; and `pvec convert` (a drawing's sheets and `--model`) and `plot --format pvec` print `text faces: N, font runs: M` when the file got faces.
- `--manifest [--json]` and `--choices FILE.json` on `viprs plot` and `viprs pvec convert` (libviprs-cli#211, drawing half, on `cad_manifest` and `apply_choices`): the first lists a drawing's layers, paper layouts with their viewports and layer states and writes nothing (and takes no OUT); the second applies a `CadChoices` document, per-layer and per-viewport overrides, text switches and a layer state, and exits 1 before writing when it names a layer, viewport or state the drawing does not have. A PDF input refuses both. No new dependency.
- `viprs pdf layers FILE [--json]` and `viprs pdf layers FILE OUT --hide NAME --show NAME --mode view|print` (libviprs-cli#211, PDF half, on `libviprs::pvec::pdf_layers`): the first lists a PDF's optional content groups with their on, view-hidden and print-hidden flags, the radio groups and the configuration names; the second writes a copy whose default configuration carries the choice, so `viprs pvec convert OUT DIR --page N` and `pyramid --render` see it. An encrypted file and a name the file does not have are exit 1. No new dependency.
- `--texts` and `--fills` on `viprs pvec convert` (libviprs-cli#212, on the core's `PvecConversion::texts` and `fills`): the text stream and the hatch stream, each without the other. Both refuse `--geometry-only` with exit 2, like `--annotations`, which stays and means both, and a PDF page refuses them too. `viprs plot --format pvec` keeps writing both.
- Paper-layout sheets take `--identity`, `--previous` and `--previous-id-map` (libviprs-cli#204, on `PvecLayoutSet::identity`, libviprs#1948): an id map is written beside every sheet, and `--previous` and `--previous-id-map` name directories of parent sheets, looked up by file name. That name is the whole sheet file name (the stem, which `--stem` keeps stable across renamed drawings, the sheet number and the layout's name), so a different stem, or a layout that was renamed, inserted or reordered, starts a new lineage for its sheet, as does a sheet missing from the parent directory; a parent sheet without a readable id map is exit 1. A failed run leaves no sheet, report or id map it did not already have. The core pin moves to libviprs main `0193bfc1`.
- `viprs pvec info` prints `Identity: lineage ..., revision N, parent ..., next id N, scheme N` (or `Identity: none`), `Artifact digest: ...` and `Format: MAJOR.MINOR.PATCH`, and `--json` has `identity` (null when the file has none), `artifact_digest` and `format`; `viprs pvec ids FILE [--json]` lists each entity with its stable id and `viprs pvec resolve FILE --lineage HEX --seen N ID... [--json]` says what became of an id seen at an older revision: exact, changed, successor, gone or unknown (libviprs-cli#197, on the facade's `PvecReader::{identity, descriptor, stable_ids, resolve}`, PVec#393, #449, #450 and #463). A malformed `--lineage`, `--seen` or id is exit 2.
- `--identity`, `--previous PARENT.pvec` and `--previous-id-map PARENT.pvec.idmap` on `viprs pvec convert` (libviprs-cli#196, on the core's `PvecConversion::identity` and `PdfConversion::identity`, libviprs#1870, #1878, #1883, #1894 and #1896). The artifact gets an identity section and `<stem>.pvec.idmap` is written beside it, staged and renamed with the artifact and its report so a failed run leaves none of the three. `--previous` with `--previous-id-map` (each needs the other, and either implies `--identity`) is the next revision of a lineage. They work for `--model` and for a PDF page, and (libviprs-cli#204) for a drawing's paper sheets. A parent the core refuses exits 1 and names the file.
- `--source-revision LABEL` on `viprs pvec convert` (a DWG's sheets, `--model`, and a PDF page) and on `viprs plot --format pvec` (libviprs-cli#195, on the core's `PvecConversion::source_revision`, `PvecLayoutSet::source_revision` and `PdfConversion::source_revision`, libviprs#1840). Each file gets a source revision record with the SHA-256 and length of the input, its kind (1 DWG, 3 PDF), a hash of the producer parameters and the label, which may be empty; without the flag none is written. `plot --format pdf` and `--format pmtiles` refuse it with exit 2. `sha2` is a new dev-dependency, for the digest the tests compare against.
- `--spill-dir DIR` and `--spill-budget BYTES` on `viprs pyramid --storage pvec` (libviprs-cli#198, on `PvecWriter::with_spill`, libviprs#1867 and #1889). The writer keeps its encoded tiles in files under DIR and its memory inside the budget, so the artifact is never built whole; the output is the same bytes as without them and DIR is empty afterwards, for a failed run too. They need each other, DIR has to exist (exit 1, naming it, when it does not), and any other storage is exit 2. A failed run also drops the writer before it exits, so its spill files go with it. `pmtiles to-pvec` stays as it was.
- `viprs pvec info` prints the source revision record of a file that has one, `Source revision: N bytes, sha256 ..., params ..., kind K, label "..."`, and `--json` a `source_revision` object (libviprs-cli#193). The descriptor is read through the facade now, so a file whose descriptor does not decode exits 1 and names `source revision`.

### Changed

- The gates behind the git hooks run through `busfactory depot` instead of over ssh on MARS: `tools/gate.sh lint`, `test` and `compile` are one depot run each (rust image, amd64, Rust 1.99.1 installed in the job, one cache key per lane), `clean` drops those caches, and `VIPRS_GATE_HOST`, `VIPRS_GATE_IMAGE`, `VIPRS_GATE_CPUS` and `VIPRS_GATE_MEMORY` are gone. `LIBVIPRS_HOOKS_SKIP_MARS` keeps its meaning (libviprs-cli#135).
- `viprs pvec convert` and `viprs plot --format pvec` call `PvecLayoutSet::keep_rows(false)` (libviprs-cli#210, libviprs#1704 and #1973), so a run over a drawing with many sheets no longer holds every finished sheet's per-entity report rows and diagnostics until the last sheet is done. There is no flag: the report files, `sheets.json` and what the commands print are what they were.
- The core pin moves to libviprs main `2019401a`, the merge of the 0.9.0 cut (libviprs-cli#213), PVec to `=0.2.1` (`pvec-facade`, `pvec-capabilities`, `pvec-container`, `pvec-components`, `pvec-geometry`, and `pvec-interchange`, `pvec-conformance` and `pvec-testkit` at the v0.2.1 commit `59928238`), and acadrust, a dev dependency of the tests, to `acadrust =0.7.0` from the registry, the one the core uses, so the build still has one acadrust. The pin is a commit and not the `v0.9.0` tag name because the tag does not exist yet. A user sees the bump in the bytes of a converted drawing: MTEXT height codes and an ATTRIB drawn from its own geometry (libviprs#1969 to #1972). The dots, white fills and `text_font` stream of a PDF page (libviprs#1957, #1958, #1961) are in the core's `pdf_page_to_pvec`, which no viprs command calls, so `viprs pvec convert page.pdf` writes what it wrote before. No command changes in this step. COVERAGE.md's pins table says what moved, and its stale row that listed `PvecConversion::{images, xref}` as missing is gone (libviprs-cli#182 shipped them).
- The README names the `pdfium-8212` build of libpdfium, the one the core moved to (libviprs#1824), instead of `pdfium-8085`. COVERAGE.md's pins table names libviprs `1771d642` and PVec `=0.2.0`, and says what moved. RELEASING.md and the release workflow's comments name the real default set (`pdfium`, `pvec-raster`, `dwg-acadrust`, `pvec-convert`) with PVec and acadrust from the registry, as it was then. The README's resume paragraph says a dedupe or checksum resume writes `.libviprs-job.refs` and skips finished tiles (libviprs#1892), and COVERAGE.md has a row for each core and PVec item the CLI leaves out on purpose (libviprs-cli#194).
- The core pin moves to libviprs main `33bf4341` (libviprs-cli#206) and acadrust, a dev dependency of the tests, is the git dependency `libviprs/acadrust` at `4b2fea6a`, the same revision the core uses, so the build has one acadrust and not two. The CLI is not published to crates.io and a release builds from git with `--locked`, so this does not block a CLI release. The core is the crate that cannot go to crates.io while acadrust is a git dependency. The pin also brings in libviprs 0.8.0 (libviprs#1951), pricing (libviprs#1952) and libviprs#1953, which changes how DWG and PDF stable keys are made and adds an identity block to the conversion report, which `--identity` picks up, and the `--identity` tests still pass.
- The core pin moved earlier to libviprs main `1771d642` (libviprs-cli#192), later `0193bfc1` (libviprs-cli#204). PVec comes from the registry at `=0.2.0` (`pvec-facade`, `pvec-capabilities`, `pvec-container`, `pvec-components`, `pvec-geometry`), `pvec-interchange`, `pvec-conformance` and `pvec-testkit` stay git dependencies at the tag commit `6a292ee1` since 0.2.0 does not publish them, and a `[patch]` table keeps those from pulling a second copy of the others. acadrust was the registry crate `libviprs-acadrust =0.1.0`, as in the core, until libviprs-cli#206.

### Fixed

- `tests/pdfium_render_lockstep.rs` read the core's `pdfium-render` requirement from a sibling `../libviprs` checkout, which was whatever branch happened to be there and not the rev `Cargo.toml` pins, and it panicked where there was no sibling, as on a depot passenger (libviprs-cli#214). It reads the pinned core's package from `cargo metadata` now, the checkout cargo made for the rev, and two new tests check that this is the pinned rev and that a lockfile whose `pdfium-render` differs from the core's is caught. The check that the core's `rust-version` is not above this crate's moved from `tools/gate.sh` and the `msrv` job into the same test file. `tools/gate.sh`, the CI jobs, the README and RELEASING.md no longer clone or link a sibling core.

### Removed

- The experimental `dwg-acadsharp` feature, `--provider acadsharp`, the ACadSharp-only `--max-input-bytes`, `--max-string-bytes` and `--max-output-bytes` flags and the native lane (`tools/gate.sh native`, the `native` CI job). The core moved that reader to the unpublished `libviprs-dwg-acadsharp` crate (libviprs#1826) and the owner decision of 2026-12-04 is that it is superseded. acadrust stays the default and only reader; `--provider acadrust` still parses.

## [0.7.0] — 2026-12-04

### Added

- `--xrefs DIR`, `--underlays DIR`, `--fonts DIR` and `--images DIR` on `viprs pvec convert` (a DWG) and on `viprs plot --format pvec` (libviprs-cli#182, on the core's `PvecConversion::xrefs`, `underlays`, `fonts` and `images`). A converted drawing now carries the geometry of its xrefs and places its IMAGEs, and the sheet's report notes (`xref-not-found`, `font-substituted`) come out as `note:` lines. `plot` walks each directory as it does for a PDF (the flag, `LIBVIPRS_PLOT_*`, the stored default, none, `--no-defaults`, and its `note: ... directory` lines); `pvec convert` takes the flags alone. They were PDF only before, and `--format pmtiles` still refuses them (exit 2). `--image NAME=FILE` stays PDF only.
- `--hyperlinks` and `--no-hyperlinks` on `viprs pvec convert` (a DWG) and on `viprs plot` for `--format pdf` and `--format pvec` (libviprs-cli#181, on the core's `PvecConversion::hyperlinks`, libviprs#1776, and `PdfPlot::hyperlinks`). A PVEC gets an `entity_link` record (capability 28) for each kept link, and a refused one is the core's `note: hyperlink-refused SCHEME`. With neither flag the CLI does not call the core's setter, so the library's own default decides (on for a PDF and, since libviprs#1788, on for a PVEC too, so `pvec convert` and `plot --format pvec` write the links without `--hyperlinks`, and `--no-hyperlinks` keeps them out); `--hyperlinks` cannot be combined with `--geometry-only` (the links need the component streams), and `--format pmtiles` takes neither (exit 2). `plot --no-hyperlinks` was PDF only before.
- `viprs plot --references` takes `--xrefs DIR` (libviprs-cli#180), walked like a plot walks it (the flag, `LIBVIPRS_PLOT_XREFS`, the stored default, none, with `--no-defaults` and `none`), so an xref the directory holds is listed as found instead of always not found. Underlays are not in the core's reference list, so `--references` leaves them out.
- `viprs pvec convert` and `viprs plot --format pvec` print the core's notes for the drawing (`note: geodata-not-applied <reason>`, and for a paper sheet the notes of its report, such as the refused-hyperlink and proxy-graphics ones) and, when a drawing's GEODATA became the georeference of a model-space artifact (libviprs#1785), a `georeference: EPSG:... (from the drawing's GEODATA)` line, for model space and for each sheet (libviprs-cli#179). A paper sheet says `geodata-not-applied paper-sheet`, and a `--scale` on the line wins over the GEODATA and prints no georeference line.
- The core pin moves to libviprs main `7dad31bd` (libviprs-cli#178), which carries libviprs#1785: a drawing's GEODATA becomes the georeference of a model-space PVEC, and `PvecConversionOutput::notes` says `geodata-not-applied <reason>` when it cannot. No command changes in this step; the notes and the georeference are printed in libviprs-cli#179.
- `viprs plot --fonts DIR` (libviprs-cli#176, on the core's `PdfPlot::fonts` and `PlotDefaultFile::Fonts`, libviprs#1744), walked like `--xrefs`: the flag, `LIBVIPRS_PLOT_FONTS`, the directory stored with `viprs plot-defaults set --fonts DIR`, then none, with `--no-defaults` and `none` as for the others; `plot-defaults show` and `clear` know it. A font the directory lacks is the core's `font-substituted` or `big-font-not-found` note, a font that is there and refused exits 1 with its `plot-file-*` code, and `--references` passes the directory on, so the `font` and `big-font` rows say where each was found. A PDF plot only (exit 2 otherwise).
- `viprs plot --xrefs DIR` and `--underlays DIR` (libviprs-cli#167, on the core's `PdfPlot::xrefs` and `underlays`, libviprs#1741 and #1742, and `PlotDefaultFile::Xrefs` and `Underlays`, libviprs#1774). Each walks the flag, `LIBVIPRS_PLOT_XREFS` / `LIBVIPRS_PLOT_UNDERLAYS`, the directory stored with `viprs plot-defaults set --xrefs|--underlays DIR`, then none, with `--no-defaults` and `none` as for the images; `plot-defaults show` and `clear` know both. A plot notes `xrefs directory: DIR` and where it came from, an xref that is not in the directory is the core's `xref-not-found` note, and a file the core refuses exits 1 with its `plot-file-*` code. A PDF plot only (exit 2 otherwise). The core pin moves to libviprs main (`a79412a0`), which carries libviprs#1781 and the rest of EPIC D's second round (fonts, shapes, the wipeout frame, the PVEC link and background records, acadrust 38082496); `--references` lists the fonts a style table names too now, as `font` and `big-font`, and the `wipeout-as-paper-colour` note is gone from the core.
- `viprs plot --no-hyperlinks`, and `--references` with `--json` (libviprs-cli#173, on the core's `PdfPlot::hyperlinks`, libviprs#1750, and `references()`, libviprs#1746). The hyperlinks of a drawing are `/Link` annotations in a PDF plot by default; `--no-hyperlinks` writes none. `--references` lists every image and xref the drawing names, where the lookup found it and what the loader says, and writes nothing (exit 1 on a refused file, with the core's code). Both are PDF only, exit 2 for `--format pmtiles` or `pvec`. The core's notes for draw order, wipeouts, tables, proxy graphics and refused links are printed as they come.
- `viprs pvec info` reports capability 27 and 28: `Background fills: N` and `Links: N` (one `entity N: URI (description)` line each), and `background_fills` and `links` in the JSON (libviprs-cli#172). `viprs pvec validate` decodes both streams, so one that does not decode is reported as `stream 28 (entity_link) does not decode`; `info` on such a file exits 1 and names the stream.
- The pvec revs move to `544afaf8` (the merge of libviprs/pvec#325) and the core pin to `54788cf5`, libviprs main with the same pvec move (libviprs#1752, D1.3 of EPIC D). It brings capability 27 `background_fill`, capability 28 `entity_link` (format 1.4.0) and the calibration extension of pvec#322. No command changes; the core pin also moves past 100 commits of main, and `tests/pvec_rev_lockstep_150.rs` still holds the two to one pvec. This merges together with libviprs/libviprs#1752 and libviprs/pvec#325.
- `viprs plot --all-layers`, `--ole-previews`, `--images DIR` and a repeatable `--image NAME=FILE` (libviprs-cli#166, on the core's `PdfPlot::all_layers`, `ole_previews` and `PlotImageBudget`, libviprs#1738). The image files go through the core's bounded loader (`plot-file-too-large`, `plot-file-unrecognised`, `plot-file-too-many-pixels`, exit 1), the directory walks the flag, `LIBVIPRS_PLOT_IMAGES`, the stored default (`viprs plot-defaults set --images DIR`, `show`, `clear --images`) and none, `--no-defaults` skips the variable and the stored one, and the plot prints two `note:` lines for it and an `image-not-placed <file>` note for each IMAGE it found no file for. The core pin moves to libviprs main (`9737b0ca`), which carries libviprs#1738.
- The core pin is the libviprs `v0.7.0` tag (`785c8a7b`, the merge of libviprs#1816), so this release builds against the 0.7.0 core. That core carries the `pvec-normalized` gate on `pvec::emf`, so `--no-default-features` builds again, and libviprs#1788, so hyperlinks are on by default for a PVEC. On the way the pin was `2eec3ab7` and then `7dad31bd` (above). The dev-dependency `acadrust` follows the core's revision (`61bfc1c6`), and the pvec revs stay at the core's `544afaf8` (libviprs-cli#164).
- `viprs plot-defaults write|set|show|clear` and the per-file precedence of `viprs plot` (libviprs-cli#162, step 7 of the plan on libviprs#1670): `write DIR [--force]` puts the built-in `.ctb` and `.pc3` out as real files, `set [--ctb F] [--pc3 F]` stores validated copies under the config directory (`LIBVIPRS_CONFIG_DIR`, else XDG, HOME or APPDATA, a relative value ignored; 0700 and 0600, no symlinks), `show [--json]` says which level each file comes from and `clear [--ctb] [--pc3]` removes the stored pair. `viprs plot` walks each file on its own, the flag, then `LIBVIPRS_PLOT_CTB` / `LIBVIPRS_PLOT_PC3`, then the stored default, then the built-in, and gains `--no-defaults` and `--ctb none`. A plot with no table is monochrome at 0.25 mm now (it drew the objects' own colours), and `--pc3` without `--ctb` is no longer a usage error (it was exit 2). It sits behind `pvec-convert`.
- The core pin moves to `dbb4d2bf`, main's tip, as a commit of its own: it carries `cad::plot_defaults`, `default_plot_style()` and `default_pc3()` that `viprs plot-defaults` is built on (libviprs-cli#162). The pvec revs do not move (the core still pins `e1a768ba`). A plot with no table is monochrome at 0.25 mm in the core from this pin on.
- `viprs plot DRAWING OUT [--format pdf|pmtiles|pvec] [--ctb F] [--pc3 F] [--layout NAME]... | --model [--layer-state NAME]` (libviprs-cli#157, CV2.6 of #147, the CLI half of libviprs#1670): a DWG's print layouts, or its model space as a PVEC, through the core's `PdfPlot`, `PmTilesPlot` and `PvecLayoutSet`. `.ctb` and `.pc3` go through the core's loaders (1 MiB, and 8 MiB inflated) and `--pc3` without `--ctb` is exit 2; a layout's own page setup wins over the PC3; an unknown layout or layer state exits 1 and lists what the drawing has; OUT is never an input and nothing is written outside it, atomically; `--progress`, `--deadline SECONDS` and Ctrl-C (exit 130) use the core's observer, deadline and cancel token. PMTiles needs the `pdfium` feature. It sits behind `pvec-convert`.
- The core pin moves to `d1e94342`, main's tip, as a commit of its own: it carries the plot side `viprs plot` is built on (libviprs-cli#157). The pvec revs do not move (the core still pins `e1a768ba`).
- `viprs pvec pick FILE` (`--point X,Y --tolerance T`, `--rect X0,Y0,X1,Y1 [--mode intersects|contains]`, `--nearest X,Y [--tolerance D]`, `--json`), `viprs pvec tessellate FILE` (`--error E`, or `--error-px N --units-per-pixel U`; `--max-segments`, `--json`) and `viprs pvec export FILE OUT --format gml|gpkg|mvt|pmtiles|step [--report PATH]` (libviprs-cli#154, CV2.5 of #147). `pick` and `tessellate` go through the facade's `PickIndex` and `Tessellate` and need no manifest change. `export` goes through `pvec-interchange`, a new optional direct dependency at the facade's rev (`tests/pvec_rev_lockstep_150.rs` covers it) behind the new `pvec-export` feature, which is in `full` and not in `default`: the normal dependency tree grows by that one package. A lossy export says so on stderr, and every report is counted against the drawing. STEP has a public export in PVec, so it is in; PVec's `compare-step` is not. The tests check the GML with an XML parser, the GeoPackage in a real SQLite (`rusqlite` with its bundled SQLite and `roxmltree` are new dev-dependencies), the tile byte by byte and the report against the entity count.
- `viprs pvec convert PAGE.pdf OUT_DIR [--page N]` through the core's `PdfConversion`, with the image limits as flags (`--max-images`, `--max-image-bytes`, `--max-image-stream-bytes`, `--max-image-pixels`, `--max-pixels-per-image`), and for a DWG the rest of `pvec_convert` (libviprs-cli#151, CV2.2 of #147): `--profile`, `--capability-policy` and `--allow-capability`; a scale stated at convert time (`--scale`, `--plan-scale` with `--paper-unit`, `--measured` with `--distance`, `--scale-note`, `--scale-uncertainty`) and a retired georeference sidecar imported with `--georef-sidecar`; the view profile (`--off-layers` and its siblings, `--layer-hidden`, `--layer-visible`); one flag per reader limit; `--leaf-capacity`, `--tier0-max-error`, `--spill-dir` and `--spill-budget`; and `--region-gap`, `--region-corridor-width`, `--region-corridor-aspect`, `--region-max-faces` and `--region-keep-unlabelled`. The new `jbig2` feature forwards the core's JBIG2 decoder for PDF images. It is in neither `default` nor `full`, because the core keeps it out of its own default until its fuzz target has 24 clean hours: a build without it exits 1 and names the feature for a page that needs it. A flag that belongs to the other kind of input is a usage error, and a failed PDF conversion leaves nothing in the output directory.
- `viprs pvec layouts DRAWING [--json]`, `pvec convert --annotations` and `--element-rule KIND:MATCH=CLASS`, and the strokes-only thumbnail, `viprs pvec thumbnail FILE OUT.png [--width N]` and `pvec convert --thumbnail WIDTH` (libviprs-cli#150, CV2.1 of #147). The thumbnail is behind the new `pvec-raster-thumbnail` feature, which is in `full` and not in the default build. The core pin moves to `4b443f2f`, main's tip, as a commit of its own, and COVERAGE.md is re-audited against it: it was 312 commits behind. `tests/pvec_rev_lockstep_150.rs` fails when this crate and the pinned core name different PVec revs.
- `viprs pvec convert` writes the layer, line style and provenance streams by default, so a CLI conversion matches the library's `components(ALL)`; `--geometry-only` drops them and `--regions` adds the room and corridor class stream (libviprs#1608). The `Unitless` refusal now names `--unit`. The core pin moves to `71cbbe0` (provenance per entity, libviprs#1607) and the pvec revs to `e1a768b`, the one that core pins.
- `viprs pvec convert <drawing> <out-dir>` (libviprs#1566, slice C of libviprs#1557): a DWG to one `.pvec` per paper layout through the core's `PvecLayoutSet`, `<stem>.<NN>-<slug>.pvec` with its report and `<stem>.sheets.json` written last; `--layout NAME` (repeatable) for some, `--model` for model space as `<stem>.pvec`, `--stem` and `--unit`. It exits 1 when a sheet failed or none was written, 2 for a usage mistake, 130 on Ctrl-C. It sits behind the new default `pvec-convert` feature. The core pin moves to a commit with `PvecLayoutSet` (libviprs#1564), and the pvec revs move to `07b7a82`, the one that core pins.
- `viprs vector views|build|report --provider acadrust|acadsharp` (libviprs-cli#140): acadrust, the pure Rust reader behind the new default `dwg-acadrust` feature, is now the default DWG reader and needs no native library. ACadSharp (`dwg-acadsharp`, still in `full`) is experimental and has to be asked for. The core pin moves to a commit with the acadrust decoder and `decoder_for` (libviprs#1485, refs libviprs#1488), and the pvec revs move to `afd2fe62`, the one that core pins.
- A native lane for `viprs vector` (`tools/gate.sh native`, also part of the pre-push test half, and a `native` job in `ci.yml`): it fetches the pinned ACadSharp archive, verifies it and runs the `vector_cli` cells with `LIBVIPRS_REQUIRE_ACADSHARP_NATIVE=1`, so the cells that read a real DWG cannot skip green (libviprs-cli#118).
- Tracked git hooks (`tools/hooks`, installed with `tools/install-hooks.sh`) that run CI's lint
  and test jobs on MARS in a throw-away container instead of on the committing machine, fail
  clearly when MARS is unreachable (`VIPRS_GATE_HOST` picks another host, `LIBVIPRS_HOOKS_SKIP_MARS=1` skips loudly), and
  compile instead of run the tests for a tip with a `Red-tests:` trailer, so test-first work needs no `--no-verify` (libviprs-cli#135).

- `viprs pyramid --storage pvec`, `viprs pmtiles to-pvec` and `viprs pvec rasters`
  (libviprs-cli#130, RL1.4 of libviprs#1329): a raster goes into a `.pvec` beside a drawing's
  linework with its tiles untouched and a placement composed from a georeference, an archive's
  tiles pass through byte for byte, and `pvec rasters` lists the placements (`--json`) and
  writes one tile back out. They sit behind the new `pvec-raster` feature, which is on by default
  (libviprs-cli#134, PVec is public); a `--no-default-features` build exits 1 and names it. `pyramid` gains
  `--pvec-into`, `--source-to-geo`, `--pixel-to-source`, `--band`, `--opacity`, `--attribution`
  and `--layer`, and `--affine`, which also stores the full transform in a PMTiles archive.
  The core pin moves to the commit with `PvecSink` and the opacity and layer fields (#1347).

- `viprs pyramid --geo-origin/--geo-scale` now stores the transform in the PMTiles archive
  (`vnd.libviprs.geo_transform`, six coefficients and the pixel origin `corner`) instead of
  only printing the bounds (libviprs#1328, part of EPIC R). Other sinks do not carry it. The
  core pin moves to the commit that adds `PmTilesSinkBuilder::geo_transform`.

- `viprs vector` (libviprs#1035, part of libviprs#1028): `views`, `build`
  (`convert` is an alias), `report`, `info` and `validate`, a thin driver over
  the core's `vector::convert`, so the command line and a Rust caller share one
  engine. `build` writes through a staged file and an atomic rename, takes
  `--view`, `--max-zoom`, `--name`, `--hardened` and `--timeout`, and a run that
  fails, times out (exit 1) or is stopped with Ctrl-C (exit 130) leaves nothing
  at the output. `report` is a build that writes nothing. `info` and `validate`
  read a `.pmtiles` file and work in every build; the three that read a drawing
  need the new `dwg-acadsharp` feature (in `full`) and otherwise exit 1 naming
  it. `--json` on every command prints `{"v": 1, ...}`.

### Changed

- `pvec-raster` is a default feature (libviprs-cli#134), so the `.pvec` raster commands are in a plain
  `cargo install` and in the released tarballs. PVec is public, and its crates are plain git
  dependencies that fetch with no token. The release smoke test now requires `pvec-raster` in
  `viprs features`. The stripped x86_64 release binary is 14.0 MB, against 10.9 MB for
  `--no-default-features` (which leaves out the pdfium binding as well).

- `libviprs` is a git dependency pinned to a core main revision (`b166e1e7`,
  which carries `vector::convert`, the hardening from libviprs#1245 and the JSON
  spelling from libviprs#1293) until the core releases, and `Cargo.lock` moved with it.

## [0.6.1] — 2026-10-09

### Fixed

- `pdf info` and `plan` now size a cropped PDF page the way the render does.
  They used to report the MediaBox while `--render` used the CropBox, so the
  two disagreed on any page with a smaller CropBox (libviprs#1209,
  libviprs-cli#114).

### Changed

- Depends on libviprs 0.6.1, and `Cargo.toml` now asks for `"0.6.1"` rather
  than `"0.6"` so the CropBox fix is guaranteed and not left to the lock.

## [0.6.0] — 2026-10-09

### Added

- Release binaries. A push to the `release` branch now builds `viprs` for
  Linux x64 (`x86_64-unknown-linux-gnu`) and macOS arm64
  (`aarch64-apple-darwin`) with the default features on Rust 1.99.0, and
  publishes a GitHub release with both tarballs and a `SHA256SUMS` file.
  libpdfium is not bundled, the README says where to get it. The sequence is
  in `RELEASING.md` (#110).
- `--page-sizing <exact|legacy-truncated>` on `pyramid` and `plan`. The
  default, `exact`, sizes a PDF page the way libvips does (`rint(pts * dpi / 72)`,
  ties to even), so Letter at 300 dpi is 2550x3300 and A3 is 3508x4961.
  `legacy-truncated` keeps the 0.5.x sizes, which came out 0 to 2 px smaller
  for some pages. This changes the default raster size of `--render` and of
  `plan`/`--match-page-size` on a PDF (libviprs#1199).
- `--page-sizing` also on `pdf extract --dpi` (with or without `--render-budget`),
  and `legacy` as a short spelling of `legacy-truncated`. `plan` on a PDF prints
  a `Page sizing:` line, and `pdf info --dpi N` prints each page's raster size
  under the chosen rule. No size arithmetic is left in the CLI, it all goes
  through the core's `PageSizing` (libviprs-cli#109).
- `pyramid --events` now prints `tile_skipped_on_resume` for each tile a
  `--resume` run found already done, and `retry_attempted` (with the tile and
  its `attempt`, from 1) for each retry `--retries` makes. The core never sent
  either until libviprs#1166, so this needs a core at 27bf4417 or later (#98).
- `viprs info --json`, one JSON object per file in the `{"v": 1, ...}` shape
  `features --json` uses, with the exact decoded size (#82).
- `viprs pyramid --format webp`, which writes lossless WebP tiles (#60).
- `viprs pmtiles pack TREE ARCHIVE`, the inverse of `extract`. The plan comes
  from a manifest or from explicit flags and is never guessed, the effective
  plan is printed before packing, and a pack that finds no tiles exits 1
  instead of writing an empty archive (#59).
- Cargo features `avif`, `svg`, `jxl`, `jp2k`, `pdfium-static`,
  `object-store-sink` and `full`, each forwarding to the core feature of the
  same name, and `viprs features [--json]` to list what a binary was built
  with (#64).
- A `*save` and a `*load` command for every codec libviprs ships, spelled
  the way vips spells them (`jpegsave`, `webpload`, `svgload` and the rest),
  with the codec options the core can honour as flags. Every loader takes
  the five `--max-*` limits and reads stdin for `-` (#65).
- The op commands write `.webp`, `.gif`, `.jxl`, the JPEG 2000 suffixes,
  `.fits`, `.hdr`, `.csv` and `.mat` through the core's own extension table.
  A `.jxl` or `.jp2` save in a build without that feature is refused, naming
  the feature (#65).
- `sobel`, `scharr`, `prewitt`, `canny`, `matrixmultiply`, `remainder` and
  `join` (#67).
- `viprs pdf info|rotation|extract`, `viprs geo pixel-to-geo|geo-to-pixel|tile-center`
  and the `viprs plan` query flags (`--estimate-memory`, `--dzi-manifest`,
  `--properties-sidecar`, `--tile-path`, `--tile-rect`). `pdf info` and
  `pdf extract` open an encrypted file with a password from
  `--password-file PATH` (`-` for stdin), `--password` or
  `VIPRS_PDF_PASSWORD`. `pdf extract` with no render option gives the
  embedded image at its stored size, except for a file that needs a user
  password, whose page is rendered at 72 DPI. `plan --layout` also takes
  `zoomify` and `iiif`; `pyramid --layout` does not. A bad or non-finite
  `--geo-origin`, `--geo-scale`, `--affine` or `--background` is exit 2 (#68).
- `viprs pyramid` pipeline controls: `--pmtiles-layout tile-id|arrival`,
  `--ordered-emission`, `--dedupe-memory-bytes`, `--checkpoint-every`,
  `--checkpoint-root`, `--retries`, `--retry-backoff-ms`, `--fail-fast`,
  `--skip-failed`, `--checksum`, `--manifest-source-hash`, `--region`,
  `--drop-blanks` and `--events none|text|json`. `--retries N` retries and then
  fails; only `--skip-failed` skips a tile, and a run that skipped any exits 1.
  `--drop-blanks` leaves blank tiles out and can't be combined with
  `--skip-blank`, which writes a placeholder instead. Each `--events json` line
  carries `"v":1` and a fixed event name (#66).
- `viprs verify PATH` checks an archive or a tile tree and names every missing
  or damaged tile, up to 50. `--source FILE` re-renders a tree and compares;
  `--centre` and `--drop-blanks` say what a pyramid that does not record it
  was written with (#66, #85).

### Changed

- The `libviprs` dependency is the crates.io release, `libviprs = "0.6"` (it was a
  path dependency), which resolves `pdfium-render` 0.9.4 from the registry. This
  release is 0.6.0, not 0.5.0 (0.5 is skipped to line up with libviprs 0.6.0, and
  the CLI goes from 0.4.0 straight to 0.6.0), and the default PDF raster size
  changes (see `--page-sizing`
  above). `rust-version` is 1.99, which the core needs.
- The minimum supported Rust version goes from 1.97 to 1.99, in step with the
  core (libviprs#1200).
- `--events` names come from the core (`EngineEvent::name`, libviprs#1169)
  instead of the CLI's own table, so `pipeline_complete` goes out under its
  name instead of `unknown`; every other name is unchanged and `"v"` stays 1.
  A unit test ties `"v"` to the core's `EngineEvent::NAMES_VERSION`, so a core
  rename has to be a version bump here too. `--dedupe-memory-bytes` refuses
  below the writer's own `WriterOptions::MIN_DEDUPE_MEMORY_BYTES` (still 520),
  and `verify` finds a tree's manifest through `Manifest::locate`, which looks
  inside the tree before the sibling copy (the sink writes the two
  byte-identical) (#94).
- An SVG without its `.svg` extension is recognised by the core's content
  sniff (`libviprs::looks_like_svg`, libviprs#1170) instead of the CLI's own
  copy of it. The core's rule is stricter: the root element itself has to be
  `svg` (a namespace prefix is fine), so a root like `<svgish>` or an `<svg`
  that only appears inside a comment is no longer sent to the renderer, or
  refused as a missing `svg` feature, and fails as an unrecognised format
  instead. A `.svg` / `.svgz` name still goes straight to the renderer, and
  `.svgz` is still refused (#91).
- `viprs pyramid` reads the input's header before it decodes (libviprs#1173),
  so an out-of-bounds `--region` is refused with exit 2 and a run over
  `--memory-limit` with exit 1 without spending the decode. The messages are
  the same as before. A file the header can't describe on its own (stdin, a
  PDF, a GIF and the formats the core parses itself) is still decoded first
  and checked after. A region outside an image too big to decode (over the
  core's pixel ceiling, say) is now the region's usage error rather than the
  decode's refusal (#93).
- `csvload` and `matrixload` decode through the core's
  `Raster::csv_load_with_limits` / `matrix_load_with_limits` (libviprs#1168),
  which check the grid against `--max-coord`, `--max-pixels` and
  `--max-alloc-bytes` before building it. The CLI used to measure and price
  the grid itself at three copies (csv) or two (matrix); the core builds it
  once, so a grid up to the full `--max-alloc-bytes` now loads where it used
  to be refused. Refusals still name the flag to raise and still exit 1; the
  byte size they report is the one grid (#90).
- The stub store an `s3://` sink writes through under the hidden
  `--object-store-root DIR` is the core's `DirectoryObjectStore` now, with
  the same `DIR/bucket/key` layout and the same tile bytes; the CLI's private
  copy is gone. The core's store is stricter: a bucket name with a backslash
  is refused as a usage mistake (exit 2) like the other bad names, a key
  that crosses a symlink under the root is refused, so the run fails (exit 1)
  rather than write where the link points, and each object is staged through
  a uniquely named `.libviprs-part` file (#87).
- `viprs verify` reads centring and dropped blanks from the manifest or the
  archive metadata, so a pyramid written with `--centre` or `--drop-blanks`
  verifies without repeating the flag. The flags stay as overrides for a
  pyramid written before the core recorded them, and only ever add.
  `--centre --source` and `--drop-blanks --source` are no longer refused: the
  re-render checks a centred tree and one that dropped its blanks, and still
  fails a missing tile whose re-render has content (#85).
- An op command that refuses a value on the command line alone now exits 2,
  the same as clap and the built-ins, with a hint naming the op's `--help`.
  That covers inverted or NaN `clamp` bounds, a `gamma --exponent` out of
  range, vector arguments that don't parse or have the wrong length, a
  negative `extract_area` coordinate, conflicting `thumbnail` flags, an
  unsupported `--crop` or `--mblend`, an output extension nothing writes and
  `-` where a file is needed. A refusal the input decides is still exit 1
  (#78).

- A feature this build left out exits 1 everywhere. `--trace-level`,
  `packfile://` and `s3://` used to exit 2 for it while a missing codec exited
  1. The README's "Exit codes" section now holds the whole contract (#64), and
  says which refusals in the op commands are still a 1 (#79).
- `dECMC` is GOLDEN-ONLY rather than BOUNDED-TOL in `OP_MAP.md`, so its oracle
  class in `viprs __dump-commands --json` changes (#67).
- `viprs pyramid` exits 2, not 1, for a malformed `--geo-origin` or
  `--geo-scale`, and refuses a non-finite one, since it now shares
  `viprs geo`'s parser (#68).
- Every `viprs pyramid` run into an archive, a tile tree or `s3://` goes
  through one driver; only `--packfile` and a fresh `--memory-budget` run
  into a tree keep their own engines. Ctrl-C stops any run, those two
  included, at the next tile with exit 130 instead of dying by the signal,
  and a tile tree it leaves finishes with `--resume` (#66).
- A tile tree run writes its resume checkpoint every 1000 tiles by default
  (#66).
- `--memory-budget` into an archive or `s3://`, or with `--resume` or
  `--verify`, says on stderr that it does not apply. It always ran those on
  the monolithic engine, without saying so (#66).
- `--trace-level` output goes to stderr, so stdout carries only `--events`
  (#66).
- `viprs features --json` prints `{"v":1,"features":[...]}`; the `v` is new
  (#66).
- `s3://` sinks write through a local stub store behind a hidden
  `--object-store-root DIR`, for testing, until the core has a network
  transport. Without the `s3` feature an `s3://` sink exits 1 (#66).

### Fixed

- `verify TREE --source OTHER` names the tile a different source changes
  again, for a tree whose manifest records the source digest
  (`--manifest-source-hash`): the re-render uses the recorded digest, so the
  plan hash matches and the comparison reaches the pixels. Without one it
  says the tree was made from a different source and points at that flag
  (#103).
- `verify TREE --source INPUT` passes a tree written from a file again. Since
  #88 the run folds the input's digest into the plan hash its checkpoint
  records, and the re-render left it out, so every such tree failed with a
  plan-hash mismatch. A source that differs now says the tree was made from a
  different source instead of only pointing at `--centre` (#99).
- `cargo test --features object-store-sink` passes: the cell for the
  missing-feature `s3://` refusal was gated on `s3` alone, so it ran against
  the real sink in that build. It is gated on both features now, and
  `tests/feature_gates.rs` refuses a cell gated on `s3` alone (#95).
- `pyramid --resume` refuses a checkpoint made from a different input file,
  even one with the same size, with the plan-hash mismatch (exit 1) and a
  hint that the input has to match. Every tile-tree run from a file now
  hands the core the BLAKE3 of the file's bytes, which the core folds into
  the plan hash and records as the manifest's `source.bytes_hash` under
  `--manifest-source-hash`; the CLI no longer patches `manifest.json` after
  the run. A tree run reads its input once more to hash it, and a checkpoint
  left by an earlier `viprs` (which carried no digest) can't be resumed by
  this one (#86).
- `pyramid`, `plan` and `test-image` refuse a zero `--tile-size`, `--dpi`,
  `--page`, width or height, an `--overlap` as wide as the tile, a JPEG
  `--quality` outside 1 to 100, and `plan`'s missing `--height` as usage
  mistakes (exit 2) before reading anything. They used to exit 1 after
  decoding the input, and quality 0 or 101 was taken as given (#81).
- A `--geo-origin`, `--geo-scale` or `--affine` with its value left out no
  longer takes the next flag as the value. `pyramid --geo-origin --centre`
  used to exit 0 having applied neither; it now exits 2 naming `--centre`.
  `pyramid` also refuses one of `--geo-origin` / `--geo-scale` without the
  other, which it used to drop without a word (#75).
- A FIFO or `<(...)` input decodes. It used to be opened by the SVG sniff,
  which ate its first 4 KB, and then reopened by a decoder that seeks; it is
  now read once and decoded from its bytes (#64).
- A `.svgz`, or a gzipped document named `.svg`, is refused saying the SVG
  renderer in this build has no gzip support, instead of failing as an XML
  parse error (#64).
- `svgload` gives that same refusal for a gzipped document, by path or on
  stdin. It used to tell a build without `svg` to rebuild with it, and a
  build with it passed on usvg's "enable svgz cargo feature" parse error
  (#74).
