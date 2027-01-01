<p align="center">
  <img src="https://raw.githubusercontent.com/libviprs/libviprs/main/images/libviprs-logo-claws.svg" alt="libviprs" width="200">
</p>

<h1 align="center">libviprs-cli</h1>

<p align="center">
  <img src="https://img.shields.io/badge/rust-1.99%2B-orange?logo=rust" alt="Rust 1.99+">
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT License">
</p>

Command-line interface for [libviprs](https://github.com/libviprs/libviprs), a pure-Rust image pyramiding engine.

## Documentation

Full reference, including a flag-by-flag interactive program generator, lives at <https://libviprs.org/cli/>.

## Installation

### Prebuilt binary

Each [release](https://github.com/libviprs/libviprs-cli/releases) has two tarballs, built with the default features (so `--render` is there, see below), plus a `SHA256SUMS` file:

| Platform | Tarball |
|---|---|
| Linux x64 (glibc) | `libviprs-cli-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz` |
| macOS arm64 | `libviprs-cli-vX.Y.Z-aarch64-apple-darwin.tar.gz` |

Each one unpacks to a directory with the `viprs` binary, this README and the LICENSE. Download the tarball for your machine and `SHA256SUMS` into the same directory, then check it before you unpack anything:

```bash
# Linux
sha256sum --check --ignore-missing SHA256SUMS

# macOS
shasum -a 256 --check --ignore-missing SHA256SUMS

tar xzf libviprs-cli-vX.Y.Z-<target>.tar.gz
./libviprs-cli-vX.Y.Z-<target>/viprs features
```

Everything except `--render` on a vector PDF works with just that binary. For `--render`, put libpdfium next to it. The binary loads libpdfium at runtime and never looks in the current directory (on purpose, a planted library there would otherwise get loaded), so you point it at the folder with `PDFIUM_PATH`, or install the library where the system finds it. The release tarballs do not carry libpdfium. I take it from the [libviprs-dep `pdfium-8212` release](https://github.com/libviprs/libviprs-dep/releases/tag/pdfium-8212), which is the build this version is tested against:

```bash
cd libviprs-cli-vX.Y.Z-<target>

# Linux x64
curl -L https://github.com/libviprs/libviprs-dep/releases/download/pdfium-8212/pdfium-linux-x64.tgz | tar xz
export PDFIUM_PATH="$PWD/pdfium-linux-x64/lib"

# macOS arm64
curl -L https://github.com/libviprs/libviprs-dep/releases/download/pdfium-8212/pdfium-mac-arm64.tgz | tar xz
export PDFIUM_PATH="$PWD/pdfium-mac-arm64/lib"
```

If you downloaded in a browser and macOS refuses to open the binary or the library, `xattr -d com.apple.quarantine` on it clears that (nothing here is signed or notarised). `curl` does not set the flag.

### From source

```bash
cargo install --path .
```

### Cargo features

`viprs` forwards every capability-bearing feature of the core crate under the same name. `pdfium`, `pvec-raster`, `pvec-convert` and `dwg-acadrust` are on by default.

| Feature | What it turns on |
|---|---|
| `pdfium` (default) | `--render` for vector PDFs, and `viprs plot --format pmtiles`, binding `libpdfium.so` at runtime |
| `pdfium-static` | PDFium linked at build time instead; needs a static `libpdfium.a` and `PDFIUM_STATIC_LIB_PATH` |
| `avif` | AVIF decoding |
| `svg` | SVG rasterising: a `.svg` file, or any input whose root element is `svg` (the core sniffs it by content); a gzipped `.svgz` is refused |
| `jxl` | JPEG XL decoding |
| `jp2k` | JPEG 2000 decoding |
| `jbig2` | JBIG2 image streams in a PDF page, for `viprs pvec convert PAGE.pdf`. In neither the default set nor `full`: the core keeps it out of its own default until its fuzz target has 24 clean hours, and `full` is what gets shipped and tested as everything. Without it a page that needs the decoder exits 1 and names the feature |
| `dwg-acadrust` (default) | the default DWG reader behind `viprs vector views`, `build` and `report`: the pure Rust acadrust reader, no native library (see [`viprs vector`](#viprs-vector)) |
| `pvec-raster` (default) | the `.pvec` raster commands, `viprs pyramid --storage pvec`, `viprs pmtiles to-pvec` and `viprs pvec rasters`, and the read side, `viprs pvec info`, `validate`, `text` and `calibrate` (see [`viprs pvec`](#viprs-pvec)) |
| `pvec-convert` (default) | `viprs pvec convert`, a DWG to one `.pvec` per paper layout, and `viprs pvec layouts` (see [`viprs pvec`](#viprs-pvec)), and `viprs plot` and `viprs plot-defaults` (see [`viprs plot`](#viprs-plot) and [`viprs plot-defaults`](#viprs-plot-defaults)); turns `dwg-acadrust` on |
| `pvec-export` | `viprs pvec export`, a `.pvec` as GML, GeoPackage, a vector tile, a PMTiles archive or STEP, with PVec's fidelity report (see [`viprs pvec`](#viprs-pvec)). In `full`, not in the default set; turns `pvec-raster` on |
| `pvec-raster-thumbnail` | `viprs pvec thumbnail` and `viprs pvec convert --thumbnail`, a PNG of a sheet with strokes only (no text, no fills). In `full`, not in the default set; turns `pvec-convert` and `svg` on |
| `object-store-sink` | the `object-store://` sink, which writes the object-store key layout into a directory and uploads nothing |
| `s3` | the same sink under its old name (the core treats `s3` as a deprecated alias for `object-store-sink`); `s3://` still works and prints one deprecation line |
| `packfile` | the `packfile://` tar/zip sink |
| `tracing` | `--trace-level` span output |
| `full` | all of the above except `pdfium-static` and `jbig2` |

```bash
# Everything a runtime-pdfium build can have (the default already has pdfium and pvec-raster)
cargo install --path . --features full

# One extra decoder
cargo install --path . --features avif
```

A format whose feature was left out is refused with exit 1 and a message naming the feature to rebuild with, never a generic "unsupported format". [`viprs features`](#viprs-features) says what a given binary has.

## Exit codes

One contract for every command, built-ins and ops alike:

| Code | Meaning |
|---|---|
| `0` | Success. |
| `1` | Operational failure: an input that cannot be read or decoded, an I/O error, an op that refuses its input (or a value only the input can rule out), a check that found a problem (`verify`, `pmtiles verify`), a pyramid that skipped tiles under `--skip-failed`, or a feature this build left out (the message names the `--features` flag to rebuild with). |
| `2` | Usage mistake: an unknown flag, a missing or conflicting argument (including a required mode flag such as `webpsave`'s `--lossless`), a value clap, a built-in or an op refuses on the command line alone, or a combination of flags that has no meaning. Nothing is written. |
| `130` | Interrupted by Ctrl-C (SIGINT). `pyramid` catches it, stops at the next tile and exits 130 itself, `vector build` and `vector report` do the same (nothing is left at the output), and so does `pvec convert` (the sheets already published stay, and no `sheets.json` is written), and `plot` (the same, and a PDF is never left half written); any other command dies by the signal, which a shell reports as 130 too. |

A missing feature is a 1 rather than a 2 on purpose: the command line was fine, this binary just cannot do it, and rebuilding fixes it where retyping would not.

The op commands (`gamma`, `clamp`, `linear` and the rest of the vips nicknames) draw the line by asking whether the command line alone decides it. A value clap can't parse is a 2, and so is one the op parses and then refuses before the input could matter: `clamp --min 200 --max 50` or a NaN bound, a `gamma --exponent` outside vips's range, a space-separated vector argument that doesn't parse or has the wrong length (`linear`'s `"2 3"`), a negative `extract_area` coordinate, two flags that can't go together (`thumbnail --linear --height`), a value vips takes that viprs never does (`thumbnail --crop attention`, `merge --mblend 5`), an output extension nothing here writes, or `-` where the op needs a real file. Those print a hint pointing at the op's `--help`. A refusal that needs the image, a matrix file or the core op to decide stays a 1, even when it's about something you typed: an `--ink` with the wrong number of values for the image's bands, `add` on two images of different sizes, or an `invertlut --size` the core caps lower than vips does.

## Commands

Each command below links to its section on the CLI docs page. Flag rows link to per-flag anchors with longer descriptions, defaults, and worked examples.

### [`viprs pyramid`](https://libviprs.org/cli/#pyramid)

Generate a tile pyramid from a PDF or image file.

Since 0.4.0 a pyramid goes into **one PMTiles v3 archive** by default, not a directory of millions of loose files. The output argument is optional: with none, the archive takes the input's name.

```bash
# Scanned blueprint PDF → blueprint.pmtiles
viprs pyramid blueprint.pdf

# Name the archive yourself
viprs pyramid blueprint.pdf drawings/plan-01.pmtiles

# The loose {z}/{x}/{y} tree earlier versions wrote
viprs pyramid blueprint.pdf tiles/ --storage directory

# With options
viprs pyramid blueprint.pdf plan.pmtiles \
    --tile-size 512 \
    --overlap 1 \
    --format jpeg \
    --quality 90 \
    --concurrency 8

# Vector PDF (requires libpdfium)
viprs pyramid autocad_export.pdf --render --dpi 300

# With geo-referencing
viprs pyramid site_plan.pdf \
    --geo-origin "-122.4194,37.7749" \
    --geo-scale "0.0001,-0.0001"

# Regular image files
viprs pyramid large_photo.tiff --format png --concurrency 4
```

#### Coming from 0.3.x

`viprs pyramid drawing.tif tiles` used to mean a directory called `tiles`. It now refuses with exit 2 rather than writing an archive called `tiles`, and names the flag that restores the old behaviour. Three combinations are refused the same way, each because it worked before the flip and has no meaning after it:

| What you typed | Why it stops | What to type instead |
|---|---|---|
| a directory-shaped output (existing directory, trailing `/`, or no extension) | the default target is one archive file | `--storage directory`, or name the archive `tiles.pmtiles` |
| `--layout deep-zoom` | PMTiles v3 addresses tiles as slippy `z/x/y`, and a Deep Zoom tier is not a slippy zoom | `--storage directory`, or drop `--layout` |
| `--format raw` | a PMTiles tile is a blob a viewer hands to a decoder, and raw pixels carry neither dimensions nor pixel format | `--format png`, `--format jpeg`, `--format webp`, or `--storage directory` |

`--layout` has no single default any more: an archive gets `xyz`, a directory gets `deep-zoom`.

#### Options

| Flag | Default | Description |
|---|---|---|
| [`--storage`](https://libviprs.org/cli/#flag-storage) | pmtiles | `pmtiles` (one archive) or `directory` (a loose tile tree) |
| [`--tile-size`](https://libviprs.org/cli/#flag-tile-size) | 256 | Tile size in pixels |
| [`--overlap`](https://libviprs.org/cli/#flag-overlap) | 0 | Tile overlap in pixels |
| [`--layout`](https://libviprs.org/cli/#flag-layout) | storage-dependent | `deep-zoom`, `xyz` or `google`; `zoomify` and `iiif` into a directory or an object store only |
| `--iiif-id URL` | | The id the IIIF `info.json` carries (`--layout iiif` only); without it the core writes its placeholder |
| [`--format`](https://libviprs.org/cli/#flag-format) | png | `png`, `jpeg`, `webp` (lossless), or `raw` (`raw` needs `--storage directory`) |
| [`--quality`](https://libviprs.org/cli/#flag-quality) | 85 | JPEG quality (1-100); `webp` is lossless and ignores it |
| [`--dpi`](https://libviprs.org/cli/#flag-dpi) | 150 | PDF rasterization DPI |
| [`--page`](https://libviprs.org/cli/#flag-page) | 1 | PDF page number (1-based) |
| [`--page-sizing`](https://libviprs.org/cli/#flag-page-sizing) | exact | PDF raster size at `--dpi`: `exact` is the libvips size (round to nearest), `legacy-truncated` (or `legacy`) keeps the 0.5.x size, which is 0 to 2 px smaller for some pages. `pyramid`, `plan`, `pdf extract --dpi` and `pdf info --dpi` take it, and `plan` and `pdf info --dpi` print which rule they used |
| [`--concurrency`](https://libviprs.org/cli/#flag-concurrency) | 0 | Worker threads (0 = single-threaded) |
| [`--geo-origin`](https://libviprs.org/cli/#flag-geo-origin) | | Geo origin as `"lon,lat"` |
| [`--geo-scale`](https://libviprs.org/cli/#flag-geo-scale) | | Pixel scale as `"sx,sy"` (degrees/pixel) |
| [`--render`](https://libviprs.org/cli/#flag-render) | off | Use PDFium for vector PDF rendering |
| `--render-stream` | off | With `--render` and a non-zero `--memory-budget`, into a tile tree: render the page through PDFium a strip at a time, so it is never held whole |
| `--min-dpi DPI` | | Same conditions: lower the DPI down to this floor until the render fits the budget (one strip, or the whole page without `--render-stream`); the run says what it settled on |
| `--engine KIND` | picked from the budget flags | `auto`, `monolithic`, `streaming`, `map-reduce` or `map-reduce-hot-cache`. The streaming ones take `--memory-budget` wherever the pyramid goes; `monolithic` with a budget, and `--engine` with `--region`, are refused |
| `--background R,G,B` | 255,255,255 | Fills what the image doesn't cover: the `--centre` border, the padding of a partial edge tile, and a JPEG tile's alpha |

#### Pipeline controls

`--layout` picks the pyramid scheme. It is not `--pmtiles-layout`, which only decides where the tile bytes sit inside an archive.

| Flag | Applies to | Description |
|---|---|---|
| `--pmtiles-layout tile-id\|arrival` | archive | `tile-id` (default) sorts at the end and is always clustered; `arrival` writes every byte once, in the order tiles came |
| `--ordered-emission` | archive | Emit tiles in tile id order, so an `arrival` archive is byte-identical to the `tile-id` one |
| `--dedupe-memory-bytes N` | archive | Writer's duplicate-tile window, about 65 bytes a tile; below 520 is refused, and above a slot for every planned tile it is lowered to that (the run says so) |
| `--resume` / `--checkpoint-every N` / `--checkpoint-root DIR` | tree | Pick up an interrupted run; checkpoint every 1000 tiles by default |
| `--retries N` / `--retry-backoff-ms MS` | all | Retry a failed write up to N times, then fail the run |
| `--retry-multiplier F` / `--no-retry-jitter` | all | Grow each delay by F (at least 1, default 2), and sleep exactly that rather than adding up to half again at random. Both need a retrying policy (`--retries` or `--on-failure retry=...`) |
| `--pmtiles-name` / `--pmtiles-description` / `--pmtiles-attribution` | archive | The TileJSON fields of the archive's metadata, beside the core's own `vnd.libviprs` |
| `--pmtiles-internal-compression gzip\|none` | archive | How the directories and metadata are compressed. The tiles are stored as encoded, so there is no tile compression to pick |
| `--pmtiles-bounds W,S,E,N` / `--pmtiles-centre LON,LAT[,ZOOM]` | archive | The header's advisory bounds and centre, in degrees |
| `--skip-failed` | all | Skip a tile that still fails and carry on; the run then exits 1 at the end, since the output has holes |
| `--fail-fast` | all | Abort on the first failure (the default) |
| `--checksum` / `--manifest-source-hash` | tree | Per-tile checksums (re-hashed before the run succeeds) and the BLAKE3 of the source file's bytes, in `manifest.json` |
| `--region x,y,w,h` | all | Crop, then pyramid. A region outside the image is exit 2, checked against the file's header before anything is decoded |
| `--drop-blanks` | all | Leave blank tiles out altogether (`--skip-blank` writes a placeholder per blank tile instead; the two can't be combined) |
| `--events none\|text\|json` | all | One line per engine event on stdout; each `json` line has `"v":1` and an `"event"` name, the core's own (`EngineEvent::name`) |

`--memory-limit MB` prices the run from the input's header before anything is decoded, so a run that won't fit is refused (exit 1) without spending the decode. A PNG, JPEG, TIFF, `.v`, Netpbm or SVG file is read that way; stdin, a PDF, a GIF and the formats libviprs parses itself are decoded first and checked after, as before.

`--memory-budget` streams a fresh run into a tile tree. Into an archive or an object store, or with `--resume` or `--verify`, the run uses the monolithic engine and says so on stderr, unless `--engine` names one of the streaming engines, which then take the budget wherever the pyramid goes. `--trace-level` output goes to stderr too, so stdout carries nothing but `--events`.

Ctrl-C stops any pyramid run at the next tile and exits 130. A tile tree it leaves behind finishes with the same command plus `--resume`, to exactly the bytes an uninterrupted run writes. The resume checks the input file's BLAKE3 against the one the job started from, so a different image (even one the same size) is refused with exit 1 instead of finishing the tree with tiles from both. A resume with `--dedupe-*` or `--checksum` also writes `.libviprs-job.refs` beside the checkpoint and skips the tiles that were already finished (libviprs#1892).

#### Object store

`--sink object-store://bucket/prefix --object-store-root DIR` writes the object-store key layout into `DIR`: object `KEY` in bucket `B` is the file `DIR/B/KEY`, exactly the tiles a `--storage directory` run of the same plan writes. Nothing is uploaded. viprs has no network client, and that's the core's decision rather than a gap (libviprs#1119), so the next step is your own tool, for example `aws s3 sync DIR/B s3://B` or `rclone copy DIR/B remote:B`. `s3://bucket/prefix` is the old spelling; it still works and prints one deprecation line on stderr, never on stdout.

See the [pyramid command page](https://libviprs.org/cli/#pyramid) for the complete flag list (including `--memory-budget` and other tuning knobs) and an interactive Rust program generator.

### [`viprs info`](https://libviprs.org/cli/#info)

Show information about a PDF or image file.

```bash
$ viprs info blueprint.pdf
PDF: blueprint.pdf
Pages: 1
  Page 1: 3370.0 x 4768.0 pts (has images)

$ viprs info photo.png
Image: photo.png
Dimensions: 4096x3072
Format: Rgb8
Size: 36.0 MB
```

`--fields` lists every header field with its value instead, one `name: value` a line like `vipsheader -a`: the built-in fields first in libvips order, then whatever the loader attached. A binary field shows as `N bytes of binary data`, and a float prints at full precision rather than vips's `%g`. With `--json` they come back as a `fields` object in the same order. A PDF has none, so `--fields` on one is a usage error.

```bash
$ viprs info --fields photo.png
width: 4096
height: 3072
bands: 3
format: uchar
...
```

`--json` prints the same as one JSON object, with the exact decoded size in `bytes`:

```bash
$ viprs info --json photo.png
{"v":1,"kind":"image","path":"photo.png","width":4096,"height":3072,"format":"Rgb8","bytes":37748736}

$ viprs info --json blueprint.pdf
{"v":1,"kind":"pdf","path":"blueprint.pdf","pages":1,"page_sizes":[{"page":1,"width_pts":3370.0,"height_pts":4768.0,"has_images":true}]}
```

### [`viprs plan`](https://libviprs.org/cli/#plan)

Preview the pyramid layout (level count, tile counts, output bytes) without writing tiles. See the [plan command page](https://libviprs.org/cli/#plan) for flags and example output.

`plan` also answers one planner question at a time and prints only the answer, so it can be captured as is:

```bash
viprs plan 5000 --height 3000 --estimate-memory 256              # streaming peak memory in bytes for a 256 row strip
viprs plan 5000 --height 3000 --dzi-manifest=png                 # the .dzi XML (deep-zoom only; a bare --dzi-manifest means png)
viprs plan 5000 --height 3000 --layout zoomify --properties-sidecar png   # ImageProperties.xml (zoomify) or info.json (iiif)
viprs plan 5000 --height 3000 --tile-path 13,3,2 --tile-ext jpg  # where one tile goes, as LEVEL,COL,ROW
viprs plan 5000 --height 3000 --overlap 4 --tile-rect 13,3,2     # x,y,width,height that tile reads from
```

`plan --layout` takes the same five layouts as `pyramid --layout`, so the Zoomify and IIIF sidecar and tile-path questions can be asked before a run. `pyramid` writes `zoomify` and `iiif` into a directory or an object store, never into an archive.

### [`viprs test-image`](https://libviprs.org/cli/#test-image)

Generate synthetic test images (gradients, checkerboards, noise) for benchmarking and fixture creation. See the [test-image command page](https://libviprs.org/cli/#test-image) for flags and example output.

### [`viprs pmtiles`](https://libviprs.org/cli/#pmtiles)

Inspect, read, unpack and pack a PMTiles v3 archive. A container utility rather than a vips operation, so it is a first-class command and is not in `OP_MAP.md`.

```bash
# What is in here
$ viprs pmtiles info plan.pmtiles
Archive: plan.pmtiles
Version: 3
Tile type: png
Tile compression: none
Internal compression: gzip
Clustered: yes
Zoom: 0-10
Addressed tiles: 17
Tile entries: 17
Unique payloads: 17
Root entries: 17
Leaf directories: no
Archive size: 278679 bytes
Bounds: -180.000000,-85.051129,180.000000,85.051129
Center: 0.000000,0.000000 zoom 5
Metadata: {"name":"plan","vnd.libviprs":{ ... }}

# One tile, raw bytes on stdout and nothing else
viprs pmtiles tile plan.pmtiles 10 1 0 > tile.png
viprs pmtiles tile plan.pmtiles 10 1 0 --output tile.png

# Header and directory validation, non-zero exit on corruption
viprs pmtiles verify plan.pmtiles

# Back to a loose {z}/{x}/{y}.png tree
viprs pmtiles extract plan.pmtiles ./tiles

# And a tree into an archive again, with the plan from the run's manifest
viprs pmtiles pack ./tiles plan.pmtiles --manifest ./tiles/manifest.json
viprs pmtiles pack ./tiles plan.pmtiles --width 5000 --height 3000 --tile-size 256
```

`tile` writes the tile and only the tile to stdout; every diagnostic, including the one for a tile that is not in the archive, goes to stderr. An absent tile exits 1 with nothing on stdout, so piping into a decoder cannot pick up a sentence where the bytes should be.

`verify` is deliberately stricter than the reference `go-pmtiles` implementation in one place: it checks every entry's `offset + length` against the section that owns it, which go-pmtiles' own `verify` never does.

`extract` reproduces exactly what `viprs pyramid --storage directory --layout xyz` writes for the same input, so an archive somebody hands you turns into the tree existing tools already serve. Tiles stored under a deduplicating run get written out once per coordinate.

`pack` never guesses the plan. It comes from `--manifest` (or a `manifest.json` inside the tree, which it says it is using), or from `--width`, `--height` and the other plan flags, never a mix of the two. It prints the plan it packs with, exits 1 rather than writing an empty archive when it finds no tiles, and warns about planned tiles the tree lacks and tile-shaped files the plan never visits. A centred tree needs `--centre`, since the manifest doesn't record centring.

`viprs pyramid --format webp` writes lossless WebP tiles, which PMTiles v3 has a tile type for, and `pmtiles info`, `extract` and `pack` handle them like PNG and JPEG.

### `viprs pvec`

`viprs pvec convert` turns a DWG into `.pvec` files, each paper layout printed in monochrome as its own sheet (libviprs#1566):

```bash
viprs pvec convert plan.dwg sheets/                    # every paper layout
viprs pvec convert plan.dwg sheets/ --layout A-101     # only that one (repeatable)
viprs pvec convert plan.dwg out/ --model --unit m      # model space, one plan.pvec
viprs pvec convert plan.dwg sheets/ --annotations      # also text, hatches and solid fills
viprs pvec convert plan.dwg sheets/ --texts             # also the text, and no hatch stream
viprs pvec convert plan.dwg sheets/ --fills             # also the hatches and solid fills, and no text stream
viprs pvec convert plan.dwg sheets/ --hyperlinks        # also the drawing's links as entity_link records (--no-hyperlinks: none)
viprs pvec convert plan.dwg sheets/ --source-revision "rev 12"   # also a source revision record in every file
viprs pvec convert plan.dwg out/ --model --unit m --identity      # stable entity ids: plan.pvec and plan.pvec.idmap
viprs pvec convert plan.dwg next/ --model --unit m --previous out/plan.pvec --previous-id-map out/plan.pvec.idmap   # the next revision
viprs pvec convert plan.dwg out/ --model --unit m --regions \
  --element-rule 'layer:A-WALL*=wall' --element-rule 'block:COLUMN*=column'
viprs pvec layouts plan.dwg                            # the paper layouts, nothing converted
viprs pvec layouts plan.dwg --json
```

`viprs pvec layouts` lists the paper layouts in tab order (the number `convert` gives each file) and says whether each is a sheet or empty, without converting anything, so a caller learns how many pages a drawing has before it converts the first. A layout listed as a sheet can still come out empty when it is converted, if nothing of it survives the print profile (a layer that is off, say); only the conversion knows that. `--json` prints `{"v": 1, "layouts": [{"tab_order", "layout", "sheet", "skip"}]}`. It exits 0 with a drawing that has no paper layout (and says so on stderr), and 1 for a drawing that does not open.

`--annotations` also carries TEXT, MTEXT, ATTDEF, a MULTILEADER's text and a TOLERANCE's frame text into PVec's text stream, and HATCH and SOLID into its hatch stream. They are off by default, and they need the line style stream, so the flag cannot be combined with `--geometry-only`. `--texts` writes only the text stream and `--fills` only the hatch stream, for a smaller file, and both refuse `--geometry-only` the same way; `--texts --fills` is `--annotations` (libviprs-cli#212, on the core's `PvecConversion::texts` and `fills`). `--hyperlinks` writes each entity's hyperlink (`PE_URL`; `http`, `https` and `mailto` only, a refusal is `note: hyperlink-refused SCHEME`) as an `entity_link` record (capability 28) and `--no-hyperlinks` writes none; with neither, the library's default decides (libviprs-cli#181). `viprs plot --format pvec` takes the same two flags. A conversion prints the core's notes for the drawing as `note: ...` on stderr (a paper sheet's, too, with its tab and name in front), and a model-space conversion of a drawing with GEODATA (libviprs#1785) writes the georeference into the artifact and says so, `georeference: EPSG:32610 (from the drawing's GEODATA)`; a drawing the core cannot place is `note: geodata-not-applied <reason>` (`paper-sheet`, `crs-unit-not-metre`, `geographic-coordinates` and the rest) and a `--scale` on the line wins over the GEODATA (libviprs-cli#179). `viprs pvec info` shows the georeference.

`--source-revision LABEL` (libviprs-cli#195, on the core's `PvecConversion::source_revision`, `PvecLayoutSet::source_revision` and `PdfConversion::source_revision`, libviprs#1840) writes a source revision record into every file the run produces: the SHA-256 and the length of the input file it read, the kind of input (1 for a DWG, 3 for a PDF), a hash of the producer parameters and your LABEL, which is free text and may be empty. It works for the sheets, for `--model` and for a PDF page, and `viprs pvec info` shows it back (see below). The sheets of one drawing share the digest, the length, the kind and the label, and each has its own producer parameters. Without the flag no record is written. `viprs plot --format pvec` takes the same flag; `--format pdf` and `--format pmtiles` refuse it with exit 2.

`--identity`, `--previous PARENT.pvec` and `--previous-id-map PARENT.pvec.idmap` (libviprs-cli#196, on the core's `PvecConversion::identity` and `PdfConversion::identity`, libviprs#1870, #1878, #1883, #1894 and #1896) give every entity a stable id that survives the next conversion of the same drawing. `--identity` writes the first revision: the artifact carries an identity section (a lineage, the revision number 0 and a key scheme, DWG handle for a drawing and content for a PDF page) and the id map goes beside it as `<stem>.pvec.idmap`, written with the artifact and its report so a failed run leaves none of the three. The core does not embed the map in the artifact, so keep it with the file. `--previous` and `--previous-id-map` (each needs the other, and either one means `--identity`) name the revision this one follows and the map it was written with: what did not change keeps its id, the lineage carries on and the revision number goes up by one. `viprs pvec convert plan.dwg out/ --model --identity` is the first revision, and the same command with `--previous` the second. They work for `--model`, for a PDF page and for a drawing's paper sheets (libviprs-cli#204, on `PvecLayoutSet::identity`, libviprs#1948): `--identity` writes `<sheet>.pvec.idmap` beside every sheet, and for sheets `--previous` and `--previous-id-map` name directories (usually the same one) that hold the parent sheets and their maps, which are looked up by sheet file name. A sheet that is not in the parent directory starts a lineage of its own, with exit 0. The lookup key is the whole sheet file name, `<stem>.<NN>-<layout>.pvec`: the drawing's file stem (or `--stem`), the sheet number and the layout's name. So converting `plan-r2.dwg` against the sheets of `plan-r1.dwg` matches nothing and every sheet starts a new lineage, and so does a layout that was renamed, inserted or reordered. Give both revisions the same `--stem` to keep the stem stable. A parent sheet that is there without a readable id map is exit 1, not a new lineage. A run that fails leaves no sheet, report or id map it did not already have in the directory, but it cannot put back a file it replaced, so write each revision into a new directory. A parent the core refuses (not a `.pvec`, no identity section, a map that does not match) exits 1 and names the file, and `--spill-dir` with `--spill-budget` gives the same artifact and the same map as without. Since a revision record carries the lineage's seed, `--identity` also writes a source revision record with an empty label unless `--source-revision` gives one. A run with an identity flag also prints what the core's report says carried over (libviprs-cli#209, on `IdentitySummary`, libviprs#1953), one line on stderr for `--model`, for a PDF page and for each paper sheet it wrote: `identity: revision 3, carried 1204, changed 17, retired 4, allocated 9, weak 31` (`weak` counts the ids whose key could not be made stable, such as PDF twins or a drawing entity matched by class and layer). The same numbers are in `<stem>.pvec.report.json`, and a run without an identity flag prints no such line.

`--element-rule KIND:MATCH=CLASS` (repeatable, and only with `--regions`) says which lines are walls and columns for the regions step: `layer:` and `block:` take a glob (`*` and `?`, case ignored), `colour:` an AutoCAD colour index from 1 to 255 and `lineweight:` hundredths of a millimetre, and the class is `wall` or `column`. The rules replace the core's default profile (`A-WALL*`, `S-WALL*`, `A-COL*`, `S-COL*`, `COLUMN*`), so name every one you want; a drawing none of them match falls back to every straight line, and the report says which with `regions.wall_source` (`layers` or `geometry`).

```bash
viprs pvec convert plan.dwg sheets/ --thumbnail 512     # also a PNG beside each sheet
viprs pvec thumbnail sheets/plan.01-A-101.pvec a101.png --width 800
```

`--thumbnail WIDTH` and `viprs pvec thumbnail FILE OUT.png [--width N]` draw the strokes of a sheet black on opaque white, one pixel wide: no text, no fills. The width is 1 to 4096 (512 for `pvec thumbnail` when you give none), and the height follows the sheet's bounds, so a long thin sheet is a long thin picture. `pvec thumbnail` refuses a derived height past 16384 (exit 1, naming `--width`). `convert --thumbnail` cannot check that before it draws, because the core derives the height from the paper it has just read, so it only takes sheets, whose paper bounds the shape: with `--model` it is a usage error (exit 2) that points at `viprs pvec thumbnail`, since one stray far entity would make model space a huge picture. A convert writes `<name>.png` beside each sheet's `.pvec`. Both need the `pvec-raster-thumbnail` feature, which is in `full` and not in the default build: without it they exit 1 and name it, and a zero or too wide width is exit 2 in every build.

A sheet is `<stem>.<NN>-<slug>.pvec` with its `.report.json` beside it, `NN` its position among all the paper layouts and the slug its name made file-safe, and `<stem>.sheets.json` is written last and lists every layout with its file and status. The stem is the drawing's, or `--stem`. A layout with nothing to print is listed and gets no file. The command exits 1 when a sheet failed, when no sheet was written (no paper layout, or only empty ones; model space is `--model`, never a fallback) or when `--layout` names a layout the drawing does not have, 2 for a usage mistake and 130 on Ctrl-C. It needs the `pvec-convert` feature, on by default.

Put a raster (a scan, an aerial, a PDF's page image) into a `.pvec` beside the drawing's linework, and look inside the result. The pixels go in exactly as the encoder wrote them and PVec never decodes one; the placement is a 2x3 affine into the drawing's source space (ADR 0018 in libviprs/pvec). All three commands are in the default build and the released binaries. A `--no-default-features` build leaves them out: they exit 1 and name the `pvec-raster` feature, and a mistake on the command line is still exit 2.

```bash
# A scan into a copy of the drawing, placed from its georeference and the drawing's calibration
viprs pyramid scan.tif sheet.pvec --storage pvec --pvec-into drawing.pvec \
  --geo-origin 2600000,1200000 --geo-scale 0.5,-0.5 --source-to-geo 1,0,2600000,0,1,1200000

# Or give the placement outright, in PVec's order a,b,c,d,tx,ty
viprs pyramid scan.tif sheet.pvec --storage pvec --pvec-into drawing.pvec \
  --pixel-to-source 0.5,0,0,-0.5,0,300 --band 0 --opacity 255 --layer Scan --attribution "Survey office"

# A big scan: keep the encoded tiles in files under an existing directory, so the artifact is never held whole
viprs pyramid scan.tif sheet.pvec --storage pvec --pvec-into drawing.pvec \
  --pixel-to-source 0.5,0,0,-0.5,0,300 --spill-dir /var/tmp/viprs-spill --spill-budget 268435456

# An archive viprs already wrote (--layout google) passes through byte for byte
viprs pmtiles to-pvec scan.pmtiles sheet.pvec --pvec-into drawing.pvec --source-to-geo 1,0,2600000,0,1,1200000

# What is in there, and one tile back out
viprs pvec rasters sheet.pvec
viprs pvec rasters sheet.pvec --json
viprs pvec rasters sheet.pvec --tile 0 2 1 0 tile.png
```

Look inside a `.pvec`, check it, read its text, and give it a scale. These read through PVec's own reader at the revision the core pins, so what they say is what PVec makes of the file. They need `pvec-raster` too, and a build without it exits 1 naming it.

```bash
# Manifest, component streams, layers, text and raster counts, and the scale a reader should use
viprs pvec info plan.pvec
viprs pvec info plan.pvec --json

# PVec's own verdict: structure, limits, every block checksum and the digest; exit 1 naming the rule
# when one fails. A refused raster or calibration (CAL-11 included) is reported and the file passes
viprs pvec validate plan.pvec

# Every text record: entity, x, y, height, rotation, text (tab-separated, or --json)
viprs pvec text plan.pvec
viprs pvec text plan.pvec --faces

# Stable ids (a file made with --identity): entity and id, then what became of ids seen at an older revision
viprs pvec ids plan.pvec
viprs pvec ids plan.pvec --weak
viprs pvec resolve plan.pvec --lineage 0f1e2d3c4b5a69788796a5b4c3d2e1f0 --seen 0 3 4 7

# Set the scale record, rewritten in place (a temporary beside it, renamed over it)
viprs pvec calibrate plan.pvec --scale 0.001 --note "title block"
viprs pvec calibrate plan.pvec --plan-scale 1:100 --paper-unit 0.001
viprs pvec calibrate plan.pvec --measured 0,0,3000,0 --distance 3.0 --uncertainty 0.01
viprs pvec calibrate plan.pvec --remove
```

`info` prints a `Source revision: N bytes, sha256 DIGEST, params DIGEST, kind K, label "..."` line when the file carries a source revision record (kind 1 is a DWG, 3 a PDF), and `--json` a `source_revision` object with `source_digest`, `source_length`, `producer_params`, `source_kind` and `label`. A file with no record prints neither, and one whose descriptor does not decode exits 1 and names `source revision` (libviprs-cli#193).

`info` also says what the file is as a whole (libviprs-cli#197): `Identity: lineage HEX, revision N, parent HEX, next id N, scheme N, weak N` (or `Identity: none`; `weak` is the number of weak ids, libviprs-cli#209), `Artifact digest: HEX` and `Format: MAJOR.MINOR.PATCH`, and `--json` has `identity` (an object with `lineage`, `ordinal`, `parent`, `next_id`, `scheme`, `id_map`, `page_encoding`, `flags` and `weak`, or `null`), `artifact_digest` and `format`. The digest is the one `validate` checks (`validate --json` only says `verified`). `Format` is the container header's version, with the patch always 0 (1.0.0 today), not the 1.6.0 capability format version.

`info` reads the text_font stream (capability 32, libviprs-cli#208, on libviprs#1961 and #1962 and PVec 0.2.1) next to the text stream: `Text faces: N` and `Font runs: M` follow `Text records`, and `--json` has `text_faces`, `text_font_runs` and a `faces` array (`class`, `bold`, `italic`, `narrow`, `weight`, `width` and `name`; the class is `unknown`, `sans`, `serif`, `monospace`, `script`, `symbol` or `stroke`). A file without the stream says 0 and 0. `viprs pvec text FILE --json` gives each record a `face` object, `null` when no run names the record, and `--faces` adds four tab separated columns to the lines (class, flags as a subset of `b`, `i` and `n` or `-`, weight, name; four `-` for a record without a face). Without `--faces` the lines are what they were. `validate` decodes stream 32 and checks its runs against the text stream, and a stream that fails either is reported like the others (`stream 32 (text_font) does not decode`). A conversion with text prints `text faces: N, font runs: M` on stderr after its notes, for a drawing's sheets (with `--annotations`; `plot --format pvec` always) and for `--model`, and prints nothing when the file got no faces. A PDF page prints none: the core's `PdfConversion` writes no text stream today, so its page has no text records to give a face.

`viprs pvec ids FILE [--weak] [--json]` prints each entity with its stable id, `ENTITY<TAB>ID` a line, and nothing for a file with no identity section. `--weak` lists only the entities whose id is weak (libviprs-cli#209, on PVec 0.2.1's `PvecReader::weak_ids`), and `--json` rows have a `weak` boolean next to `entity` and `id`; the plain output stays two columns. `viprs pvec resolve FILE --lineage HEX --seen N ID... [--json]` is what a viewer does with an id it saw at revision N of a lineage: one line per id, `ID<TAB>exact<TAB>ENTITY` (the same entity, unchanged), `changed` (the entity, with new content), `successor` (the new id), `gone` or `unknown` (another lineage, a revision from the future, or a file with no identity). `--lineage` is the 32 hex digits `info` prints, and a malformed one, a `--seen` that is not a number or an id that is not a number is exit 2 (on the facade's `PvecReader::stable_ids` and `resolve`, PVec#393, #450 and #463). With `--identity` and `--previous` on `pvec convert` this is the shell-level check that a revision kept its promise.

`validate` gives the verdict PVec's own `pvec validate` gives, and the tests hold it to that tool's library. A raster whose tiles the reader refuses, a calibration it refuses (the CAL-11 residual check included) and a component stream that does not decode are reported with what refused them, and none of them fails the file, because the geometry does not depend on them; PVec's validator does not read the streams at all. With `--json` it prints its report either way, `"valid": false` with the `rule` and `error` when the file fails, and still exits 1 then.

Ask a `.pvec` what is where, and how finely a curve can be drawn. Both go through PVec's own `PickIndex` and `Tessellate` at the revision the core pins, and the tests hold them to those calls on the same file. They need `pvec-raster`, and every length is in source units.

```sh
viprs pvec pick plan.pvec --point 200,2 --tolerance 3      # the entity within 3 units of the point
viprs pvec pick plan.pvec --nearest 1000,1300              # the nearest entity, wherever it is
viprs pvec pick plan.pvec --nearest 1000,1300 --tolerance 50   # ... but only within 50
viprs pvec pick plan.pvec --rect 0,0,1000,1000 --mode contains --json
viprs pvec tessellate plan.pvec --error 0.5                # every curve to within 0.5 units
viprs pvec tessellate plan.pvec --error-px 0.5 --units-per-pixel 2 --json
```

`pick` takes exactly one of `--point`, `--rect` or `--nearest`. A hit is one tab-separated line, `entity distance param bounds capability` (`param` is the curve parameter of the nearest point, or `-` for an entity held only as a preview), and a query with no hit prints nothing, says `no hit` on stderr and exits 0. `--point` needs `--tolerance`, the pick radius; for `--nearest` it is the largest distance, and without it the nearest entity is found wherever it is. `--rect X0,Y0,X1,Y1` prints one id per line: `--mode intersects` (the default) takes entities whose bounds meet the rectangle, `--mode contains` those inside it. A bare line has no bounds, so the index leaves it out and says so. `--json` prints `{"v": 1, "query", "hit" | "entities", "skipped"}`.

`tessellate` needs a budget, `--error` in source units or `--error-px` with `--units-per-pixel`, and prints one line per entity, `entity vertices screen_error_px world_error`, or with `--json` the same per entity plus the budget and the largest error found. A polyline is its own tessellation. A budget one curve cannot reach in `--max-segments` (65536 by default) segments is exit 1, naming the entity, after every other entity has been reported; a bad number is exit 2.

`calibrate` takes exactly one of `--scale`, `--plan-scale`, `--measured` or `--remove`. A plan scale of `1:100` on a sheet drawn in millimetres (`--paper-unit 0.001`) is 0.1 m per drawing unit, and a measured pair is the distance over the points' length. A georeference the file already carries stays, and `--remove` drops only the scale record. A value that is not a positive finite number, or two `--measured` points that are one point, is a usage error and nothing is touched.

Write a `.pvec` out for other software:

```sh
viprs pvec export plan.pvec plan.gml  --format gml  --tolerance 0.5 --report plan.fidelity.json
viprs pvec export plan.pvec plan.gpkg --format gpkg --tolerance 0.5
viprs pvec export plan.pvec plan.mvt  --format mvt  --tile 3/6/1
viprs pvec export plan.pvec plan.pmtiles --format pmtiles --zooms 0-3
viprs pvec export plan.pvec plan.stp  --format step --report plan.fidelity.md
```

These are PVec's own writers (`pvec-interchange`), behind the `pvec-export` feature, which is in `full` and not in the default build: without it the command exits 1 and names the feature, and a usage mistake is still exit 2. Every export comes with the fidelity report of what was done to each entity (exact, exact under another parametrisation, an equivalent compound, a bounded approximation with its measured error, or left out). `--report PATH` writes it, as Markdown when the name ends in `.md` and JSON otherwise, and a lossy export says so on stderr whether or not you ask. The report is counted against the drawing, so an entity a writer dropped without a record is a failed export, not a quiet one.

`gml` and `gpkg` need `--tolerance`, the most a curve written as line segments may deviate, in the output's units. `gml` takes `--srs NAME` (written as `srsName`, never looked up; the default `urn:pvec:local` is the drawing's own units) and, like `step`, `--affine A,B,C,D,TX,TY` to map the coordinates. `mvt` and `pmtiles` are display only: the drawing's declared bounds are fitted into a square map with their top-left at the map's top-left, so tile `0/0/0` is the whole drawing, and every entity goes to one layer, `entities`. `mvt` writes the one tile `--tile Z/X/Y` names (`0/0/0` by default) and `pmtiles` every tile of `--zooms MIN-MAX` (at most 6, `0-0` by default); `--error-px` is their chord budget in pixels of a 256 pixel tile. STEP takes exact curves only, and a raster in the drawing is listed in the report as left out. No clock is read, so the same file and flags give the same bytes, and the output is written beside itself and renamed over, so a failed export leaves no file. `OUT` may not be the input.

`--pvec-into` is required: a `.pvec` needs at least one entity (WRT-01), and scan-only sheets stay out of v1 (ADR 0018). The output is a copy of the drawing with the raster added, so it may name the drawing itself to replace it. A drawing that declares capabilities or styles entities is refused, because adding a raster cannot carry those over yet.

Under `--storage pvec` the grid is the un-centred Google grid and nothing else: `--tile-size` has to be 256, 512 or 1024, `--centre`, `--overlap`, `--layout` other than `google`, `--format raw` and the placeholder blank flags (`--skip-blank`, `--blank-tolerance`) are usage errors. `--drop-blanks` leaves a blank tile out as a not-stored tile. The placement is either `--pixel-to-source`, or the raster's own transform (`--geo-origin`/`--geo-scale`, or `--affine a,b,c,d,e,f`, the same flag `viprs geo` takes) composed with the drawing's calibration `--source-to-geo a,b,c,d,e,f`. No CRS is stored or checked: you assert that the raster and the calibration share one.

`--spill-dir DIR` and `--spill-budget BYTES` (libviprs-cli#198, on `PvecWriter::with_spill`; libviprs#1867 and #1889) put the writer's encoded tiles in files under DIR and keep its memory inside the budget, so a large scan no longer sits in memory until the end (an A0 scan was 560 MiB in all with a plain writer and a flat 65 MiB at the finish with a spilling one). They go together, take a directory that already exists (a missing one exits 1 and names it), apply to `--storage pvec` only (exit 2 otherwise), and the artifact is the same bytes as without them. DIR is left empty when the run ends, whether it worked or not. Unlike `viprs pvec convert --spill-dir`, which creates a missing directory, this one has to exist already: a missing directory or a file is exit 1, naming it. `pmtiles to-pvec` builds its artifact in one piece and takes neither.

`to-pvec` reads the georeference the archive stores since libviprs#1328, never re-encodes a tile, and refuses an archive that is not a Google, un-centred, overlap-free pyramid of 256, 512 or 1024 pixel PNG, JPEG or WebP tiles with a recorded source size. An archive that stores no georeference needs `--pixel-to-source`.

`rasters --json` prints `{"v": 1, "rasters": [...], "skipped": [...]}`; a skipped raster carries the `RASTER-NN` rule that refused it. `--tile ID LEVEL COL ROW OUT` writes the stored bytes of one tile (`-` for stdout) and nothing else.

### `viprs plot`

`viprs plot` plots a DWG the way a plotter does, with a plot style table and a plotter config (libviprs-cli#157, the CLI half of libviprs#1670):

```bash
viprs plot plan.dwg plan.pdf                                 # every print layout, one PDF page each
viprs plot plan.dwg plan.pdf --ctb mono.ctb --pc3 pdf.pc3    # with a plot style table and a plotter
viprs plot plan.dwg plan.pdf --pc3 pdf.pc3                   # a plotter alone: the table is the built-in monochrome one
viprs plot plan.dwg plan.pdf --ctb none                      # the objects' own colours and widths
viprs plot plan.dwg plan.pdf --no-defaults                   # flags only: no variable, no stored default
viprs plot plan.dwg plan.pdf --layout A-101 --layout A-102   # only those (repeatable), in tab order
viprs plot plan.dwg plan.pdf --ole-previews --all-layers --images art/   # tables from their previews, every layer on, the logo from art/
viprs plot plan.dwg plan.pdf --no-hyperlinks                 # no /Link annotations (a drawing's hyperlinks are links by default)
viprs plot plan.dwg plan.pdf --references --images art/ --xrefs xrefs/      # list the images and xrefs the drawing names, write nothing (--json for a document)
viprs plot plan.dwg plan.pdf --xrefs refs/ --underlays pdfs/ --fonts fonts/   # xrefs, PDF underlays and fonts looked up by file name in those directories
viprs plot plan.dwg tiles/ --format pmtiles --dpi 200        # one PMTiles archive per layout (needs pdfium)
viprs plot plan.dwg sheets/ --format pvec --ctb mono.ctb     # one .pvec per layout
viprs plot plan.dwg sheets/ --format pvec --source-revision "rev 12"   # each .pvec carries a source revision record
viprs plot plan.dwg out/ --format pvec --model --unit m --layer-state Review   # model space
viprs plot plan.dwg plan.pdf --progress --deadline 600
```

OUT is the PDF itself for `--format pdf`, which is what an OUT ending in `.pdf` means when no `--format` is given, and a directory (created when it does not exist) for `pmtiles` and `pvec`, where each sheet is `<stem>.<NN>-<slug>.<ext>` and `<stem>.sheets.json` is written last. Nothing is written outside OUT, a `--stem` is a plain file name, OUT can never be the drawing, the CTB or the PC3 (exit 2), and every write goes to a name of its own and is renamed into place, so a plot that fails leaves what was at OUT as it was.

`--ctb` and `--pc3` go through the core's loaders and never get read any other way: a file over 1 MiB, or a CTB that inflates past 8 MiB, is refused with exit 1 and the core's code (`plot-file-too-large`, `plot-file-inflated-too-large`, `plot-file-unrecognised`). `--pc3` without `--ctb` is a plot like any other, since each file has its own default (libviprs-cli#162). A layout's own page setup wins over the PC3, which only fills what the layout leaves empty (paper, printable area).

Each of the two files walks its own precedence: the flag (`--ctb`, `--pc3`), then the variable (`LIBVIPRS_PLOT_CTB`, `LIBVIPRS_PLOT_PC3`, a path), then the pair stored with [`viprs plot-defaults set`](#viprs-plot-defaults), then the built-in one. With none of them a plot is monochrome: every stroke, text and fill black at 0.25 mm (the built-in table, which the core applies itself and notes as `plot-style-default-monochrome`, and which a `--format pvec` plot is handed too), on the built-in PDF device. `--ctb none` is the table's way out of that: the objects' own colours and widths, whatever else is set (a file really named `none` is `./none`). `--no-defaults` skips the variables and the stored pair and never a flag. Two `note:` lines on stderr say which table and which plotter config were used and where each came from. A variable that names a file that is not there, or a stored file that no longer loads (`plot-default-unreadable`), exits 1 and nothing is written, rather than falling back to the next level without saying.

`--references` (and its `--json`) and `--all-layers` are for a PDF plot only, and `--ole-previews`, `--image NAME=FILE`, `--no-hyperlinks`, `--hyperlinks` and `--images DIR` also for `--format pvec` (a plot that does not take one refuses it with exit 2, naming `--format pdf` or `--format pdf or pvec`; libviprs-cli#166 and #221, on the core's `PdfPlot` and `PvecConversion::ole_previews`, libviprs#1738). A `--format pvec` plot with `--ole-previews` draws the tables and with `--image` stages the same images directory a PDF plot does, so the `.pvec` of a sheet matches the PDF of the same command. `--ole-previews` draws each OLE2FRAME, an embedded spreadsheet table say, from the preview picture the drawing caches for it. `--all-layers` plots with every layer on, thawed and printing: the off, frozen and no-plot flags and the freezes of the viewports are ignored, and every layer of the table is forced visible, xref layers (`xref|LAYER`) included. A DWG IMAGE carries a path of its own, of which only the file name counts: `--images DIR` looks that name up in DIR with ASCII case ignored, and `--image NAME=FILE` (repeatable) gives one file for one name and wins over a file of that name in DIR. Like `--ctb` and `--pc3` they go through the core's loader and never get read any other way: an image file is held to 64 MiB, a known format and 64 Mi pixels read from its header, and a run to 256 MiB and 256 Mi pixels together, and a refusal exits 1 with the core's code (`plot-file-too-large`, `plot-file-unrecognised`, `plot-file-too-many-pixels`) and writes nothing. The directory walks the same levels as the other two: `--images`, then `LIBVIPRS_PLOT_IMAGES` (a directory), then the one stored with `viprs plot-defaults set --images DIR`, then none; `--no-defaults` skips the variable and the stored one. Two more `note:` lines say which images directory was used and where it came from, and each IMAGE the drawing wants that no file was found for is named in a plot note, `note: image-not-placed Logo.PNG`, so you know which file to supply (with no directory at all that is every IMAGE). Every image file in a directory (by extension: png, jpg, jpeg, bmp, gif, tif, tiff, webp) is checked, used or not.

A plot draws in the drawing's own draw order, paints a WIPEOUT in the paper colour, draws an ACAD_TABLE from its saved block and a custom object from its proxy graphics, and writes a drawing's hyperlinks as `/Link` annotations (only `http`, `https` and `mailto` ones; `--no-hyperlinks` writes none, `--hyperlinks` says so explicitly, and a `--format pvec` plot takes both for its `entity_link` records, libviprs-cli#181). None of the first four has a switch; what the core says about each (`table-block-missing`, `proxy-graphics-box-only CLASS`, `hyperlink-refused SCHEME` and the rest) comes out on stderr as `note: ...`, in the core's words. `--references` lists every file the drawing names with its stored path, where it was found under `--images` or `--xrefs` (`found: PATH`, `not found`, or `refused (CODE): why`, which is exit 1) and prints the notes the plot would carry; `--json` gives `{"v": 1, "kind": "plot-references", "files": [...], "notes": [...]}`. Libviprs-cli#173, on libviprs#1746 and #1750.

`--xrefs DIR`, `--underlays DIR` and `--fonts DIR` are for a PDF plot too (and, with `--images`, for `--format pvec`, libviprs-cli#182, which also takes them on `viprs pvec convert` as flags alone; exit 2 for pmtiles; libviprs-cli#167, on the core's `PdfPlot::xrefs` and `underlays`, libviprs#1741 and #1742). Each names the directory a drawing's xrefs, or its PDF underlays, are looked up in, by the file name of the path the drawing stores (the directory part is never followed). An xref that is not in the directory is a plot note, `note: xref-not-found` with its stored path, and an underlay with no file is a note; a file that is there and refused by the core's bounded loader (too big, a symlink out of the directory, an unreadable drawing) exits 1 with its `plot-file-*` code and writes nothing. Each walks its own precedence like `--images`: the flag, then `LIBVIPRS_PLOT_XREFS` / `LIBVIPRS_PLOT_UNDERLAYS` (a directory), then the directory stored with `viprs plot-defaults set --xrefs DIR` / `--underlays DIR`, then none. `--no-defaults` skips the last two and `--xrefs none` (or `--underlays none`) is none for one run whatever is stored. A directory a level names that is not there exits 1 and the walk does not go on. A plot prints `note: xrefs directory: DIR` and `note: xrefs from: --xrefs DIR` (the same two for `underlays`), `none` when there is no directory. `--fonts DIR` (libviprs-cli#176, on the core's `PdfPlot::fonts` and `PlotDefaultFile::Fonts`, libviprs#1744) walks the same way (`LIBVIPRS_PLOT_FONTS`, `viprs plot-defaults set --fonts DIR`, `--fonts none`) and names the directory the fonts a drawing's text styles name (SHX, big fonts, TrueType) are looked up in, by file name. A font that is not in the directory is a plot note (`note: font-substituted gone.shx`, or `note: big-font-not-found bigf.shx`) and the text is set in the built-in face; a font that is there and refused (too big, not a font, a symlink out of the directory) exits 1 with its `plot-file-*` code and writes nothing. `--references` lists the fonts and big fonts a style table names (`font`, `big-font`) and, with `--fonts`, where each was found, and with `--xrefs` (walked as above, libviprs-cli#180) where each xref was found; underlays are not in its list.

`--layer-state NAME` applies a layer state the drawing stores, under its mask, with the name matched with ASCII case ignored. A name the drawing does not store exits 1 and lists the ones it does, before anything is written. With `--model` and no state, the layer table as the drawing saved it decides what is drawn. The core plots model space as a PVEC only, so `--model` needs `--format pvec` (exit 1 otherwise, naming it); PDF and PMTiles are paper layouts. A PMTiles archive is the plotted page rendered at `--dpi` (36 to 600, 300 by default) and cut into tiles, strokes only for now, and it needs the `pdfium` feature (exit 1, naming it, without).

`--manifest` lists the drawing without plotting it and writes nothing, so `viprs plot plan.dwg --manifest` takes no OUT: the layers (on, frozen, locked, plots, and how many entities each holds in model space, in paper space and as text), the paper layouts with their viewports, and the saved layer states. `--json` prints one document, `{"v": 1, "kind": "cad-manifest", "layers", "layouts", "layerStates", ...}`, in the core's camelCase names. A viewport is named `LAYOUT/ID`, as the listing shows it. `--choices FILE.json` applies a `CadChoices` document (`schema` 1, a `mode` of `model` with `--model` and `layouts` without, per-layer overrides in `layers`, per-viewport overrides in `viewports` as `{"A-101/2": {"A-WALL": "hidden"}}`, the `text` switches, a `layerState`) through the core's `apply_choices`; the file is at most 1 MiB, a layer or viewport the drawing does not have exits 1 before anything is written, and it cannot be combined with `--layer-state`. `viprs pvec convert` takes both flags too (`--choices` replaces `--layer-hidden` and `--layer-visible`, and cannot be combined with them). The `unit` of a choices file is not read, `--unit` is. A PDF input refuses both (exit 2), and `viprs pdf layers` is the PDF's own. Libviprs-cli#211, on `cad_manifest` and `apply_choices`.

`--progress` prints `[2/64] A-101 started` and `[2/64] A-101 written` lines on stderr, and `--deadline SECONDS` stops the plot at the next check with exit 1 and the code `DEADLINE`. Ctrl-C stops it through the core's cancel token: exit 130, no PDF and no scratch directory left (a PVEC set keeps the sheets it had already published and writes no index). Exit codes are the usual ones: 1 for a failed sheet, a refused plot file, an unknown layout or layer state, a limit or the deadline, or a missing feature; 2 for a usage mistake. It needs the `pvec-convert` feature, on by default.

### `viprs plot-defaults`

`viprs plot-defaults` keeps the default plot style table (a `.ctb`), plotter config (a `.pc3`), and the images, xrefs, underlays and fonts directories that `viprs plot` uses when it is given none (libviprs-cli#162, step 7 of the plan on libviprs#1670, on the core's `cad::plot_defaults`):

```bash
viprs plot-defaults write ./defaults                          # libviprs-monochrome.ctb and libviprs-pdf.pc3, as real files
viprs plot-defaults set --ctb office.ctb --pc3 office.pc3     # store copies; later plots use them
viprs plot-defaults set --images art/                         # store the images directory (its absolute path)
viprs plot-defaults set --xrefs refs/ --underlays pdfs/       # store the xrefs and underlays directories too
viprs plot-defaults set --fonts fonts/                        # and the fonts directory (clear --fonts removes it)
viprs plot-defaults show                                      # the directory, and where each file comes from
viprs plot-defaults show --json --no-defaults --ctb none      # what a plot with those flags would walk to
viprs plot-defaults clear --ctb                               # remove the stored table (every default without a flag)
```

`write` puts the two built-in files in the directory (created when it does not exist). It keeps a file that is already there unless `--force`, never writes through a symlink, and writes each file to a name of its own and renames it into place. `set` reads each file through the core's loaders (1 MiB, 8 MiB inflated) and stores nothing unless both pass the checks a plot makes: an STB applies nothing and a PC3 with no readable device facts has nothing to give, so both are refused, with the core's codes. The copies keep their bytes under fixed names, `plot/default.ctb` and `plot/default.pc3`, in a directory that is 0700 and files that are 0600 on unix, and your own file names are never used. The two files are the whole state, so you can also drop them in by hand. `set --images DIR` checks every image file in DIR the way a plot loads it and stores the directory's absolute path as `plot/images.dir` (the images themselves are not copied), and `show` and `clear --images` handle it like the others; `show --json` gains `"images": {"source", "path"}`. `show` loads each file the way a plot does, and `--json` prints `{"config_dir", "ctb": {"source", "path"}, "pc3": {...}}` where the source is `flag`, `env`, `stored`, `built-in` or `none`. `clear` removes what was stored and nothing else, and says so when there was nothing.

The config directory is `LIBVIPRS_CONFIG_DIR` itself when it is an absolute path, else `$XDG_CONFIG_HOME/libviprs` or `~/.config/libviprs` (Linux and anything else), `~/Library/Application Support/libviprs` (macOS) or `%APPDATA%\libviprs` (Windows). A relative value is ignored, and with no absolute one `set` and `clear` exit 1 and name `LIBVIPRS_CONFIG_DIR`. Nothing creates the directory but `set`: a plot only reads it, and a stored file that no longer loads, or a symlink where one belongs, is an error (`plot-default-unreadable`, `plot-default-unsafe`), never a quiet fall back to the built-in. Exit codes: 0, 1 for a refused file, a missing file named by a variable or an unusable directory, 2 for a usage mistake (`set` with no file). It needs the `pvec-convert` feature, on by default.

### `viprs features`

Print the cargo features this binary was built with, one per line, in alphabetical order. `--json` prints `{"v":1,"features":[...]}` instead, where `v` is the shape's version. It always exits 0, and a `--no-default-features` build prints nothing.

```bash
$ viprs features
pdfium

$ viprs features --json
{"v":1,"features":["pdfium"]}
```

### Loading and saving every codec

Every codec libviprs ships has a `*save` and a `*load` command, spelled the way vips spells it, so `vips jpegsave in.png out.jpg --Q 90` becomes `viprs jpegsave in.png out.jpg --Q 90`.

| save | options | load | options |
|---|---|---|---|
| `jpegsave` | `--Q`, `--subsample-mode auto\|on\|off` | `jpegload` | `--shrink 1\|2\|4\|8` |
| `pngsave` | `--compression 0-9`, `--interlace`, `--palette`, `--bitdepth` (2 and 4 with `--palette`; 1 without it writes a bilevel PNG from a one-band image) | `pngload` | |
| `tiffsave` | `--compression none\|lzw\|deflate` | `tiffload` | `--page`, `--max-pages` |
| `webpsave` | `--lossless` (required), `--keep none\|all` | `webpload` | `--page`, `--n` |
| `gifsave` | `--dither`, `--bitdepth`, `--interlace` | `gifload` | `--page`, `--n`, `--max-pages` |
| `jxlsave` | `--lossless` (required) | `jxlload` | `--page`, `--n` |
| `jp2ksave` | `--lossless` (or the hidden `--ratio N`), `--tile-width`, `--tile-height` | `jp2kload` | |
| `fitssave` | | `fitsload` | |
| `radsave` | (the hidden `--exposure`, `--aspect`) | `radload` | |
| `uhdrsave` | `--Q`, `--gainmap-scale-factor` | `uhdrload` | |
| `csvsave` | | `csvload` | |
| `matrixsave` | | `matrixload` | |
| `ppmsave` | | `ppmload` | |

Plus `heifload` (AVIF only), `svgload` (`--dpi`, `--scale`, `--unlimited`), `openexrload`, `niftiload`, `analyzeload` and `matload`. JPEG XL, JPEG 2000, AVIF and SVG need their cargo feature; without it the command refuses and names the feature to rebuild with.

Every loader takes the five `--max-*` decode limits, and `-` reads the image from stdin (except `analyzeload`, whose image is a file pair). `csvload` and `matrixload` hand the limits to the core, which sizes the grid from the text and checks it before building anything, so a ragged CSV is priced at its padded width and refused with exit 1 when it doesn't fit. vips defaults to lossy for `webpsave`, `jxlsave` and `jp2ksave`, and the core has no encoder for vips's lossy modes, so all three insist on `--lossless` rather than quietly writing something other than what the vips spelling asks for. `webpsave` and `jxlsave` only ever write lossless. `jp2ksave` can also write lossy with `--ratio N` in place of `--lossless`: the core encoder's target compression ratio (20 is about twenty times smaller than the raw samples), which is not vips's `Q` and so has its own name. `--ratio`, and `radsave --exposure` and `--aspect` (vips only takes those from the image's fields), are viprs extensions: they work, and like `copy --orientation` they are hidden from `--help` and `__dump-commands`, because CLI_CONTRACT.md keeps flags vips does not have off that surface. `OP_MAP.md` records each one. `webpsave --keep all` carries the source's ICC profile, EXIF and XMP into the file; the default `none` strips them, which is what viprs has always written (vips defaults to `all`). The core writes all three or none, so vips's per-chunk `--keep` values are refused. `--keep` is vips's own flag, so it stays in `--help`.

The op commands also pick the encoder from the output extension, so `viprs copy in.png out.webp` works for `.webp`, `.gif`, `.jxl`, `.jp2`, `.fits`, `.hdr`, `.csv` and `.mat` as well as `.png`, `.tif`, `.ppm` and `.v`. `.jpg` is the exception: it stays banned there, because those commands are the ones the vips differential suite compares, and `jpegsave` is the way to write one.

Some things vips has are not here because the library itself refuses them: JPEG restart markers, tiled, BigTIFF and multi-page TIFF writing, and HEIF/HEIC, OpenSlide, ImageMagick and `dzsave`. `OP_MAP.md` says why for each.

### `viprs pdf`

`viprs pdf info FILE` lists pages and sizes, `viprs pdf rotation FILE --page N` prints a page's `/Rotate`, and `viprs pdf extract FILE OUT` writes one page as an image. `--dpi`, `--background R,G,B[,A]` (each channel 0 to 255) and `--render-budget PIXELS` render through PDFium, so they need a default-features build and a libpdfium (see below).

`viprs pdf layers FILE [--json]` lists the optional content groups of a PDF (name, on, hidden in view, hidden in print), the radio groups and the configuration names, and writes nothing. `viprs pdf layers FILE OUT --hide NAME --show NAME --mode print` writes a copy with those choices as its default configuration (the input followed by an incremental update, so everything else is byte for byte what it was). Both flags repeat, a name two groups share takes both, `--show` wins over `--mode` (`view`, the default, or `print`), and a name the file does not have exits 1 and lists the ones it does. An encrypted file exits 1, whatever its password, and nothing is written. `viprs pvec convert OUT DIR --page N` and `viprs pyramid --render` then see the choice. `--json` prints `{"v": 1, "kind": "pdf-layers", "pages", "layers", "ocmds", "rbGroups", "configs"}` with the core's camelCase names. It is in builds with `pvec-convert` (the default). Libviprs-cli#211, on `libviprs::pvec::pdf_layers`.

With no render option, `extract` pulls the page's largest embedded image at its stored size. Encryption changes that only when the file needs a password to open:

- An unencrypted file, or one with only an owner password (it opens without one and the owner password just restricts printing or copying), gives the embedded image at its stored size. For an owner-only file under AES-256 that takes PDFium, which decodes the image to 8 bits per sample.
- A file that needs a user password is opened with it and the page is **rendered** at 72 DPI (one pixel per point, so an A4 page comes out 595x841), because its streams can't be read without decrypting. A 300 DPI scan comes back at 72 DPI on this route.

A file that needs a password and gets none exits 1 saying a password is needed, and a wrong one exits 1 saying "wrong password". Both messages come from the library's typed errors, never echo the password, and a build without PDFium gets the library's own "not available in this build" instead. A password can't be combined with a render option, because the render path takes none.

The password comes from, in order:

1. `--password-file PATH`, or `--password-file -` to read it from stdin. One trailing newline is dropped.
2. `--password TEXT`. Anything on the command line shows up in `ps` and `/proc` for every user of the machine and stays in shell history, so prefer the other two outside a throwaway shell.
3. The `VIPRS_PDF_PASSWORD` environment variable, used when neither flag is given (an empty value counts as unset).

`--password` and `--password-file` can't both be given (exit 2).

### `viprs geo`

`viprs geo pixel-to-geo X Y`, `geo-to-pixel X Y` and `tile-center COL ROW --tile-size N` map points through a transform given as `--geo-origin X,Y --geo-scale X,Y` (the same pair `viprs pyramid` takes, through the same parser) or as the six affine coefficients `--affine a,b,c,d,e,f`. Each prints `x,y`; `geo-to-pixel` exits 1 for a transform that cannot be inverted. A value that isn't a finite number (NaN, `inf`, or something like `1e400` that overflows) is a usage error, exit 2, on `geo` and `pyramid` alike. So is a value that starts with `--`, which is a forgotten value swallowing the next flag (a negative number like `-122.4,37.7` is fine, spaced or joined with `=`), and on `pyramid` either of `--geo-origin` / `--geo-scale` without the other.

### `viprs verify`

Check a finished pyramid and name any tile that is missing or damaged. Exit 0 with a summary, or exit 1 with one line per bad tile.

```bash
# An archive: plan, structure, every tile present and decoded
viprs verify blueprint.pmtiles

# A tree written with --checksum: every tile against its recorded checksum
viprs verify tiles/

# Re-render from the input and compare (byte for byte for --format raw trees)
viprs verify tiles/ --source blueprint.png
```

The manifest and the archive metadata record whether a pyramid was written with `--centre` or `--drop-blanks`, and `verify` checks it against that plan, so neither needs repeating. A pyramid written before they recorded it reads as neither, so for one of those pass the same flag to `verify`: without it a centred pyramid gets checked against the uncentred grid, and every dropped blank shows up as a missing tile (the message says so). The flags only add; they can't make a pyramid that records centring or dropped blanks read as one that didn't. `--source` re-renders a centred tree and one that dropped its blanks as well as a plain one: an absent tile passes when its re-render is blank, and a missing tile with content still fails. A source that isn't the file the tree was made from fails before any tile is compared, because the run folds the input file's digest into its plan, unless the tree was written with `--manifest-source-hash`: verify then re-renders with the recorded digest and names the tiles that differ. `--source` only applies to a tile tree (an archive is checked by decoding every tile), and a PDF can't be a `--source`, because verify doesn't know the page, DPI or render mode the pyramid used. `--source` decodes through the same input path as every other command. A badly broken pyramid is reported up to 50 problems, then verify stops looking.

### `viprs vector`

Turn a DWG into a vector PMTiles archive (MVT tiles, black linework and text, one file per view), and look inside or check one. It is a thin driver over the library's `vector::convert` module, so the command line and a Rust caller run the same code and get the same answer.

```bash
viprs vector views    plan.dwg                     # the views: Model Space and each layout
viprs vector build    plan.dwg plan.pmtiles        # Model Space to an archive (`convert` is an alias)
viprs vector report   plan.dwg --json              # the same run, no file: fidelity and budgets
viprs vector info     plan.pmtiles                 # zoom range, bounds, tile counts, layers
viprs vector validate plan.pmtiles                 # structure, MVT tiles, vector_layers
```

| Flag | On | What it does |
|---|---|---|
| `--view VIEW` | `build`, `report` | `model` (the default), a view's index from `views`, or its name. A layout is refused with the reason, because only Model Space is enabled until paper space has its viewport fixtures. |
| `--max-zoom ZOOM` | `build`, `report` | The deepest zoom, 0 to 24 (default 12). Zoom 0 is one tile holding the drawing. Deeper is sharper and larger. |
| `--timeout DURATION` | `build`, `report` | Stop after this long and leave nothing behind. A bare number is seconds, and `ms`, `s`, `m` and `h` are understood (`90`, `500ms`, `2m`). Exit 1. |
| `--name NAME` | `build` | The archive's name. The view's name when omitted. |
| `--hardened` | `views`, `build`, `report` | Open the drawing under the hardened provider limits: acadrust refuses an input over a quarter of a gigabyte before it reads it. Use it for a drawing somebody else made. |
| `--provider PROVIDER` | `views`, `build`, `report` | The DWG reader: `acadrust`, the only one, which is also what runs without the flag. A build that left it out exits 1 and names the feature to rebuild with. |
| `--json` | every command | One JSON object on stdout, with `"v": 1`, instead of text. |
| tiler flags | `build`, `report` | Every `TilerConfig` knob past the zoom and the deadline, one flag each; see below. |
| reader limit flags | `views`, `build`, `report` | One flag per reader limit, written over `--hardened`; see below. |

**Tiler flags.** A flag left out keeps the library's default, which `--help` quotes. `--extent N` (4096; 16 to 2^24) and `--buffer N` (64, below the extent) shape the MVT grid and land in the archive's `viprs_cad` metadata, so `vector info` shows them. `--margin F` (0.02) is the empty space around the drawing. `--deviation`, `--simplify`, `--cull` and `--min-text` are tile units (0.25, 0.5, 0.5, 16): curve chord error, how far simplification may move a vertex, the size below which a primitive isn't drawn at a zoom, and the same for text. `--max-points-per-tile` and `--max-text-per-tile` drop what doesn't fit and count it in the report's fidelity numbers, as `--max-text-bytes` does for labels it cuts. `--max-tile-bytes` (500 KiB) is a stored-size budget, and `--oversize report|error` says what happens past it: `report` (the default) keeps the tile and counts it, `error` stops with exit 1 and writes nothing. `--max-primitives`, `--max-level-points` and `--max-level-bytes` are memory bounds, and a run past one stops with exit 1 and names it. A value out of range, or two that the tiler refuses together (`--buffer` not below `--extent`, `--deviation 0`), is a usage error, exit 2.

**Reader limit flags.** `--hardened` stays the one-word preset; each limit flag tightens or loosens one field on top of it (or on top of the reader's own defaults without it). Every limit is at least 1, and a 0 is a usage error (exit 2). The flags are `--max-block-depth`, `--max-entities`, `--max-polyline-points`, `--max-spline-control-points`, `--max-spline-knots`, `--max-insert-grid`, `--max-expanded-instances`, `--max-alloc-bytes` (spelled like the decode limits) and `--max-name-bytes`. A drawing past a limit is refused with exit 1, and acadrust names the limit and what it saw (`limit max_entities exceeded at /: observed 2, ceiling 1`). acadrust's only input cap is `--hardened`'s 256 MiB.

`build` takes an optional output path and otherwise names the archive after the input with a `.pmtiles` extension. It writes the archive beside the output, syncs it and renames it into place only when it is complete, so a run that fails, passes `--timeout` or is stopped with Ctrl-C leaves nothing at the output (an existing file there is untouched) and removes its staging files on the way out. Ctrl-C exits 130; a second one quits at once and cannot clean up. A process killed outright can leave `<output>.tmp.data` and `<output>.tmp.idx` beside the output, and still never a half-written archive.

`report` prints what a build would have done and writes nothing: the primitive counts, how many were drawable, the tile and budget counters, and every diagnostic the reader and the tiler filed (fonts that were substituted, characters the served glyphs cannot draw, entities the reader did not understand). Nothing is dropped quietly, and a decode the reader did not report as complete is a warning on stderr.

`info` and `validate` read a `.pmtiles` file and work in every build. `validate` exits 0 for a sound archive and 1 with one line per finding otherwise. A missing or unreadable file is a 1 too.

**The DWG reader is a feature.** `views`, `build` and `report` need a build with a DWG reader: acadrust (`dwg-acadrust`, on by default), a pure Rust reader that needs no native library, taken by the core from the registry (`acadrust =0.7.0`). `--provider acadrust` asks for it by name, and a plain `viprs vector build plan.dwg` uses it. The experimental ACadSharp reader and its `dwg-acadsharp` feature are gone (it moved out of the core into the unpublished `libviprs-dwg-acadsharp` crate), so `--provider acadsharp` is a usage error now. A build with no reader (`--no-default-features`) exits 1 and names the feature:

```
Error: this build has no DWG provider, so it cannot read a drawing. Rebuild with `--features dwg-acadrust`; `vector info` and `vector validate` still work
```

Asking for `--provider acadrust` in a build that left it out also exits 1 and names that feature. Run `viprs features` to see which kind of binary you have. The providers, how to build without one and how to write another are in the core's `docs/vector-providers.md`.

A decode that reports errors still exits 0. `build` and `report` print every diagnostic the reader and the tiler filed, and a decode the reader did not call complete adds a warning on stderr, but no exit code carries either. A script that has to refuse such an archive reads `decode.complete` and `decode.has_errors` from `--json`.

Exit codes follow the table above: a view that does not exist or is a layout, a `--timeout 0` and an out-of-range `--max-zoom` are usage errors (2) and write nothing; an unreadable drawing, a failed decode, an exceeded budget and a `--timeout` are 1; Ctrl-C is 130.

## PDF Handling

The CLI supports two modes for PDF input:

**Default (lopdf extraction):** Extracts embedded raster images directly from the PDF stream. Fast, no external dependencies. Best for scanned blueprints where the PDF is a wrapper around a JPEG.

**[`--render`](https://libviprs.org/cli/#flag-render) (PDFium):** Renders the PDF page to a bitmap at the specified DPI. Required for vector PDFs (AutoCAD exports, text, paths). Needs libpdfium installed on the system.

## Development

### Git Hooks

The hooks live in `tools/hooks` and run this repo's CI jobs through `busfactory depot`, in the depot's `rust` image on amd64, never on the machine that commits: no cargo, clippy or container runs locally, and nothing goes over ssh. Install them once per clone (worktrees share it):

```bash
tools/install-hooks.sh
```

- **pre-commit** is the lint half: `cargo fmt -- --check` and clippy over every feature cell in `.github/workflows/ci.yml`.
- **pre-push** is the test half: the MSRV claims, `cargo check`, `cargo test`, `cargo test --no-default-features` and `cargo test --features full` and `cargo test --features jbig2 --test cli_pvec_pdf_151`.

`tools/gate.sh` does the work (`lint`, `test`, `compile`, or `clean` to drop the saved build caches). Each lane is one `busfactory depot run` started from the worktree, with its own cache key (`libviprs-cli-lint`, `libviprs-cli-test`, `libviprs-cli-compile`). The Rust 1.99.1 toolchain is installed inside the passenger, so the image's default rustc does not matter, and the passenger gets the tree alone: the tests that look at the core read the checkout cargo makes for the rev in `Cargo.toml`, so the gate, CI and a depot run all compare against the core the CLI is built with. `tests/hooks_gate_135.rs` fails if the gate's cargo cells drift from CI's, or if a lane stops being exactly one depot run.

If `busfactory` is missing or the depot cannot run the job, the hook fails with the depot's exit code and says so; it never falls back to building locally. `LIBVIPRS_HOOKS_SKIP_MARS=1` skips the gate loudly for one command (the same switch the other libviprs repos use).

**Test-first commits.** A commit with deliberately red tests commits normally (the lint half still has to pass, so the tests must compile). Give the tip commit a `Red-tests: <issue>` trailer and pre-push builds every test and lints instead of running them, and says so. Only the tip counts: once the fix is on top, the full test gate is back. `--no-verify` is for emergencies only.

## Requirements

- Rust 1.99+
- libpdfium shared library (only for `--render` flag)

### PDFium setup

The `--render` flag requires `libpdfium.so` at runtime. Pre-compiled binaries are available from [libviprs-dep](https://github.com/libviprs/libviprs-dep/releases):

```bash
# x86_64
curl -L -o pdfium.tgz \
  https://github.com/libviprs/libviprs-dep/releases/download/pdfium-8212/pdfium-linux-x64.tgz

# arm64
curl -L -o pdfium.tgz \
  https://github.com/libviprs/libviprs-dep/releases/download/pdfium-8212/pdfium-linux-arm64.tgz

# Extract and install
tar xzf pdfium.tgz
sudo cp pdfium-linux-*/lib/libpdfium.so /usr/local/lib/
sudo ldconfig
```

See the [libviprs-dep pdfium README](https://github.com/libviprs/libviprs-dep/tree/main/pdfium) for building from source or other versions.

## Related Crates

| Crate | Description |
|---|---|
| [libviprs](https://github.com/libviprs/libviprs) | Core library |
| [libviprs-tests](https://github.com/libviprs/libviprs-tests) | Integration tests and fixtures |
