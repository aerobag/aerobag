// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::{fs, path::Path};

use preprocessor_core::{PackageAssetManifest, PlateGeoref, Region, PACKAGE_ASSET_MANIFEST_NAME};
use preprocessor_fetch::hash_file;
use zip::ZipArchive;

use super::{
    parse_grid, AirportDiagramGeoref, PlateRotation, Runway, RunwayCheck, SAMPLES_PER_THIRD,
};
use crate::{
    package::parse_plate_georef_comment, package_region_versioned, render_tpp_region,
    AirportDiagramReport, RunwaySurvey,
};

#[test]
fn runway_evidence_accepts_stippling_and_outlines_but_not_a_diverging_end() {
    let runway = Runway {
        name: "09/27".into(),
        length_ft: 2000,
        width_ft: 100,
        ends: [[1_000_000, 0], [21_000_000, 0]],
    };
    let transform = AirportDiagramGeoref {
        pixel_x_from_lon: 100.0,
        pixel_y_from_lon: 0.0,
        pixel_x_offset: 0.0,
        pixel_x_from_lat: 0.0,
        pixel_y_from_lat: -100.0,
        pixel_y_offset: 20.0,
    };
    let measure = |ink: fn(u32, u32) -> bool| {
        let image = image::GrayImage::from_fn(220, 40, |x, y| {
            image::Luma([if ink(x, y) { 0 } else { 255 }])
        });
        RunwayCheck::measure(&runway, transform, &image).hits_by_third
    };
    assert_eq!(
        measure(|_, y| (15..=25).contains(&y)),
        [SAMPLES_PER_THIRD; 3]
    );
    assert_eq!(measure(|_, y| y == 15 || y == 25), [SAMPLES_PER_THIRD; 3]);
    assert_eq!(
        measure(|x, y| x % 3 == 0 && (y == 18 || y == 22)),
        [SAMPLES_PER_THIRD; 3]
    );
    // Two thirds of the runway align perfectly; the last third is alongside it.
    assert_eq!(
        measure(|x, y| if x < 137 {
            (15..=25).contains(&y)
        } else {
            (23..=33).contains(&y)
        }),
        [SAMPLES_PER_THIRD, SAMPLES_PER_THIRD, 0]
    );
}

#[test]
fn independent_checks_reject_bad_or_unsupported_grid_evidence() {
    let csv = "pdf,0,0,0,0,0,0,100,0,0,-100,0,100\n\
        0.25,0.25,25,75\n0.25,0.75,75,75\n0.75,0.25,25,25\n0.75,0.75,75,25\n";
    assert!(parse_grid(csv, "different-pdf").is_err());
    assert!(parse_grid(&csv.replace("-100", "NaN"), "pdf").is_err());
    assert!(parse_grid(&csv.replace("0.25,0.25", "91,0.25"), "pdf").is_err());
    let rejection = |input: &str| {
        let mut report = AirportDiagramReport::new("TEST", "TEST.PDF", "pdf", (75, 75)).unwrap();
        let grid = parse_grid(input, "pdf").unwrap();
        report
            .check_candidate(grid, &image::GrayImage::new(75, 75), &[])
            .unwrap_err()
            .to_string()
    };
    assert!(rejection(csv).contains("no surveyed runway"));
    assert!(rejection(&csv.replace("0.75,", "0.25,")).contains("two printed"));
    assert!(rejection(&csv.replace("-100", "100")).contains("mirrored"));
    assert!(rejection(&csv.replace("75,25\n", "75,30\n")).contains("residual"));
}

#[test]
fn krnt_airport_diagram_georef_maps_airport_onto_225_dpi_image() {
    let transform = AirportDiagramGeoref::from_source_inverse(&[
        "73500.0000000042",
        "0",
        "0",
        "-108480.000000006",
        "8983689.50000051",
        "5153246.50000029",
    ])
    .unwrap();
    let georef = parse_plate_georef_comment(&transform.to_comment())
        .unwrap()
        .expect("KRNT georef");
    let PlateGeoref::AirportDiagramTransformV1 {
        pixel_x_from_lon,
        pixel_x_from_lat,
        pixel_x_offset,
        pixel_y_from_lon,
        pixel_y_from_lat,
        pixel_y_offset,
    } = georef
    else {
        panic!("expected airport diagram transform");
    };

    let airport_lon = -122.21575;
    let airport_lat = 47.49313888888889;
    let image_x = airport_lon * pixel_x_from_lon + airport_lat * pixel_x_from_lat + pixel_x_offset;
    let image_y = airport_lon * pixel_y_from_lon + airport_lat * pixel_y_from_lat + pixel_y_offset;

    // The source inverse transform is expressed at 300 DPI; production renders at 225 DPI.
    let render_scale =
        f64::from(crate::TPP_RENDER_DPI) / crate::TPP_AIRPORT_DIAGRAM_GEOREF_SOURCE_DPI;
    let expected_x =
        (airport_lon * 73500.0000000042 + airport_lat * 0.0 + 8983689.50000051) * render_scale;
    let expected_y =
        (airport_lon * 0.0 + airport_lat * -108480.000000006 + 5153246.50000029) * render_scale;

    assert!(
        (image_x - expected_x).abs() < 0.01 && (image_y - expected_y).abs() < 0.01,
        "KRNT airport should map near ({expected_x:.2}, {expected_y:.2}) in the 1210x1856 image; got ({image_x:.2}, {image_y:.2})"
    );
}

