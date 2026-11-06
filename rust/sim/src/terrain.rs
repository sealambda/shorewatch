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
    /// Where riders can be: the water and `SHORE_M` of shore around it (spec 11.4).
    targets: Vec<bool>,
}

/// Shore kept around the water, so tags on a beach are heard; the rest of the
/// DEM is never computed, which keeps a whole lake to seconds.
const SHORE_M: f64 = 300.0;

/// `mask` grown by `rr` rows and `rc` columns (a box, separable).
fn dilate(mask: &[bool], rows: usize, cols: usize, rr: usize, rc: usize) -> Vec<bool> {
    let along =
        |src: &[bool], n: usize, stride: usize, lanes: usize, lane_step: usize, r: usize| {
            let mut out = vec![false; src.len()];
            for lane in 0..lanes {
                let base = lane * lane_step;
                for i in 0..n {
                    let (lo, hi) = (i.saturating_sub(r), (i + r).min(n - 1));
                    out[base + i * stride] = (lo..=hi).any(|k| src[base + k * stride]);
                }
            }
            out
        };
    let by_row = along(mask, cols, 1, rows, cols, rc);
    along(&by_row, rows, cols, cols, 1, rr)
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
        let water: Vec<bool> = water.iter().map(|&w| w != 0).collect();
        let [px_lon, _, px_lat, north] = meta.transform;
        let dy = px_lat.abs() * 111_195.0;
        let dx = px_lon * 111_195.0 * north.to_radians().cos();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a few dozen pixels"
        )]
        let (rr, rc) = (
            (SHORE_M / dy).ceil() as usize,
            (SHORE_M / dx).ceil() as usize,
        );
        let targets = dilate(&water, meta.rows, meta.cols, rr, rc);
        Ok(Self {
            meta,
            heights,
            water,
            targets,
        })
    }

    /// The path model and raster settings of `coverage.json`.
    fn model(&self) -> (Params, grid::Raster) {
        let m = &self.meta;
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
        (params, raster)
    }

    /// Path-loss rasters for a station, one per rider antenna height, over the
    /// DEM grid: computed on the water and `SHORE_M` of shore around it, so
    /// riders on a beach count; NaN (no link) elsewhere.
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
        let (params, raster) = self.model();
        let site = Site {
            lat,
            lon,
            antenna_height_m: height_m,
            above_water,
        };
        // Bands of rows on every core, each its own grid, joined in order.
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let band = m.rows.div_ceil(threads).max(1);
        let results: Vec<Result<Vec<Vec<f64>>, String>> = std::thread::scope(|scope| {
            (0..m.rows)
                .step_by(band)
                .map(|r0| {
                    let n = band.min(m.rows - r0);
                    #[expect(clippy::cast_precision_loss, reason = "row counts are far below 2^52")]
                    let sub = Grid {
                        north: north + px_lat * r0 as f64,
                        height: n,
                        ..grid
                    };
                    let targets = &self.targets[r0 * m.cols..(r0 + n) * m.cols];
                    let (dem, params, raster, site) = (&dem, &params, &raster, &site);
                    scope.spawn(move || {
                        grid::site_pathloss(dem, &sub, targets, site, h_rx_m, params, raster)
                            .map_err(|e| format!("terrain: {e:?}"))
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| {
                    h.join()
                        .unwrap_or_else(|_| Err("terrain: a worker panicked".into()))
                })
                .collect()
        });
        let mut planes = vec![Vec::with_capacity(self.heights.len()); h_rx_m.len()];
        for r in results {
            for (plane, part) in planes.iter_mut().zip(r?) {
                plane.extend(part);
            }
        }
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

#[cfg(test)]
mod tests {
    use super::dilate;

    #[test]
    fn the_shore_band_is_a_box_around_the_water() {
        // One water pixel in a 5 × 7 grid, grown by 1 row and 2 columns.
        let mut mask = vec![false; 35];
        mask[2 * 7 + 3] = true;
        let grown = dilate(&mask, 5, 7, 1, 2);
        let set: Vec<(usize, usize)> = (0..35)
            .filter(|&i| grown[i])
            .map(|i| (i / 7, i % 7))
            .collect();
        let want: Vec<(usize, usize)> =
            (1..=3).flat_map(|r| (1..=5).map(move |c| (r, c))).collect();
        assert_eq!(set, want);
    }
}
