//! Terrain for the twin (spec 11.4, ADR 0135): the station's coverage assets
//! (spec 12.2: `dem.f32`, `water.u8`, `coverage.json`) turned into path-loss
//! rasters with `beacon-coverage`, so the twin's station links follow the same
//! model, DEM and parameters as Setup's estimated layer.

use std::path::Path;

use beacon_coverage::grid::{self, Dem, Grid, RxGround, Site};
use beacon_coverage::p526::{Medium, Params};
use serde::Deserialize;

use crate::raster::Raster;

/// `coverage.json`: the fields the twin needs.
#[derive(Debug, Deserialize)]
struct Sidecar {
    format: u32,
    rows: usize,
    cols: usize,
    transform: [f64; 4],
    water_level_m: f64,
    freq_hz: f64,
    k_factor: f64,
    profile_step_m: f64,
    max_range_m: f64,
    rx_ground: String,
    vertical: bool,
    water_medium: [f64; 2],
    land_medium: [f64; 2],
}

/// The spot's DEM and water mask, ready for the engine.
#[derive(Debug)]
pub struct Terrain {
    meta: Sidecar,
    heights: Vec<f64>,
    water: Vec<bool>,
}

impl Terrain {
    /// Loads the assets `just coverage-assets` wrote.
    ///
    /// # Errors
    /// A missing or malformed file, or arrays that do not match the sidecar.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |name: &str| {
            std::fs::read(dir.join(name)).map_err(|e| format!("{}: {e}", dir.join(name).display()))
        };
        let meta: Sidecar = serde_json::from_slice(&read("coverage.json")?)
            .map_err(|e| format!("coverage.json: {e}"))?;
        if meta.format != 1 {
            return Err(format!(
                "coverage.json: format {} (expected 1)",
                meta.format
            ));
        }
        let n = meta
            .rows
            .checked_mul(meta.cols)
            .ok_or("coverage.json: grid too large")?;
        let dem = read("dem.f32")?;
        let water = read("water.u8")?;
        if dem.len() != n.saturating_mul(4) || water.len() != n {
            return Err(format!(
                "{}: arrays do not match {} × {}",
                dir.display(),
                meta.rows,
                meta.cols
            ));
        }
        let heights = dem
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f64::from(f32::from_le_bytes(*b)))
            .collect();
        let water = water.iter().map(|&w| w != 0).collect();
        Ok(Self {
            meta,
            heights,
            water,
        })
    }

    /// Path-loss rasters for a station, one per rider antenna height, over the
    /// whole DEM grid (riders on the beach count as well as those on the water).
    ///
    /// # Errors
    /// A site outside the DEM, or a parameter the engine rejects.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rasters store path loss in dB as f32"
    )]
    pub fn rasters(
        &self,
        lat: f64,
        lon: f64,
        height_m: f64,
        above_water: bool,
        h_rx_m: &[f64],
    ) -> Result<Vec<(f64, Raster)>, String> {
        let m = &self.meta;
        let [px_lon, west, px_lat, north] = m.transform;
        let dem = Dem {
            heights: &self.heights,
            water: &self.water,
            rows: m.rows,
            cols: m.cols,
            a: px_lon,
            c: west,
            e: px_lat,
            f: north,
            water_level: m.water_level_m,
        };
        let grid = Grid {
            west,
            north,
            dlon: px_lon,
            dlat: -px_lat,
            width: m.cols,
            height: m.rows,
        };
        let medium = |[permittivity, conductivity]: [f64; 2]| Medium {
            permittivity,
            conductivity,
        };
        let params = Params {
            freq_hz: m.freq_hz,
            k_factor: m.k_factor,
            water: medium(m.water_medium),
            land: medium(m.land_medium),
            vertical: m.vertical,
        };
        let rx_ground = if m.rx_ground == "water_level" {
            RxGround::WaterLevel
        } else {
            RxGround::Dem
        };
        let raster = grid::Raster {
            profile_step_m: m.profile_step_m,
            max_range_m: m.max_range_m,
            rx_ground,
        };
        let everywhere = vec![true; self.heights.len()];
        let site = Site {
            lat,
            lon,
            antenna_height_m: height_m,
            above_water,
        };
        let planes = grid::site_pathloss(&dem, &grid, &everywhere, &site, h_rx_m, &params, &raster)
            .map_err(|e| format!("terrain: {e:?}"))?;
        Ok(h_rx_m
            .iter()
            .zip(planes)
            .map(|(&h, p)| {
                let data = p.into_iter().map(|v| v as f32).collect();
                (
                    h,
                    Raster {
                        width: m.cols,
                        height: m.rows,
                        lon0: west,
                        lat0: north,
                        sx: px_lon,
                        sy: -px_lat,
                        data,
                    },
                )
            })
            .collect())
    }
}
