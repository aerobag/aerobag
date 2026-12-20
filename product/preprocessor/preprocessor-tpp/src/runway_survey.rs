// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Independent controls from the FAA runway survey for this cycle.
//! The survey can veto an overlay, never move it or supply a missing grid.
use std::{collections::BTreeMap, path::Path};

use anyhow::{ensure, Context};
use preprocessor_fetch::hash_text;
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub struct RunwaySurvey {
    by_airport: BTreeMap<String, Vec<Runway>>,
    fingerprint: String,
}

// Fixed point keeps the plan and its cache key stable across JSON round trips.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Runway {
    pub name: String,
    pub length_ft: u32,
    pub width_ft: u32,
    pub ends: [[i32; 2]; 2],
}

impl Runway {
    pub fn endpoints(&self) -> [(f64, f64); 2] {
        self.ends
            .map(|[lon, lat]| (f64::from(lon) / 1e7, f64::from(lat) / 1e7))
    }
}

impl RunwaySurvey {
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .with_context(|| format!("opening FAA survey {}", path.display()))?;
        Self::from_connection(&connection)
    }

    pub(crate) fn from_connection(connection: &Connection) -> anyhow::Result<Self> {
        // Use the same FAA-to-ICAO aliases as package indexing. Ignore helipads,
        // water and turf strips: they need not be drawn as full runway strokes.
        let mut query = connection.prepare(
            "SELECT a.alias_id, trim(LEIdent) || '/' || trim(HEIdent),
                    cast(Length as integer), cast(Width as integer),
                    cast(LELongitude as real), cast(LELatitude as real),
                    cast(HELongitude as real), cast(HELatitude as real)
             FROM airportrunways r JOIN airport_aliases a ON r.LocationID = a.airport_id
             WHERE cast(Length as integer) >= 1500 AND cast(Width as integer) > 0
               AND substr(trim(Surface), 1, 4) IN ('ASPH','CONC','GRVL','GRAV','PEM','PEM-')
               AND trim(LELatitude) <> '' AND trim(LELongitude) <> ''
               AND trim(HELatitude) <> '' AND trim(HELongitude) <> ''
             ORDER BY 1,2,3,4,5,6,7,8",
        )?;
        let mut rows = query.query([])?;
        let mut by_airport = BTreeMap::<String, Vec<Runway>>::new();
        while let Some(row) = rows.next()? {
            let end = |offset: usize| -> rusqlite::Result<_> {
                let lon = row.get::<_, f64>(offset)?;
                let lat = row.get::<_, f64>(offset + 1)?;
                Ok([(lon * 1e7).round() as i32, (lat * 1e7).round() as i32])
            };
            by_airport.entry(row.get(0)?).or_default().push(Runway {
                name: row.get(1)?,
                length_ft: row.get(2)?,
                width_ft: row.get(3)?,
                ends: [end(4)?, end(6)?],
            });
        }
        ensure!(
            !by_airport.is_empty(),
            "FAA survey has no usable airport runway coordinates"
        );
        let fingerprint = hash_text(&serde_json::to_string(&by_airport)?);
        Ok(Self {
            by_airport,
            fingerprint,
        })
    }

    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    pub(crate) fn runways(&self, airport: &str) -> &[Runway] {
        self.by_airport
            .get(airport)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}