#[test]
fn sideways_airport_diagram_georef_drives_rotation_and_remains_aligned() {
    let source = AirportDiagramGeoref::from_source_inverse(&[
        "0",
        "-49260.0000000028",
        "-65580.0000000037",
        "0",
        "2728481.00000016",
        "-5371284.5000003",
    ])
    .unwrap();
    assert_eq!(source.north_up_rotation(), PlateRotation::Clockwise90);

    let lon = -109.0;
    let lat = 41.6;
    let source_x =
        lon * source.pixel_x_from_lon + lat * source.pixel_x_from_lat + source.pixel_x_offset;
    let source_y =
        lon * source.pixel_y_from_lon + lat * source.pixel_y_from_lat + source.pixel_y_offset;
    let rotated = source.rotated(PlateRotation::Clockwise90, 1_200, 1_800);
    let rotated_x =
        lon * rotated.pixel_x_from_lon + lat * rotated.pixel_x_from_lat + rotated.pixel_x_offset;
    let rotated_y =
        lon * rotated.pixel_y_from_lon + lat * rotated.pixel_y_from_lat + rotated.pixel_y_offset;

    assert!((rotated_x - (1_799.0 - source_y)).abs() < 0.01);
    assert!((rotated_y - source_x).abs() < 0.01);
}

#[test]
fn upside_down_airport_diagram_georef_drives_half_turn() {
    let source = AirportDiagramGeoref::from_source_inverse(&[
        "81599.9966997059",
        "23.2081901876297",
        "-28.703070511441",
        "100919.995918227",
        "7834248.78300751",
        "-3632429.70570752",
    ])
    .unwrap();
    assert_eq!(source.north_up_rotation(), PlateRotation::HalfTurn);
}

fn install(root: &Path, fixture: &str, name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/apd");
    fs::copy(dir.join(fixture), root.join(name)).unwrap();
}

fn survey() -> RunwaySurvey {
    let connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .execute_batch(include_str!("../tests/fixtures/apd/runways.sql"))
        .unwrap();
    RunwaySurvey::from_connection(&connection).unwrap()
}

fn publish(
    root: &Path,
    airport: &str,
    state: &str,
    records: &[(&str, &str)],
) -> PackageAssetManifest {
    let region = Region::ALL
        .iter()
        .find(|r| r.state_codes().contains(&state))
        .copied()
        .unwrap();
    let mut xml = format!(
        r#"<digital_tpp><state_code ID="{state}"><city_name><airport_name apt_ident="{airport}">"#
    );
    for (title, filename) in records {
        xml.push_str(&format!("<record><chart_code>APD</chart_code><chart_name>{title}</chart_name><pdf_name>{filename}</pdf_name></record>"));
    }
    xml.push_str("</airport_name></city_name></state_code></digital_tpp>");
    fs::write(root.join("d-TPP_Metafile.xml"), xml).unwrap();
    render_tpp_region(root, region, 2, &survey()).unwrap();

    let output = root.join("output");
    let provenance = root.join("provenance");
    fs::create_dir_all(&provenance).unwrap();
    package_region_versioned(root, &output, &provenance, region, "2612", "2612").unwrap();
    let file = fs::File::open(output.join(format!("{}_TPP_2612.zip", region.code()))).unwrap();
    let mut zip = ZipArchive::new(file).unwrap();
    let manifest: PackageAssetManifest =
        serde_json::from_reader(zip.by_name(PACKAGE_ASSET_MANIFEST_NAME).unwrap()).unwrap();
    assert_eq!(manifest.assets.len(), records.len());
    for asset in &manifest.assets {
        let mut png = zip.by_name(&asset.asset_path).unwrap();
        let mut bytes = vec![];
        std::io::Read::read_to_end(&mut png, &mut bytes).unwrap();
        let image = image::load_from_memory(&bytes).unwrap();
        assert!(image.width() > 1000 && image.height() > 1000);
    }
    manifest
}

fn report(root: &Path, pdf: &str) -> AirportDiagramReport {
    AirportDiagramReport::read(
        &AirportDiagramReport::path_for(root, pdf),
        pdf,
        &hash_file(&root.join(pdf)).unwrap(),
    )
    .unwrap()
}

