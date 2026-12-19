// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Decode and publish from one raster of one PDF. An airport identifier is
//! display metadata, never a lookup key for a transform.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

use anyhow::{bail, ensure, Context};
use preprocessor_fetch::{hash_file, hash_text};
use preprocessor_tools::command_output_diagnostic_summary;
use serde::{Deserialize, Serialize};

use super::{
    runway_survey::Runway, PlateRotation, TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI, TPP_RENDER_DPI,
};

#[cfg(test)]
#[path = "airport_diagram_tests.rs"]
mod tests;

#[derive(Debug, Clone, Copy)]
struct AirportDiagramGeoref {
    pixel_x_from_lon: f64,
    pixel_x_from_lat: f64,
    pixel_x_offset: f64,
    pixel_y_from_lon: f64,
    pixel_y_from_lat: f64,
    pixel_y_offset: f64,
}

impl AirportDiagramGeoref {
    fn project(&self, lon: f64, lat: f64) -> (f64, f64) {
        (
            self.pixel_x_from_lon * lon + self.pixel_x_from_lat * lat + self.pixel_x_offset,
            self.pixel_y_from_lon * lon + self.pixel_y_from_lat * lat + self.pixel_y_offset,
        )
    }

    fn from_source_inverse(values: &[&str]) -> anyhow::Result<Self> {
        let values = values
            .iter()
            .map(|value| value.parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .context("invalid airport-diagram inverse transform")?;
        let [a, b, c, d, e, f] = values.as_slice() else {
            bail!(
                "airport-diagram inverse transform has {} values, expected 6",
                values.len()
            );
        };
        if values.iter().any(|value| !value.is_finite()) {
            bail!("airport-diagram inverse transform contains a non-finite value");
        }
        let scale = f64::from(TPP_RENDER_DPI) / TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI;
        Ok(Self {
            pixel_x_from_lon: a * scale,
            pixel_x_from_lat: c * scale,
            pixel_x_offset: e * scale,
            pixel_y_from_lon: b * scale,
            pixel_y_from_lat: d * scale,
            pixel_y_offset: f * scale,
        })
    }

    fn north_up_rotation(self) -> PlateRotation {
        let north_x = self.pixel_x_from_lat;
        let north_y = self.pixel_y_from_lat;
        if north_x.abs() > north_y.abs() {
            if north_x < 0.0 {
                PlateRotation::Clockwise90
            } else {
                PlateRotation::CounterClockwise90
            }
        } else if north_y > 0.0 {
            PlateRotation::HalfTurn
        } else {
            PlateRotation::None
        }
    }

    fn rotated(self, rotation: PlateRotation, width: u32, height: u32) -> Self {
        let max_x = f64::from(width.saturating_sub(1));
        let max_y = f64::from(height.saturating_sub(1));
        match rotation {
            PlateRotation::None => self,
            PlateRotation::Clockwise90 => Self {
                pixel_x_from_lon: -self.pixel_y_from_lon,
                pixel_x_from_lat: -self.pixel_y_from_lat,
                pixel_x_offset: max_y - self.pixel_y_offset,
                pixel_y_from_lon: self.pixel_x_from_lon,
                pixel_y_from_lat: self.pixel_x_from_lat,
                pixel_y_offset: self.pixel_x_offset,
            },
            PlateRotation::HalfTurn => Self {
                pixel_x_from_lon: -self.pixel_x_from_lon,
                pixel_x_from_lat: -self.pixel_x_from_lat,
                pixel_x_offset: max_x - self.pixel_x_offset,
                pixel_y_from_lon: -self.pixel_y_from_lon,
                pixel_y_from_lat: -self.pixel_y_from_lat,
                pixel_y_offset: max_y - self.pixel_y_offset,
            },
            PlateRotation::CounterClockwise90 => Self {
                pixel_x_from_lon: self.pixel_y_from_lon,
                pixel_x_from_lat: self.pixel_y_from_lat,
                pixel_x_offset: self.pixel_y_offset,
                pixel_y_from_lon: -self.pixel_x_from_lon,
                pixel_y_from_lat: -self.pixel_x_from_lat,
                pixel_y_offset: max_x - self.pixel_x_offset,
            },
        }
    }

    fn to_comment(self) -> String {
        // Keep the conventional affine ordering: A, B, C, D, E, F.
        [
            self.pixel_x_from_lon,
            self.pixel_y_from_lon,
            self.pixel_x_from_lat,
            self.pixel_y_from_lat,
            self.pixel_x_offset,
            self.pixel_y_offset,
        ]
        .map(|value| value.to_string())
        .join("|")
    }
}

const SOURCES: [&str; 3] = [
    "DiagramGrid.cs",
    "upstream/ReadArptDgmPng.cs",
    "upstream/FindWaypoints.cs",
];
const LEARNT: &str = "upstream/ReadArptDgmPng_learnt.csv";
const MAX_RESIDUAL_PX: f64 = 3.0; // display pixels at TPP_RENDER_DPI

fn resource(name: &str) -> PathBuf {
    preprocessor_resources::path("product/preprocessor/preprocessor-tpp/scripts/airport-diagram")
        .join(name)
}

/// Identical key in the region shortcut, the individual render node and
/// the standalone renderer. No file from an agent's checkout is needed.
pub fn diagram_recipe() -> anyhow::Result<&'static str> {
    static RECIPE: OnceLock<Result<String, String>> = OnceLock::new();
    RECIPE
        .get_or_init(|| compute_recipe().map_err(|error| format!("{error:#}")))
        .as_deref()
        .map_err(anyhow::Error::msg)
}

