"""Terrain-aware median path loss: free space plus delta-Bullington diffraction.

Implements the diffraction model of ITU-R P.526-15 section 4.5 (Bullington
over the actual profile, corrected by the spherical-Earth term), in the form
written out in ITU-R P.452-17 sections 4.2.1–4.2.3 and 5.1.6.3:

    L = Lbfs + Lbulla + max(Ldsph - Lbulls, 0)

- ``Lbulla``: Bullington loss over the real terrain profile.
- ``Lbulls``: Bullington loss over a smooth (zero-height) profile with the
  antenna heights taken above the least-squares smooth-Earth surface.
- ``Ldsph``: spherical-Earth diffraction loss (first term of the residue
  series) for those same effective heights, over a water/land mix.

The spherical-Earth term is what makes low rider antennas (0.3 m above the
water) behave like the two-ray / plane-earth case rather than free space.
All functions are vectorised over a batch of paths: arrays have shape
``(B,)`` per path or ``(B, N)`` per interior profile point.

Units follow the Recommendations: distances in km, heights in m above sea
level, frequency in GHz for the spherical-Earth formulas, wavelength in m.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np

C = 299_792_458.0
EARTH_RADIUS_KM = 6371.0


def fspl_db(d_km, f_ghz):
    """Free-space basic transmission loss (P.525): 92.4 + 20 log f + 20 log d."""
    d_km = np.maximum(np.asarray(d_km, dtype=float), 1e-6)
    return 92.4 + 20.0 * np.log10(f_ghz) + 20.0 * np.log10(d_km)


def knife_edge_j(nu):
    """J(ν) of P.526 eq. (31) / P.452 eq. (12); zero for ν ≤ -0.78."""
    nu = np.asarray(nu, dtype=float)
    out = np.zeros_like(nu)
    m = nu > -0.78
    v = nu[m]
    out[m] = 6.9 + 20.0 * np.log10(np.sqrt((v - 0.1) ** 2 + 1.0) + v - 0.1)
    return out


def bullington(d, di, hi, hts, hrs, lam_m, ae_km):
    """Bullington diffraction loss Lbull (P.452-17 eqs. 14–22).

    d: (B,) path length km; di, hi: (B, N) interior distances km and heights m;
    hts, hrs: (B,) antenna heights m amsl.
    """
    d = np.asarray(d, dtype=float)
    if di.shape[1] == 0:
        return np.zeros_like(d)
    ce = 1.0 / ae_km
    dd = d[:, None]
    curv = 500.0 * ce * di * (dd - di)
    hc = hi + curv
    stim = np.max((hc - hts[:, None]) / di, axis=1)
    s_tr = (hrs - hts) / d
    los = stim < s_tr

    with np.errstate(invalid="ignore", divide="ignore"):
        # Case 1: line of sight — highest diffraction parameter.
        nu = (hc - (hts[:, None] * (dd - di) + hrs[:, None] * di) / dd) * np.sqrt(0.002 * dd / (lam_m * di * (dd - di)))
        nu_max = np.max(nu, axis=1)
        # Case 2: transhorizon — single Bullington point.
        srim = np.max((hc - hrs[:, None]) / (dd - di), axis=1)
        dbp = (hrs - hts + srim * d) / (stim + srim)
        dbp = np.clip(dbp, 1e-9, d - 1e-9)
        nu_b = (hts + stim * dbp - (hts * (d - dbp) + hrs * dbp) / d) * np.sqrt(0.002 * d / (lam_m * dbp * (d - dbp)))
    luc = np.where(los, knife_edge_j(nu_max), knife_edge_j(nu_b))
    return luc + (1.0 - np.exp(-luc / 6.0)) * (10.0 + 0.02 * d)


def _ldft_one(adft, d, hte, hre, f_ghz, eps, sigma, vertical: bool):
    """First-term spherical-Earth diffraction for one ground type (P.452 eqs. 30–38)."""
    kh = 0.036 * (adft * f_ghz) ** (-1.0 / 3.0) * ((eps - 1.0) ** 2 + (18.0 * sigma / f_ghz) ** 2) ** -0.25
    k = kh * np.sqrt(eps**2 + (18.0 * sigma / f_ghz) ** 2) if vertical else kh
    beta = (1 + 1.6 * k**2 + 0.67 * k**4) / (1 + 4.5 * k**2 + 1.53 * k**4)
    x = 21.88 * beta * (f_ghz / adft**2) ** (1.0 / 3.0) * d
    y = 0.9575 * beta * (f_ghz**2 / adft) ** (1.0 / 3.0)
    with np.errstate(invalid="ignore", divide="ignore"):
        fx = np.where(x >= 1.6, 11.0 + 10.0 * np.log10(x) - 17.6 * x, -20.0 * np.log10(x) - 5.6488 * x**1.425)

        def g(height):
            b = beta * y * height
            gy = np.where(
                b > 2.0,
                17.6 * np.sqrt(np.maximum(b - 1.1, 1e-12)) - 5.0 * np.log10(np.maximum(b - 1.1, 1e-12)) - 8.0,
                20.0 * np.log10(b + 0.1 * b**3),
            )
            return np.maximum(gy, 2.0 + 20.0 * np.log10(k))

        return -fx - g(hte) - g(hre)


def ldft(adft, d, hte, hre, f_ghz, omega, water, land, vertical=True):
    """Ldft = ω Ldft(water) + (1 − ω) Ldft(land) (P.452 eq. 29)."""
    lw = _ldft_one(adft, d, hte, hre, f_ghz, water[0], water[1], vertical)
    ll = _ldft_one(adft, d, hte, hre, f_ghz, land[0], land[1], vertical)
    return omega * lw + (1.0 - omega) * ll


def spherical_earth(d, hte, hre, lam_m, f_ghz, ae_km, omega, water, land, vertical=True):
    """Spherical-Earth diffraction loss Ldsph (P.452-17 section 4.2.2)."""
    d = np.asarray(d, dtype=float)
    hte = np.maximum(np.asarray(hte, dtype=float), 0.1)
    hre = np.maximum(np.asarray(hre, dtype=float), 0.1)
    dlos = np.sqrt(2.0 * ae_km) * (np.sqrt(0.001 * hte) + np.sqrt(0.001 * hre))
    beyond = ldft(ae_km, d, hte, hre, f_ghz, omega, water, land, vertical)

    c = (hte - hre) / (hte + hre)
    m = 250.0 * d**2 / (ae_km * (hte + hre))
    arg = np.clip(1.5 * c * np.sqrt(3.0 * m / (m + 1.0) ** 3), -1.0, 1.0)
    b = 2.0 * np.sqrt((m + 1.0) / (3.0 * m)) * np.cos(np.pi / 3.0 + np.arccos(arg) / 3.0)
    dse1 = d * (1.0 + b) / 2.0
    dse2 = d - dse1
    hse = ((hte - 500.0 * dse1**2 / ae_km) * dse2 + (hre - 500.0 * dse2**2 / ae_km) * dse1) / d
    hreq = 17.456 * np.sqrt(np.maximum(dse1 * dse2 * lam_m / d, 1e-12))
    aem = 500.0 * (d / (np.sqrt(hte) + np.sqrt(hre))) ** 2
    l_em = ldft(aem, d, hte, hre, f_ghz, omega, water, land, vertical)
    within = np.where(hse > hreq, 0.0, np.where(l_em < 0.0, 0.0, (1.0 - hse / hreq) * l_em))
    return np.where(d >= dlos, beyond, within)


def smooth_surface(d, di, hi, h1, hn, hts, hrs):
    """Smooth-Earth surface heights (hstd, hsrd) at the path ends for the
    diffraction model (P.452-17 section 5.1.6.3, eqs. 162–170)."""
    b = d.shape[0]
    zeros = np.zeros((b, 1))
    dist = np.concatenate([zeros, di, d[:, None]], axis=1)
    h = np.concatenate([h1[:, None], hi, hn[:, None]], axis=1)
    dd = np.diff(dist, axis=1)
    v1 = np.sum(dd * (h[:, 1:] + h[:, :-1]), axis=1)
    v2 = np.sum(
        dd * (h[:, 1:] * (2 * dist[:, 1:] + dist[:, :-1]) + h[:, :-1] * (dist[:, 1:] + 2 * dist[:, :-1])), axis=1
    )
    hst = (2.0 * v1 * d - v2) / d**2
    hsr = (v2 - v1 * d) / d**2
    if di.shape[1] > 0:
        hob_i = hi - (hts[:, None] * (d[:, None] - di) + hrs[:, None] * di) / d[:, None]
        hobs = np.max(hob_i, axis=1)
        aobt = np.max(hob_i / di, axis=1)
        aobr = np.max(hob_i / (d[:, None] - di), axis=1)
        with np.errstate(invalid="ignore", divide="ignore"):
            gt = aobt / (aobt + aobr)
            gr = aobr / (aobt + aobr)
        obstructed = hobs > 0.0
        hstp = np.where(obstructed, hst - hobs * np.nan_to_num(gt), hst)
        hsrp = np.where(obstructed, hsr - hobs * np.nan_to_num(gr), hsr)
    else:
        hstp, hsrp = hst, hsr
    return np.minimum(hstp, h1), np.minimum(hsrp, hn)


@dataclass(frozen=True)
class Medium:
    """Electrical ground constants (relative permittivity, conductivity S/m)."""

    permittivity: float
    conductivity: float

    def pair(self) -> tuple[float, float]:
        return (self.permittivity, self.conductivity)


def delta_bullington(
    d,
    di,
    hi,
    h1,
    hn,
    hts,
    hrs,
    f_hz,
    k_factor=4.0 / 3.0,
    omega=None,
    water=Medium(80.0, 0.01),
    land=Medium(22.0, 0.003),
    vertical=True,
):
    """Diffraction loss Ld = Lbulla + max(Ldsph − Lbulls, 0) (P.452-17 section 4.2.3).

    d (B,) km; di, hi (B, N) interior points; h1, hn (B,) ground heights at the
    ends; hts, hrs (B,) antenna heights amsl; omega (B,) fraction over water.
    """
    d = np.asarray(d, dtype=float)
    lam = C / f_hz
    f_ghz = f_hz / 1e9
    ae = EARTH_RADIUS_KM * k_factor
    if omega is None:
        omega = np.ones_like(d)
    l_bulla = bullington(d, di, hi, hts, hrs, lam, ae)
    hstd, hsrd = smooth_surface(d, di, hi, h1, hn, hts, hrs)
    hts_p = hts - hstd
    hrs_p = hrs - hsrd
    l_bulls = bullington(d, di, np.zeros_like(hi), hts_p, hrs_p, lam, ae)
    l_dsph = spherical_earth(d, hts_p, hrs_p, lam, f_ghz, ae, omega, water.pair(), land.pair(), vertical)
    return l_bulla + np.maximum(l_dsph - l_bulls, 0.0)


def path_loss_db(d, di, hi, h1, hn, hts, hrs, f_hz, **kw):
    """Median basic transmission loss: free space + delta-Bullington diffraction."""
    return fspl_db(d, f_hz / 1e9) + delta_bullington(d, di, hi, h1, hn, hts, hrs, f_hz, **kw)