// Measure actual positions delivered by the package, not the inverse of the
// decoder's own matrix. Expected pixels are read from the printed page grid.
fn check_tick(georef: &PlateGeoref, lon: f64, lat: f64, x: f64, y: f64) {
    let PlateGeoref::AirportDiagramTransformV1 {
        pixel_x_from_lon,
        pixel_x_from_lat,
        pixel_x_offset,
        pixel_y_from_lon,
        pixel_y_from_lat,
        pixel_y_offset,
    } = *georef
    else {
        panic!("not a diagram transform")
    };
    let actual_x = lon * pixel_x_from_lon + lat * pixel_x_from_lat + pixel_x_offset;
    let actual_y = lon * pixel_y_from_lon + lat * pixel_y_from_lat + pixel_y_offset;
    assert!(
        (actual_x - x).hypot(actual_y - y) < 1.5,
        "expected ({x}, {y}), got ({actual_x}, {actual_y}) for ({lon}, {lat})"
    );
}

#[test]
fn same_sfo_airport_filename_and_page_size_but_shifted_grid_replaces_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let pdf = "00375AD.PDF";
    let records = [("AIRPORT DIAGRAM", pdf)];
    install(root, "SFO-earlier.PDF", pdf);
    let older = publish(root, "SFO", "CA", &records);
    let before = report(root, pdf);
    check_tick(
        older.assets[0].georef.as_ref().unwrap(),
        -122.4,
        37.0 + 38.0 / 60.0,
        481.5,
        247.0,
    );

    install(root, pdf, pdf);
    let current = publish(root, "SFO", "CA", &records);
    let after = report(root, pdf);
    assert_ne!(before.pdf_sha256, after.pdf_sha256);
    assert_eq!(before.recipe_sha256, after.recipe_sha256);
    assert_eq!(after.rotation_deg, 90);
    assert_eq!(after.runways.len(), 4);
    assert!(after
        .runways
        .iter()
        .all(|r| r.weakest_third() * 100 >= r.samples_per_third * 95));
    let georef = current.assets[0].georef.as_ref().unwrap();
    for (minutes, x) in [(24.0, 507.0), (23.0, 914.5), (22.0, 1321.5)] {
        for (lat_min, y) in [(38.0, 250.0), (37.0, 761.0)] {
            check_tick(georef, -122.0 - minutes / 60.0, 37.0 + lat_min / 60.0, x, y);
        }
    }
}

#[test]
fn gainesville_printed_grid_fits_but_both_surveyed_runways_miss_the_ink() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let pdf = "06113AD.PDF";
    install(root, pdf, pdf);
    let package = publish(root, "GLE", "TX", &[("AIRPORT DIAGRAM", pdf)]);
    let evidence = report(root, pdf);
    assert!(evidence.max_residual_px.unwrap() < 1.0);
    assert_eq!(evidence.runways.len(), 2);
    assert!(evidence
        .runways
        .iter()
        .all(|r| r.weakest_third() < r.samples_per_third / 4));
    assert!(evidence.rejection.unwrap().contains("runway"));
    assert_eq!(package.assets[0].georef, None);
}

#[test]
fn mesa_gateway_landscape_grid_survives_rotation_in_published_package() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let pdf = "00074AD.PDF";
    install(root, pdf, pdf);
    let package = publish(root, "IWA", "AZ", &[("AIRPORT DIAGRAM", pdf)]);
    assert_eq!(report(root, pdf).rotation_deg, 90);
    let georef = package.assets[0].georef.as_ref().unwrap();
    check_tick(
        georef,
        -111.0 - 40.0 / 60.0,
        33.0 + 19.0 / 60.0,
        661.5,
        218.0,
    );
    check_tick(georef, -111.65, 33.3, 1190.0, 847.5);
}

#[test]
fn edwards_lakebed_remains_readable_without_borrowing_main_diagrams_overlay() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let main = "00500AD.PDF";
    let lake = "00500ADROGERSLAKEBED.PDF";
    for pdf in [main, lake] {
        install(root, pdf, pdf);
    }
    let package = publish(
        root,
        "EDW",
        "CA",
        &[
            ("AIRPORT DIAGRAM", main),
            ("AIRPORT DIAGRAM (ROGERS LAKEBED)", lake),
        ],
    );
    assert_eq!(report(root, main).rotation_deg, 0);
    assert!(report(root, lake).rejection.is_some());
    for asset in &package.assets {
        if asset.asset_path.contains("LAKEBED") {
            assert_eq!(asset.georef, None);
        } else {
            check_tick(asset.georef.as_ref().unwrap(), -117.9, 34.95, 288.5, 360.5);
        }
    }
}
