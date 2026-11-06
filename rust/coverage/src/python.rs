//! The `python` build: `beacon_coverage.site_pathloss` for `analysis/` (spec 12.2).
//! Arrays cross without copies on the way in; the result planes are new arrays.

use numpy::{PyArray2, PyReadonlyArray2, PyUntypedArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::grid::{self, Dem, Error, Grid, Raster, RxGround, Site};
use crate::p526::{Medium, Params};

fn err(e: Error) -> PyErr {
    PyValueError::new_err(match e {
        Error::Shape => "array shapes do not match",
        Error::SiteOutsideDem => "site lies outside the DEM",
        Error::BadGeometry => "degenerate grid, transform or profile step",
    })
}

fn slice<'a, T: numpy::Element>(a: &'a PyReadonlyArray2<'_, T>, what: &str) -> PyResult<&'a [T]> {
    a.as_slice()
        .map_err(|_| PyValueError::new_err(format!("{what} must be C-contiguous")))
}

/// Path loss (dB) from a site to every `target` pixel of the grid, one
/// (height, width) array per rider height; NaN elsewhere. See `model.site_pathloss`.
#[pyfunction]
#[pyo3(signature = (
    *, heights, water, transform, water_level, grid, target, site, h_rx_m,
    freq_hz, k_factor, water_medium, land_medium, vertical, profile_step_m, max_range_m, rx_ground,
))]
#[allow(clippy::too_many_arguments, clippy::needless_pass_by_value)] // keyword arguments from Python, owned by pyo3
fn site_pathloss<'py>(
    py: Python<'py>,
    heights: PyReadonlyArray2<'py, f64>,
    water: PyReadonlyArray2<'py, bool>,
    transform: (f64, f64, f64, f64),
    water_level: f64,
    grid: (f64, f64, f64, f64, usize, usize),
    target: PyReadonlyArray2<'py, bool>,
    site: (f64, f64, f64, bool),
    h_rx_m: Vec<f64>,
    freq_hz: f64,
    k_factor: f64,
    water_medium: (f64, f64),
    land_medium: (f64, f64),
    vertical: bool,
    profile_step_m: f64,
    max_range_m: f64,
    rx_ground: &str,
) -> PyResult<Vec<Bound<'py, PyArray2<f64>>>> {
    let [rows, cols] = <[usize; 2]>::try_from(heights.shape()).map_err(|_| err(Error::Shape))?;
    let (a, c, e, f) = transform;
    let dem = Dem {
        heights: slice(&heights, "heights")?,
        water: slice(&water, "water")?,
        rows,
        cols,
        a,
        c,
        e,
        f,
        water_level,
    };
    let (west, north, dlon, dlat, width, height) = grid;
    let grid = Grid {
        west,
        north,
        dlon,
        dlat,
        width,
        height,
    };
    let (lat, lon, antenna_height_m, above_water) = site;
    let medium = |(permittivity, conductivity)| Medium {
        permittivity,
        conductivity,
    };
    let params = Params {
        freq_hz,
        k_factor,
        water: medium(water_medium),
        land: medium(land_medium),
        vertical,
    };
    let rx_ground = match rx_ground {
        "dem" => RxGround::Dem,
        "water_level" => RxGround::WaterLevel,
        other => {
            return Err(PyValueError::new_err(format!(
                "rx_ground {other:?}: \"dem\" or \"water_level\""
            )));
        }
    };
    let raster = Raster {
        profile_step_m,
        max_range_m,
        rx_ground,
    };
    let planes = grid::site_pathloss(
        &dem,
        &grid,
        slice(&target, "target")?,
        &Site {
            lat,
            lon,
            antenna_height_m,
            above_water,
        },
        &h_rx_m,
        &params,
        &raster,
    )
    .map_err(err)?;
    planes
        .into_iter()
        .map(|p| {
            let rows: Vec<Vec<f64>> = p.chunks(width.max(1)).map(<[f64]>::to_vec).collect();
            PyArray2::from_vec2(py, &rows).map_err(|e| PyValueError::new_err(e.to_string()))
        })
        .collect()
}

#[pymodule]
fn beacon_coverage(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(site_pathloss, m)?)
}