fn compute_recipe() -> anyhow::Result<String> {
    let mut inputs = vec![
        hash_text(include_str!("airport_diagram.rs")),
        hash_text(include_str!("runway_survey.rs")),
        hash_file(super::detect_landscape_rotation_script()?)?,
        TPP_RENDER_DPI.to_string(),
        TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI.to_string(),
    ];
    for file in SOURCES.into_iter().chain([LEARNT]) {
        inputs.push(hash_file(resource(file))?);
    }
    for (program, args) in [
        ("gs", ["--version"].as_slice()),
        ("mono", &["--version"]),
        ("mcs", &["--version"]),
        ("mogrify", &["-version"]),
        ("convert", &["-version"]),
        ("exiftool", &["-ver"]),
        (
            "python3",
            &[
                "-c",
                "import sys,pypdf; print(sys.version,pypdf.__version__)",
            ],
        ),
    ] {
        let result = Command::new(program).args(args).output().with_context(|| {
            format!("airport diagrams require {program}; see deploy/prod-packages.txt")
        })?;
        ensure!(
            result.status.success(),
            "could not identify {program}: {}",
            command_output_diagnostic_summary(&result)
        );
        inputs.push(String::from_utf8(result.stdout)?);
    }
    Ok(hash_text(&serde_json::to_string(&inputs)?))
}

// Build once per process, only on a render miss. Keep no executable or mutable
// state in the read-only resource tree, or across tool versions.
fn decoder_program() -> anyhow::Result<&'static [u8]> {
    static PROGRAM: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    PROGRAM
        .get_or_init(|| build_decoder().map_err(|error| format!("{error:#}")))
        .as_deref()
        .map_err(anyhow::Error::msg)
}

