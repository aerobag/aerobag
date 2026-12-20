# Airport diagram georeferences

An airport identifier identifies an airport, **not** a drawing. The FAA can
move a diagram within a same-sized page, reuse a filename, or publish multiple
airport diagrams (APDs) for the same airport in one edition. Never attach a
transform from an airport-keyed table or a previous PDF. The APD path does
not change how approach plates with embedded georeferencing are processed.

## Production

The TPP planner uses the cycle's existing `data-base` intermediate SQLite DB
to bind runway controls to each APD. Its package-level cache depends on the
survey, but each APD render depends only on that drawing's PDF digest, its
own runway controls and the rendering recipe. A standalone `run-native-tpp`
also requires `--survey-db <intermediate-sqlite.db>`.

The renderer checks the input SHA256, rasterizes once (300 DPI), extracts
the printed grid and scales that same raster and transform to 225 DPI.
Before rotating both for display, it requires:

- At least two distinct printed latitudes and longitudes, a non-mirrored
  transform and no measured intersection more than three display pixels off.
  An inferred grid line is not a measured control.
- Independent agreement with surveyed runways. For each eligible runway,
  the drawn ink must straddle its projected centerline at least 18 of 27
  times in **each** third of the sampled span. Samples skip the outer 10%
  at each end and allow for stipple and outlines. The survey can veto a
  transform, never supply or adjust one.

These are consistency checks, not proof of accuracy. A missing or suspect
grid or insufficient survey evidence leaves the diagram readable **without**
an ownship overlay. Each such drawing emits an `airport_diagram_unverified`
warning in the published build diagnostics, charged to that regional TPP
product in `cycle_product.warning_count`. An operational failure (missing
tools, damaged input, decoder process failure) is a build error, not evidence
that a drawing is ungeoreferenced.

Detailed reports in the render cache include the PDF and recipe digests,
measured controls and projected runway endpoints in the **unrotated** 225-DPI
frame, sample counts, rotation and rejection reason. The assembled region
keeps `airport-diagram-audit.json` so cached and cold builds report the same
warnings. Neither the decoder nor those reports are part of the app package.

## Offline audit

From the repository root, point the audit at a single cycle's unpacked TPP
fetch and `data-base` outputs. Use a fresh destination. The last argument is
the number of workers. It runs the production planner and renderer for the
APDs only, without fetching, updating the product cache or publishing.

```sh
cargo run --locked --manifest-path product/preprocessor/Cargo.toml \
  -p preprocessor-tpp --example audit_airport_diagrams -- \
  "$TPP_SOURCE/d-TPP_Metafile.xml" "$TPP_SOURCE" \
  "$DATA_BASE/output/intermediate-sqlite.db" "$NEW_AUDIT_DIR" 8
```

Inspect `diagram-reports/<filename>.json` and the corresponding PNG in
`plates/<airport>/`. A warning is a request to inspect the drawing and its
controls, not an invitation to move the transform to match the runway.

## Decoder and fixtures

Build hosts need the packages in [deploy/prod-packages.txt](../../../deploy/prod-packages.txt),
including Ghostscript, ImageMagick, ExifTool, Python/pypdf and Mono with the
C# compiler, System.Drawing, libgdiplus and Mono.Data.Sqlite. The standalone
decoder is compiled on the first cache miss, then run separately for each PDF.
It needs no network connection or writable source checkout.

`scripts/airport-diagram/upstream/` contains the C# sources and learned glyph
table from [WairToNow decosects at 6249a1c](https://github.com/mrieker/WairToNow/tree/6249a1caa20075d3b749b72643f4b41da8d01d02/decosects)
by Mike Rieker, with trailing whitespace removed. These and the standalone
`DiagramGrid.cs` entry point use [GPL-2.0-only](../../../LICENSES/GPL-2.0-only.txt).
The entry point exports actual printed controls alongside the candidate fit,
identified by PDF digest rather than airport.

`tests/fixtures/apd/` contains FAA d-TPP PDFs from cycle 2612 (SFO, IWA, GLE
and two EDW drawings) and the earlier 2610 SFO edition. `runways.sql` is a
small subset of FAA 2611 NASR data in the intermediate schema for the tests.
The SFO regression checks published package coordinates against independently
read grid intersections on both editions, not a round trip through the fit.
