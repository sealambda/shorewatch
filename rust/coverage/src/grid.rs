//! Path loss from one site to every target pixel of a grid: a port of
//! `site_pathloss` in `analysis/radio_coverage/model.py` (spec 12.2, Profiles).

use crate::p526::{self, Params, Path};

const EARTH_RADIUS_M: f64 = 6_371_008.8;

/// Why a raster was not computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// An array's length does not match its stated shape.
    Shape,
    /// The site lies outside the DEM.
    SiteOutsideDem,
    /// A size, step or transform that makes no grid (zero, negative or not finite).
    BadGeometry,
}

/// A north-up DEM in EPSG:4326, row-major, with its water mask.
#[derive(Clone, Copy, Debug)]
pub struct Dem<'a> {
    /// Heights, m; NaN already filled (with the water level, as the reference does).
    pub heights: &'a [f64],
    /// Inside the water polygon, same shape.
    pub water: &'a [bool],
    pub rows: usize,
    pub cols: usize,
    /// Affine `lon = c + a·col`, `lat = f + e·row` of pixel corners (e < 0).
    pub a: f64,
    pub c: f64,
    pub e: f64,
    pub f: f64,
    /// Median DEM height inside the water polygon, m.
    pub water_level: f64,
}

/// The output grid: (west, north) is the upper-left corner of the upper-left pixel.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub west: f64,
    pub north: f64,
    pub dlon: f64,
    pub dlat: f64,
    pub width: usize,
    pub height: usize,
}

/// Where the receiver's ground is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RxGround {
    /// The DEM at the pixel.
    Dem,
    /// The spot's water level.
    WaterLevel,
}

/// The station.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub lat: f64,
    pub lon: f64,
    /// Antenna height, m, above the DEM surface or, with `above_water`, above the water level.
    pub antenna_height_m: f64,
    pub above_water: bool,
}

/// Raster settings beyond the path model.
#[derive(Clone, Copy, Debug)]
pub struct Raster {
    pub profile_step_m: f64,
    pub max_range_m: f64,
    pub rx_ground: RxGround,
}

/// `min(ground, antenna)`; the reference's `np.minimum`.
fn minimum_ground(ground: f64, antenna: f64) -> f64 {
    if ground.is_nan() || antenna.is_nan() {
        f64::NAN
    } else {
        ground.min(antenna)
    }
}

fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let h = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.clamp(0.0, 1.0).sqrt().asin()
}

/// Index of `x` clamped to `0..n` (`n > 0`).
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn clamp_index(x: f64, n: usize) -> usize {
    // Saturating float-to-int cast: negative and NaN give 0, huge gives usize::MAX.
    (x.max(0.0) as usize).min(n.saturating_sub(1))
}

impl Dem<'_> {
    fn check(&self) -> Result<(), Error> {
        let n = self.rows.checked_mul(self.cols).ok_or(Error::Shape)?;
        if self.heights.len() != n || self.water.len() != n {
            return Err(Error::Shape);
        }
        let finite = [self.a, self.c, self.e, self.f, self.water_level]
            .iter()
            .all(|v| v.is_finite());
        if n == 0 || !finite || self.a == 0.0 || self.e == 0.0 {
            return Err(Error::BadGeometry);
        }
        Ok(())
    }

    /// Fractional (row, col) of a point, pixel centres at integers (the reference's `_rc`).
    fn rc(&self, lat: f64, lon: f64) -> (f64, f64) {
        let col = lon / self.a - self.c / self.a;
        let row = lat / self.e - self.f / self.e;
        (row - 0.5, col - 0.5)
    }

    fn at(&self, r: usize, c: usize) -> f64 {
        r.checked_mul(self.cols)
            .and_then(|i| i.checked_add(c))
            .and_then(|i| self.heights.get(i))
            .copied()
            .unwrap_or(f64::NAN)
    }

    /// Bilinear height, edges clamped (`map_coordinates(order=1, mode="nearest")`).
    #[allow(clippy::cast_precision_loss)]
    fn height(&self, lat: f64, lon: f64) -> f64 {
        let (r, c) = self.rc(lat, lon);
        let (r0, c0) = (r.floor(), c.floor());
        let (fr, fc) = (r - r0, c - c0);
        let (ra, rb) = (clamp_index(r0, self.rows), clamp_index(r0 + 1.0, self.rows));
        let (ca, cb) = (clamp_index(c0, self.cols), clamp_index(c0 + 1.0, self.cols));
        let top = self.at(ra, ca) * (1.0 - fc) + self.at(ra, cb) * fc;
        let bottom = self.at(rb, ca) * (1.0 - fc) + self.at(rb, cb) * fc;
        top * (1.0 - fr) + bottom * fr
    }

    /// Nearest pixel of the water mask, halves rounded up, edges clamped (`order=0`).
    fn is_water(&self, lat: f64, lon: f64) -> bool {
        let (r, c) = self.rc(lat, lon);
        let (r, c) = (
            clamp_index((r + 0.5).floor(), self.rows),
            clamp_index((c + 0.5).floor(), self.cols),
        );
        r.checked_mul(self.cols)
            .and_then(|i| i.checked_add(c))
            .and_then(|i| self.water.get(i))
            .copied()
            .unwrap_or(false)
    }

    #[allow(clippy::cast_precision_loss)]
    fn contains(&self, lat: f64, lon: f64) -> bool {
        let (r, c) = self.rc(lat, lon);
        (0.0..=(self.rows as f64 - 1.0)).contains(&r)
            && (0.0..=(self.cols as f64 - 1.0)).contains(&c)
    }
}

