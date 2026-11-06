//! The coverage layer (spec 12.2): `beacon-coverage` over the spot's assets,
//! reduced to one band byte per DEM pixel. Seconds of floating point on a Pi,
//! so it runs on a dirty CPU scheduler, never a normal one.

use beacon_coverage::grid::{self, Dem, Error, Grid, Raster, RxGround, Site};
use beacon_coverage::p526::{Medium, Params};
use rustler::{Atom, Binary, Env, NewBinary, NifMap, Term};

use crate::{atoms, err, ok};

/// Grids above this many pixels are refused: about 60 × 60 km at 1 arcsec.
const MAX_PIXELS: usize = 4_000_000;

/// `coverage.json`, decoded by `Station.Coverage`.
#[derive(NifMap)]
pub struct Model {
    rows: usize,
    cols: usize,
    transform: Vec<f64>,
    water_level_m: f64,
    h_rx_m: f64,
    freq_hz: f64,
    k_factor: f64,
    profile_step_m: f64,
    max_range_m: f64,
    rx_ground: String,
    vertical: bool,
    water_medium: Vec<f64>,
    land_medium: Vec<f64>,
    covered_max_loss_db: f64,
    marginal_max_loss_db: f64,
}

#[derive(NifMap)]
pub struct Station {
    lat: f64,
    lon: f64,
    height_m: f64,
    above_water: bool,
}

fn medium(v: &[f64]) -> Option<Medium> {
    match *v {
        [permittivity, conductivity] => Some(Medium {
            permittivity,
            conductivity,
        }),
        _ => None,
    }
}

/// Band per pixel: 0 none, 1 estimated marginal, 2 estimated covered.
fn bands(dem_le_f32: &[u8], water_u8: &[u8], m: &Model, s: &Station) -> Result<Vec<u8>, Atom> {
    let n = m
        .rows
        .checked_mul(m.cols)
        .filter(|&n| n > 0 && n <= MAX_PIXELS)
        .ok_or_else(atoms::too_long)?;
    if dem_le_f32.len() != n.saturating_mul(4) || water_u8.len() != n {
        return Err(atoms::bad_length());
    }
    let heights: Vec<f64> = dem_le_f32
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f64::from(f32::from_le_bytes(*b)))
        .collect();
    let water: Vec<bool> = water_u8.iter().map(|&w| w != 0).collect();
    let [px_lon, west, px_lat, north] =
        <[f64; 4]>::try_from(m.transform.as_slice()).map_err(|_| atoms::bad_field())?;
    let dem = Dem {
        heights: &heights,
        water: &water,
        rows: m.rows,
        cols: m.cols,
        a: px_lon,
        c: west,
        e: px_lat,
        f: north,
        water_level: m.water_level_m,
    };
    // The DEM's own grid (spec 12.2): pixel corners are the transform's.
    let grid = Grid {
        west,
        north,
        dlon: px_lon,
        dlat: -px_lat,
        width: m.cols,
        height: m.rows,
    };
    let rx_ground = match m.rx_ground.as_str() {
        "dem" => RxGround::Dem,
        "water_level" => RxGround::WaterLevel,
        _ => return Err(atoms::bad_field()),
    };
    let params = Params {
        freq_hz: m.freq_hz,
        k_factor: m.k_factor,
        water: medium(&m.water_medium).ok_or_else(atoms::bad_field)?,
        land: medium(&m.land_medium).ok_or_else(atoms::bad_field)?,
        vertical: m.vertical,
    };
    let raster = Raster {
        profile_step_m: m.profile_step_m,
        max_range_m: m.max_range_m,
        rx_ground,
    };
    let site = Site {
        lat: s.lat,
        lon: s.lon,
        antenna_height_m: s.height_m,
        above_water: s.above_water,
    };
    let planes = grid::site_pathloss(&dem, &grid, &water, &site, &[m.h_rx_m], &params, &raster)
        .map_err(|e| match e {
            Error::Shape => atoms::bad_length(),
            Error::SiteOutsideDem => atoms::out_of_range(),
            Error::BadGeometry => atoms::bad_field(),
        })?;
    let loss = planes.into_iter().next().unwrap_or_default();
    Ok(loss
        .iter()
        // Covered is within marginal, so this counts 2, 1 or 0; NaN (not water, out of range) is 0.
        .map(|&l| u8::from(l <= m.covered_max_loss_db) + u8::from(l <= m.marginal_max_loss_db))
        .collect())
}

/// `{:ok, bands}` with one byte per DEM pixel, row-major from the north-west,
/// or `{:error, reason}`: `:too_long` (grid too large), `:bad_length` (arrays
/// against the shape), `:bad_field` (a parameter), `:out_of_range` (site outside the DEM).
#[rustler::nif(schedule = "DirtyCpu")]
#[allow(clippy::needless_pass_by_value)] // decoded terms, owned by rustler
fn coverage_bands<'a>(
    env: Env<'a>,
    dem: Binary<'a>,
    water: Binary<'a>,
    model: Model,
    station: Station,
) -> Term<'a> {
    match bands(dem.as_slice(), water.as_slice(), &model, &station) {
        Ok(v) => {
            let mut out = NewBinary::new(env, v.len());
            out.as_mut_slice().copy_from_slice(&v);
            ok(env, Binary::from(out))
        }
        Err(a) => err(env, a),
    }
}
