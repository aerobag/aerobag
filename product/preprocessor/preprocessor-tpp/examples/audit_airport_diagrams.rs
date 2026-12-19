// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use anyhow::{ensure, Context};
use std::{env, fs, path::Path};

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [xml, pdfs, db, out, jobs] = args.as_slice() else {
        anyhow::bail!("usage: audit_airport_diagrams CATALOG.xml PDF_DIR INTERMEDIATE_SQLITE_DB NEW_OUTPUT_DIR JOBS");
    };
    let jobs: usize = jobs.parse().context("invalid job count")?;
    ensure!(jobs > 0, "jobs must be positive");
    let out = std::path::absolute(out)?;
    let survey = preprocessor_tpp::RunwaySurvey::load(Path::new(db))?;
    preprocessor_tpp::audit_airport_diagrams(Path::new(xml), Path::new(pdfs), &out, jobs, &survey)?;
    let mut warnings = Vec::new();
    let mut total = 0;
    for entry in fs::read_dir(out.join("diagram-reports"))? {
        let report: preprocessor_tpp::AirportDiagramReport =
            serde_json::from_slice(&fs::read(entry?.path())?)?;
        total += 1;
        if let Some(reason) = report.rejection {
            warnings.push(format!("{} {}: {reason}", report.airport, report.pdf_name));
        }
    }
    warnings.sort();
    for warning in &warnings {
        println!("{warning}");
    }
    println!(
        "{total} diagrams: {} verified, {} without georeference",
        total - warnings.len(),
        warnings.len()
    );
    Ok(())
}