/// Path loss in dB from `site` to every pixel of `grid` where `target` is set,
/// one slice per rider antenna height in `h_rx_m`, row-major; NaN elsewhere,
/// beyond `max_range_m` and within 1 m of the site.
///
/// # Errors
/// [`Error::Shape`] if `target` or the DEM arrays do not match their shapes,
/// [`Error::BadGeometry`] for a degenerate grid or step, [`Error::SiteOutsideDem`].
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn site_pathloss(
    dem: &Dem,
    grid: &Grid,
    target: &[bool],
    site: &Site,
    h_rx_m: &[f64],
    params: &Params,
    raster: &Raster,
) -> Result<Vec<Vec<f64>>, Error> {
    dem.check()?;
    let n_px = grid.width.checked_mul(grid.height).ok_or(Error::Shape)?;
    if target.len() != n_px {
        return Err(Error::Shape);
    }
    if !(raster.profile_step_m > 0.0
        && raster.profile_step_m.is_finite()
        && grid.dlon > 0.0
        && grid.dlat > 0.0)
    {
        return Err(Error::BadGeometry);
    }
    if !dem.contains(site.lat, site.lon) {
        return Err(Error::SiteOutsideDem);
    }
    let mut out: Vec<Vec<f64>> = h_rx_m.iter().map(|_| vec![f64::NAN; n_px]).collect();
    // Above the water, the ground under the mast is clamped to the antenna, so a
    // 30 m DSM pixel on a cliff never buries it (spec 12.2, Site height reference).
    let (g_site, hts) = if site.above_water {
        let hts = dem.water_level + site.antenna_height_m;
        (minimum_ground(dem.height(site.lat, site.lon), hts), hts)
    } else {
        let g = dem.height(site.lat, site.lon);
        (g, g + site.antenna_height_m)
    };
    let (mut di, mut hi) = (Vec::new(), Vec::new());
    let cells = (0..grid.height).flat_map(|r| (0..grid.width).map(move |c| (r, c)));
    for (i, (row, col)) in cells
        .enumerate()
        .filter(|&(i, _)| target.get(i) == Some(&true))
    {
        let plat = grid.north - (row as f64 + 0.5) * grid.dlat;
        let plon = grid.west + (col as f64 + 0.5) * grid.dlon;
        let dist_m = haversine_m(site.lat, site.lon, plat, plon);
        if !(dist_m <= raster.max_range_m && dist_m > 1.0) {
            continue;
        }
        // max(1, ceil(d / step) − 1) interior points (spec 12.2, Profiles); the
        // saturating cast is bounded by max_range_m / step in practice.
        let n = ((dist_m / raster.profile_step_m).ceil() as usize)
            .saturating_sub(1)
            .max(1);
        let d_km = dist_m / 1000.0;
        let (mut water_pts, denom) = (0_usize, n as f64 + 1.0);
        di.clear();
        hi.clear();
        for k in 1..=n {
            let t = k as f64 / denom;
            let qlat = site.lat + t * (plat - site.lat);
            let qlon = site.lon + t * (plon - site.lon);
            hi.push(dem.height(qlat, qlon));
            water_pts = water_pts.saturating_add(usize::from(dem.is_water(qlat, qlon)));
            di.push(t * d_km);
        }
        let g_rx = match raster.rx_ground {
            RxGround::Dem => dem.height(plat, plon),
            RxGround::WaterLevel => dem.water_level,
        };
        for (h_rx, plane) in h_rx_m.iter().zip(out.iter_mut()) {
            let path = Path {
                d: d_km,
                di: &di,
                hi: &hi,
                h1: g_site,
                hn: g_rx,
                hts,
                hrs: g_rx + h_rx,
                omega: water_pts as f64 / n as f64,
            };
            if let Some(px) = plane.get_mut(i) {
                *px = p526::path_loss_db(&path, params);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::p526::Medium;

    const PARAMS: Params = Params {
        freq_hz: 869_525_000.0,
        k_factor: 4.0 / 3.0,
        water: Medium {
            permittivity: 80.0,
            conductivity: 0.01,
        },
        land: Medium {
            permittivity: 22.0,
            conductivity: 0.003,
        },
        vertical: true,
    };
    const RASTER: Raster = Raster {
        profile_step_m: 30.0,
        max_range_m: 25_000.0,
        rx_ground: RxGround::WaterLevel,
    };

    /// A flat 200 m lake, 1 arcsec pixels, 60 × 60, north-west corner at 46.2 N 9.3 E.
    fn lake() -> (Vec<f64>, Vec<bool>) {
        (vec![200.0; 3600], vec![true; 3600])
    }

    fn dem<'a>(h: &'a [f64], w: &'a [bool]) -> Dem<'a> {
        let px = 1.0 / 3600.0;
        Dem {
            heights: h,
            water: w,
            rows: 60,
            cols: 60,
            a: px,
            c: 9.3,
            e: -px,
            f: 46.2,
            water_level: 200.0,
        }
    }

    fn grid() -> Grid {
        Grid {
            west: 9.3,
            north: 46.2,
            dlon: 3.0 / 3600.0,
            dlat: 3.0 / 3600.0,
            width: 20,
            height: 20,
        }
    }

    #[test]
    fn loss_grows_with_distance_and_skips_untargeted_pixels() {
        let (h, w) = lake();
        let mut target = vec![true; 400];
        target[399] = false;
        let site = Site {
            lat: 46.2 - 10.0 / 3600.0,
            lon: 9.3 + 10.0 / 3600.0,
            antenna_height_m: 12.0,
            above_water: false,
        };
        let out = site_pathloss(
            &dem(&h, &w),
            &grid(),
            &target,
            &site,
            &[0.3, 1.8],
            &PARAMS,
            &RASTER,
        )
        .unwrap();
        assert_eq!(out.len(), 2);
        assert!(out[0][399].is_nan());
        // Along the first row, moving away from the site (column 3 holds it).
        let row: Vec<f64> = out[0][4..19].to_vec();
        assert!(row.windows(2).all(|p| p[1] > p[0]), "{row:?}");
        // A higher rider antenna never sees more loss.
        assert!(
            out[0]
                .iter()
                .zip(&out[1])
                .filter(|(a, _)| a.is_finite())
                .all(|(a, b)| b <= a)
        );
    }

    #[test]
    fn rejects_bad_inputs() {
        let (h, w) = lake();
        let site = Site {
            lat: 46.19,
            lon: 9.31,
            antenna_height_m: 12.0,
            above_water: false,
        };
        let target = vec![true; 400];
        let run = |d: &Dem, t: &[bool], s: &Site, r: &Raster| {
            site_pathloss(d, &grid(), t, s, &[0.3], &PARAMS, r)
        };
        assert_eq!(
            run(&dem(&h, &w), &target[..399], &site, &RASTER),
            Err(Error::Shape)
        );
        assert_eq!(
            run(&dem(&h[..10], &w,), &target, &site, &RASTER),
            Err(Error::Shape)
        );
        let far = Site { lat: 47.0, ..site };
        assert_eq!(
            run(&dem(&h, &w), &target, &far, &RASTER),
            Err(Error::SiteOutsideDem)
        );
        let zero = Raster {
            profile_step_m: 0.0,
            ..RASTER
        };
        assert_eq!(
            run(&dem(&h, &w), &target, &site, &zero),
            Err(Error::BadGeometry)
        );
        let flat = Dem {
            a: 0.0,
            ..dem(&h, &w)
        };
        assert_eq!(run(&flat, &target, &site, &RASTER), Err(Error::BadGeometry));
    }

    #[test]
    fn samples_like_scipy() {
        // map_coordinates(order=1 / order=0, mode="nearest") on a 3 × 4 ramp, as probed in Python.
        let h: Vec<f64> = (0..12).map(f64::from).collect();
        let w: Vec<bool> = (0..12).map(|i| i == 5).collect();
        let d = Dem {
            heights: &h,
            water: &w,
            rows: 3,
            cols: 4,
            a: 1.0,
            c: 0.0,
            e: -1.0,
            f: 0.0,
            water_level: 0.0,
        };
        // Pixel centre (r, c) lies at lat = -(r + 0.5), lon = c + 0.5.
        let at = |r: f64, c: f64| (-(r + 0.5), c + 0.5);
        let (la, lo) = at(-0.5, 3.5);
        assert_eq!(d.height(la, lo), 3.0);
        let (la, lo) = at(2.7, -1.0);
        assert_eq!(d.height(la, lo), 8.0);
        let (la, lo) = at(0.5, 0.5); // halves round up: pixel (1, 1), index 5
        assert!(d.is_water(la, lo));
        let (la, lo) = at(1.4999, 0.5);
        assert!(d.is_water(la, lo));
        let (la, lo) = at(0.5, 1.5);
        assert!(!d.is_water(la, lo));
    }
}
