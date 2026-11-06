//! Free space plus ITU-R P.526-15 §4.5 delta-Bullington diffraction, as written
//! out in ITU-R P.452-17 §4.2.1–4.2.3 and §5.1.6.3 (ADR 0040):
//!
//! `L = Lbfs + Lbulla + max(Ldsph − Lbulls, 0)`
//!
//! A port of `analysis/radio_coverage/p526.py`, the reference, one path at a
//! time. Expressions keep the reference's order so results agree to the last
//! bits; `spec/test-vectors/coverage-v0.json` checks it. Units follow the
//! Recommendations: distances in km, heights in m above sea level.

use core::f64::consts::PI;

const C: f64 = 299_792_458.0;
const EARTH_RADIUS_KM: f64 = 6371.0;

/// Electrical ground constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medium {
    pub permittivity: f64,
    /// S/m.
    pub conductivity: f64,
}

/// Model parameters shared by every path of a raster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub freq_hz: f64,
    /// Effective Earth radius factor.
    pub k_factor: f64,
    pub water: Medium,
    pub land: Medium,
    /// Vertical polarisation (otherwise horizontal).
    pub vertical: bool,
}

/// One path: `di`, `hi` are the interior points, same length.
#[derive(Clone, Copy, Debug)]
pub struct Path<'a> {
    /// Path length, km.
    pub d: f64,
    /// Interior distances from the transmitter, km.
    pub di: &'a [f64],
    /// Interior ground heights, m.
    pub hi: &'a [f64],
    /// Ground height at the transmitter and the receiver, m.
    pub h1: f64,
    pub hn: f64,
    /// Antenna heights above sea level, m.
    pub hts: f64,
    pub hrs: f64,
    /// Fraction of the path over water.
    pub omega: f64,
}