fn build_decoder() -> anyhow::Result<Vec<u8>> {
    let scratch = tempfile::tempdir()?;
    let output = Command::new("mcs")
        .current_dir(scratch.path())
        .args([
            "-main:DiagramGrid",
            "-out:diagram.exe",
            "-reference:Mono.Data.Sqlite.dll",
            "-reference:System.Data.dll",
            "-reference:System.Drawing.dll",
        ])
        .args(SOURCES.map(resource))
        .output()
        .context("compiling airport diagram decoder")?;
    ensure!(
        output.status.success(),
        "building airport diagram decoder: {}",
        command_output_diagnostic_summary(&output)
    );
    Ok(fs::read(scratch.path().join("diagram.exe"))?)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tick {
    latitude: f64,
    longitude: f64,
    x: f64,
    y: f64,
}

const SAMPLES_PER_THIRD: usize = 27;

#[derive(Debug, Serialize, Deserialize)]
struct RunwayCheck {
    runway: String,
    endpoints_px: [(f64, f64); 2],
    hits_by_third: [usize; 3],
    samples_per_third: usize,
}

impl RunwayCheck {
    fn weakest_third(&self) -> usize {
        *self.hits_by_third.iter().min().unwrap()
    }

    fn measure(runway: &Runway, transform: AirportDiagramGeoref, image: &image::GrayImage) -> Self {
        let endpoints_px = runway
            .endpoints()
            .map(|(lon, lat)| transform.project(lon, lat));
        let [(x, y), (end_x, end_y)] = endpoints_px;
        let (dx, dy) = (end_x - x, end_y - y);
        let length = dx.hypot(dy);
        let width = length * f64::from(runway.width_ft) / f64::from(runway.length_ft);
        let mut hits_by_third = [0; 3];
        if length > 0.0 && width <= f64::from(image.width().max(image.height())) {
            let direction = (dx / length, dy / length);
            // Ignore the threshold markings at each end. Score each third
            // separately: a small rotation can put just one end off the runway.
            let samples = SAMPLES_PER_THIRD * hits_by_third.len();
            for index in 0..samples {
                let along = 0.10 + 0.80 * index as f64 / (samples - 1) as f64;
                let center = (x + dx * along, y + dy * along);
                if straddles_centerline(image, center, direction, width.ceil() as u32) {
                    hits_by_third[index / SAMPLES_PER_THIRD] += 1;
                }
            }
        }
        Self {
            runway: runway.name.clone(),
            endpoints_px,
            hits_by_third,
            samples_per_third: SAMPLES_PER_THIRD,
        }
    }
}

// A solid, stippled or outlined runway has ink on *both* sides of the
// surveyed center. Search to one runway width each way to allow for line
// thickness, and one pixel fore/aft for stippling. Never move the center.
fn straddles_centerline(
    image: &image::GrayImage,
    (x, y): (f64, f64),
    (dx, dy): (f64, f64),
    width: u32,
) -> bool {
    [-1.0, 1.0].into_iter().all(|side| {
        (0..width).any(|step| {
            let across = side * (f64::from(step) + 0.5);
            [-1.0, 0.0, 1.0].into_iter().any(|along| {
                let u = (x - dy * across + dx * along).round();
                let v = (y + dx * across + dy * along).round();
                u >= 0.0
                    && v >= 0.0
                    && image
                        .get_pixel_checked(u as u32, v as u32)
                        .is_some_and(|pixel| pixel[0] < 128)
            })
        })
    })
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AirportDiagramReport {
    pub airport: String,
    pub pdf_name: String,
    pub pdf_sha256: String,
    pub recipe_sha256: String,
    pub rotation_deg: u16,
    pub width: u32,
    pub height: u32,
    /// Coordinates on the unrotated page at the publication DPI.
    ticks: Vec<Tick>,
    runways: Vec<RunwayCheck>,
    pub max_residual_px: Option<f64>,
    pub rejection: Option<String>,
}

impl AirportDiagramReport {
    fn new(
        airport: &str,
        pdf: &str,
        pdf_hash: &str,
        (width, height): (u32, u32),
    ) -> anyhow::Result<Self> {
        Ok(Self {
            airport: airport.into(),
            pdf_name: pdf.into(),
            pdf_sha256: pdf_hash.into(),
            recipe_sha256: diagram_recipe()?.into(),
            rotation_deg: 0,
            width,
            height,
            ticks: vec![],
            runways: vec![],
            max_residual_px: None,
            rejection: None,
        })
    }

    pub fn path_for(work_dir: &Path, pdf: &str) -> PathBuf {
        work_dir.join("diagram-reports").join(format!("{pdf}.json"))
    }

    pub fn read(path: &Path, pdf: &str, pdf_hash: &str) -> anyhow::Result<Self> {
        let report: Self = serde_json::from_slice(&fs::read(path)?)
            .with_context(|| format!("reading diagram report {}", path.display()))?;
        ensure!(
            report.pdf_name == pdf
                && report.pdf_sha256 == pdf_hash
                && report.recipe_sha256 == diagram_recipe()?,
            "stale diagram report for {pdf}"
        );
        Ok(report)
    }

    fn check_candidate(
        &mut self,
        grid: Decoded,
        image: &image::GrayImage,
        runways: &[Runway],
    ) -> anyhow::Result<AirportDiagramGeoref> {
        let transform = grid.transform;
        self.ticks = grid.ticks;
        self.max_residual_px = self
            .ticks
            .iter()
            .map(|tick| {
                let (x, y) = transform.project(tick.longitude, tick.latitude);
                (x - tick.x).hypot(y - tick.y)
            })
            .reduce(f64::max);
        let ticks = &self.ticks;
        ensure!(
            ticks.len() >= 4
                && ticks.iter().any(|t| t.latitude != ticks[0].latitude)
                && ticks.iter().any(|t| t.longitude != ticks[0].longitude),
            "need two printed latitudes and two printed longitudes"
        );
        ensure!(
            ticks
                .iter()
                .any(|t| (0.0..f64::from(self.width)).contains(&t.x)
                    && (0.0..f64::from(self.height)).contains(&t.y)),
            "printed grid misses page"
        );
        let det = transform.pixel_x_from_lon * transform.pixel_y_from_lat
            - transform.pixel_y_from_lon * transform.pixel_x_from_lat;
        ensure!(
            det.is_finite() && det < 0.0,
            "singular or mirrored diagram grid"
        );
        let residual = self.max_residual_px.context("no measured controls")?;
        // The inverse uses offsets of millions of pixels; don't reject a value
        // right on the threshold because of cancellation in the last digits.
        ensure!(
            residual <= MAX_RESIDUAL_PX + 1e-6,
            "printed grid residual {residual:.2}px exceeds {MAX_RESIDUAL_PX}px"
        );

        // A mislabelled grid can be internally perfect (e.g. 2612 GLE).
        // Require independent agreement, never translate to improve the fit.
        self.runways = runways
            .iter()
            .map(|r| RunwayCheck::measure(r, transform, image))
            .collect();
        let worst = self
            .runways
            .iter()
            .min_by_key(|r| r.weakest_third())
            .context("no surveyed runway to check")?;
        ensure!(
            worst.weakest_third() * 3 >= worst.samples_per_third * 2,
            "runway {} matches only {}/{} survey samples in its weakest third",
            worst.runway,
            worst.weakest_third(),
            worst.samples_per_third
        );
        Ok(transform)
    }
}

struct Decoded {
    transform: AirportDiagramGeoref,
    ticks: Vec<Tick>,
}

fn rasterize(pdf: &Path, png: &Path) -> anyhow::Result<()> {
    let result = Command::new("timeout")
        .args([
            "-k",
            "5",
            "45",
            "gs",
            "-q",
            "-dSAFER",
            "-dBATCH",
            "-dNOPAUSE",
            "-dAlignToPixels=0",
            "-dGridFitTT=2",
            "-sDEVICE=pngalpha",
            "-dTextAlphaBits=4",
            "-dGraphicsAlphaBits=4",
            "-dFirstPage=1",
            "-dLastPage=1",
        ])
        .arg(format!("-r{TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI}"))
        .arg("-o")
        .arg(png)
        .arg("-f")
        .arg(pdf)
        .output()
        .context("rendering FAA airport diagram")?;
    ensure!(
        result.status.success(),
        "rendering {}: {}",
        pdf.display(),
        command_output_diagnostic_summary(&result)
    );
    Ok(())
}

enum GridResult {
    Decoded(Decoded),
    Unreadable(String),
}

fn decode(scratch: &Path, raster: &Path, pdf_hash: &str) -> anyhow::Result<GridResult> {
    let csv = scratch.join("grid.csv");
    let result = Command::new("timeout")
        .current_dir(scratch)
        .env("LC_ALL", "C")
        .args(["-k", "5", "60", "mono", "diagram.exe"])
        .arg(raster)
        .arg(&csv)
        .arg(pdf_hash)
        .output()
        .context("running airport diagram decoder")?;
    if result.status.code() == Some(42) {
        return Ok(GridResult::Unreadable(format!(
            "grid decoder: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    if !result.status.success() {
        bail!("decoder: {}", command_output_diagnostic_summary(&result));
    }
    parse_grid(&fs::read_to_string(csv)?, pdf_hash).map(GridResult::Decoded)
}

fn parse_grid(csv: &str, pdf_hash: &str) -> anyhow::Result<Decoded> {
    let mut lines = csv.lines();
    let header: Vec<_> = lines
        .next()
        .context("no diagram transform")?
        .split(',')
        .collect();
    ensure!(
        header.len() == 13 && header[0] == pdf_hash,
        "diagram transform does not identify this PDF"
    );
    let transform = AirportDiagramGeoref::from_source_inverse(&header[7..])?;
    let ticks = lines
        .map(|line| {
            let row: Vec<_> = line
                .split(',')
                .map(str::parse::<f64>)
                .collect::<Result<_, _>>()?;
            let [latitude, longitude, x, y] = row.as_slice() else {
                bail!("invalid diagram control")
            };
            ensure!(
                (-90.0..=90.0).contains(latitude)
                    && (-180.0..=180.0).contains(longitude)
                    && x.is_finite()
                    && y.is_finite(),
                "invalid diagram control"
            );
            let scale = f64::from(TPP_RENDER_DPI) / TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI;
            Ok(Tick {
                latitude: *latitude,
                longitude: *longitude,
                x: x * scale,
                y: y * scale,
            })
        })
        .collect::<anyhow::Result<_>>()?;
    Ok(Decoded { transform, ticks })
}

/// The decoded raster is also the publication source. Never render a second
/// copy of the PDF with potentially different crop-box or orientation rules.
pub(super) fn render(
    work_dir: &Path,
    pdf: &Path,
    png: &Path,
    plate: &super::PlannedPlate,
) -> anyhow::Result<AirportDiagramReport> {
    let pdf_hash = plate.pdf_hash.as_str();
    let scratch = tempfile::tempdir()?;
    let local_pdf = scratch.path().join("diagram.pdf");
    fs::copy(pdf, &local_pdf)?;
    ensure!(
        hash_file(&local_pdf)? == pdf_hash,
        "airport diagram changed since planning: {}",
        pdf.display()
    );
    let raster = scratch.path().join("diagram.png");
    rasterize(&local_pdf, &raster)?;
    fs::write(scratch.path().join("diagram.exe"), decoder_program()?)?;
    fs::copy(
        resource(LEARNT),
        scratch.path().join("ReadArptDgmPng_learnt.csv"),
    )?;
    let scale = f64::from(TPP_RENDER_DPI) / TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI;
    let decoded = decode(scratch.path(), &raster, pdf_hash)?;
    let resized = Command::new("convert")
        .args(["-limit", "thread", "1"])
        .arg(&raster)
        .args([
            "-background",
            "white",
            "-alpha",
            "remove",
            "-alpha",
            "off",
            "-resize",
        ])
        .arg(format!("{}%", scale * 100.0))
        .args(["-dither", "none", "-colors", "15", "-strip"])
        .arg(png)
        .output()
        .context("scaling airport diagram")?;
    ensure!(
        resized.status.success(),
        "scaling {}: {}",
        pdf.display(),
        command_output_diagnostic_summary(&resized)
    );
    let image = image::open(png)?.into_luma8();
    let (width, height) = image.dimensions();
    let mut report = AirportDiagramReport::new(
        &plate.record.apt_id,
        &plate.record.pdf_name,
        pdf_hash,
        (width, height),
    )?;
    let verified = match decoded {
        GridResult::Decoded(grid) => report.check_candidate(grid, &image, &plate.runways),
        GridResult::Unreadable(reason) => Err(anyhow::Error::msg(reason)),
    };
    let rotation = match verified {
        Ok(transform) => transform.north_up_rotation(),
        Err(ref error) => {
            report.rejection = Some(format!("{error:#}"));
            // Reading orientation only. No substitute georeference exists.
            super::detect_text_orientations(&[pdf.to_owned()])?
                .remove(pdf)
                .context("no diagram text orientation")?
                .rotation()?
        }
    };
    super::rotate_png_if_needed(work_dir, png, rotation)?;
    if let Ok(transform) = verified {
        let rotated = transform.rotated(rotation, width, height);
        super::write_user_comment(work_dir, png, &rotated.to_comment())?;
    }
    report.rotation_deg = rotation.clockwise_degrees();
    Ok(report)
}