/// `np.clip`: NaN stays NaN (`f64::clamp` would too, but can panic).
fn clip(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// `np.maximum` / `np.minimum` propagate NaN; `f64::max` / `min` ignore it.
fn maximum(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

fn minimum(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// `np.max` over a row: NaN if any element is NaN, −∞ for an empty row.
fn max_of(it: impl Iterator<Item = f64>) -> f64 {
    it.fold(f64::NEG_INFINITY, maximum)
}

/// `np.nan_to_num`.
fn nan_to_num(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else if x == f64::INFINITY {
        f64::MAX
    } else if x == f64::NEG_INFINITY {
        f64::MIN
    } else {
        x
    }
}

/// Free-space basic transmission loss (P.525).
#[must_use]
pub fn fspl_db(d_km: f64, f_ghz: f64) -> f64 {
    92.4 + 20.0 * f_ghz.log10() + 20.0 * maximum(d_km, 1e-6).log10()
}

/// J(ν) of P.526 eq. (31) / P.452 eq. (12); zero for ν ≤ −0.78 (and NaN).
#[must_use]
pub fn knife_edge_j(nu: f64) -> f64 {
    if nu > -0.78 {
        6.9 + 20.0 * (((nu - 0.1).powi(2) + 1.0).sqrt() + nu - 0.1).log10()
    } else {
        0.0
    }
}

/// Bullington diffraction loss Lbull (P.452-17 eqs. 14–22). `hi` is `None` for
/// the smooth profile (all zeros).
fn bullington(
    d: f64,
    di: &[f64],
    hi: Option<&[f64]>,
    hts: f64,
    hrs: f64,
    lam_m: f64,
    ae_km: f64,
) -> f64 {
    if di.is_empty() {
        return 0.0;
    }
    let ce = 1.0 / ae_km;
    let height = |k: usize| hi.and_then(|h| h.get(k).copied()).unwrap_or(0.0);
    let hc = |k: usize, x: f64| height(k) + 500.0 * ce * x * (d - x);
    let stim = max_of(di.iter().enumerate().map(|(k, &x)| (hc(k, x) - hts) / x));
    let s_tr = (hrs - hts) / d;
    let luc = if stim < s_tr {
        // Line of sight: the highest diffraction parameter.
        let nu_max = max_of(di.iter().enumerate().map(|(k, &x)| {
            (hc(k, x) - (hts * (d - x) + hrs * x) / d) * (0.002 * d / (lam_m * x * (d - x))).sqrt()
        }));
        knife_edge_j(nu_max)
    } else {
        // Transhorizon: the single Bullington point.
        let srim = max_of(
            di.iter()
                .enumerate()
                .map(|(k, &x)| (hc(k, x) - hrs) / (d - x)),
        );
        let dbp = clip((hrs - hts + srim * d) / (stim + srim), 1e-9, d - 1e-9);
        let nu_b = (hts + stim * dbp - (hts * (d - dbp) + hrs * dbp) / d)
            * (0.002 * d / (lam_m * dbp * (d - dbp))).sqrt();
        knife_edge_j(nu_b)
    };
    luc + (1.0 - (-luc / 6.0).exp()) * (10.0 + 0.02 * d)
}

/// First-term spherical-Earth diffraction for one ground type (P.452 eqs. 30–38).
#[allow(clippy::too_many_arguments)] // the Recommendation's own argument list
fn ldft_one(adft: f64, d: f64, hte: f64, hre: f64, f_ghz: f64, m: Medium, vertical: bool) -> f64 {
    let (eps, sigma) = (m.permittivity, m.conductivity);
    let kh = 0.036
        * (adft * f_ghz).powf(-1.0 / 3.0)
        * ((eps - 1.0).powi(2) + (18.0 * sigma / f_ghz).powi(2)).powf(-0.25);
    let k = if vertical {
        kh * (eps.powi(2) + (18.0 * sigma / f_ghz).powi(2)).sqrt()
    } else {
        kh
    };
    let beta =
        (1.0 + 1.6 * k.powi(2) + 0.67 * k.powi(4)) / (1.0 + 4.5 * k.powi(2) + 1.53 * k.powi(4));
    let x = 21.88 * beta * (f_ghz / adft.powi(2)).powf(1.0 / 3.0) * d;
    let y = 0.9575 * beta * (f_ghz.powi(2) / adft).powf(1.0 / 3.0);
    let fx = if x >= 1.6 {
        11.0 + 10.0 * x.log10() - 17.6 * x
    } else {
        -20.0 * x.log10() - 5.6488 * x.powf(1.425)
    };
    let g = |height: f64| {
        let b = beta * y * height;
        let gy = if b > 2.0 {
            let e = maximum(b - 1.1, 1e-12);
            17.6 * e.sqrt() - 5.0 * e.log10() - 8.0
        } else {
            20.0 * (b + 0.1 * b.powi(3)).log10()
        };
        maximum(gy, 2.0 + 20.0 * k.log10())
    };
    -fx - g(hte) - g(hre)
}

/// Ldft = ω Ldft(water) + (1 − ω) Ldft(land) (P.452 eq. 29).
fn ldft(adft: f64, d: f64, hte: f64, hre: f64, f_ghz: f64, omega: f64, p: &Params) -> f64 {
    let lw = ldft_one(adft, d, hte, hre, f_ghz, p.water, p.vertical);
    let ll = ldft_one(adft, d, hte, hre, f_ghz, p.land, p.vertical);
    omega * lw + (1.0 - omega) * ll
}

/// Spherical-Earth diffraction loss Ldsph (P.452-17 §4.2.2).
#[allow(clippy::too_many_arguments)] // the Recommendation's own argument list
fn spherical_earth(
    d: f64,
    hte: f64,
    hre: f64,
    lam_m: f64,
    f_ghz: f64,
    ae_km: f64,
    omega: f64,
    p: &Params,
) -> f64 {
    let hte = maximum(hte, 0.1);
    let hre = maximum(hre, 0.1);
    let dlos = (2.0 * ae_km).sqrt() * ((0.001 * hte).sqrt() + (0.001 * hre).sqrt());
    if d >= dlos {
        return ldft(ae_km, d, hte, hre, f_ghz, omega, p);
    }
    let c = (hte - hre) / (hte + hre);
    let m = 250.0 * d.powi(2) / (ae_km * (hte + hre));
    let arg = clip(1.5 * c * (3.0 * m / (m + 1.0).powi(3)).sqrt(), -1.0, 1.0);
    let b = 2.0 * ((m + 1.0) / (3.0 * m)).sqrt() * (PI / 3.0 + arg.acos() / 3.0).cos();
    let dse1 = d * (1.0 + b) / 2.0;
    let dse2 = d - dse1;
    let hse = ((hte - 500.0 * dse1.powi(2) / ae_km) * dse2
        + (hre - 500.0 * dse2.powi(2) / ae_km) * dse1)
        / d;
    let hreq = 17.456 * maximum(dse1 * dse2 * lam_m / d, 1e-12).sqrt();
    let aem = 500.0 * (d / (hte.sqrt() + hre.sqrt())).powi(2);
    let l_em = ldft(aem, d, hte, hre, f_ghz, omega, p);
    if hse > hreq || l_em < 0.0 {
        0.0
    } else {
        (1.0 - hse / hreq) * l_em
    }
}

/// Smooth-Earth surface heights (hstd, hsrd) at the path ends (P.452-17 §5.1.6.3, eqs. 162–170).
fn smooth_surface(path: &Path) -> (f64, f64) {
    let Path {
        d,
        di,
        hi,
        h1,
        hn,
        hts,
        hrs,
        ..
    } = *path;
    // Trapezoids over (0, h1), the interior points, (d, hn).
    let points = || {
        core::iter::once((0.0, h1))
            .chain(di.iter().copied().zip(hi.iter().copied()))
            .chain(core::iter::once((d, hn)))
    };
    let (mut v1, mut v2) = (0.0, 0.0);
    for ((x0, y0), (x1, y1)) in points().zip(points().skip(1)) {
        let dd = x1 - x0;
        v1 += dd * (y1 + y0);
        v2 += dd * (y1 * (2.0 * x1 + x0) + y0 * (x1 + 2.0 * x0));
    }
    let hst = (2.0 * v1 * d - v2) / d.powi(2);
    let hsr = (v2 - v1 * d) / d.powi(2);
    let (hstp, hsrp) = if di.is_empty() {
        (hst, hsr)
    } else {
        let hob = |x: f64, h: f64| h - (hts * (d - x) + hrs * x) / d;
        let pts = || di.iter().copied().zip(hi.iter().copied());
        let hobs = max_of(pts().map(|(x, h)| hob(x, h)));
        let aobt = max_of(pts().map(|(x, h)| hob(x, h) / x));
        let aobr = max_of(pts().map(|(x, h)| hob(x, h) / (d - x)));
        let gt = aobt / (aobt + aobr);
        let gr = aobr / (aobt + aobr);
        if hobs > 0.0 {
            (hst - hobs * nan_to_num(gt), hsr - hobs * nan_to_num(gr))
        } else {
            (hst, hsr)
        }
    };
    (minimum(hstp, h1), minimum(hsrp, hn))
}

/// Diffraction loss Ld = Lbulla + max(Ldsph − Lbulls, 0) (P.452-17 §4.2.3).
#[must_use]
pub fn delta_bullington(path: &Path, p: &Params) -> f64 {
    let lam = C / p.freq_hz;
    let f_ghz = p.freq_hz / 1e9;
    let ae = EARTH_RADIUS_KM * p.k_factor;
    let l_bulla = bullington(path.d, path.di, Some(path.hi), path.hts, path.hrs, lam, ae);
    let (hstd, hsrd) = smooth_surface(path);
    let hts_p = path.hts - hstd;
    let hrs_p = path.hrs - hsrd;
    let l_bulls = bullington(path.d, path.di, None, hts_p, hrs_p, lam, ae);
    let l_dsph = spherical_earth(path.d, hts_p, hrs_p, lam, f_ghz, ae, path.omega, p);
    l_bulla + maximum(l_dsph - l_bulls, 0.0)
}

/// Median basic transmission loss in dB: free space plus delta-Bullington.
/// `di` and `hi` of different lengths are cut to the shorter.
#[must_use]
pub fn path_loss_db(path: &Path, p: &Params) -> f64 {
    let n = path.di.len().min(path.hi.len());
    let path = Path {
        di: path.di.get(..n).unwrap_or(&[]),
        hi: path.hi.get(..n).unwrap_or(&[]),
        ..*path
    };
    fspl_db(path.d, p.freq_hz / 1e9) + delta_bullington(&path, p)
}
