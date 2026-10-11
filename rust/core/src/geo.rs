//! Geodesy helpers: the i24 lat/lon wire codec (6.2), great-circle distance
//! and bearing, and launch-zone circles (7.4).

/// Mean Earth radius (IUGG), metres.
pub const EARTH_RADIUS_M: f64 = 6_371_008.8;

const I24_MIN: i32 = -(1 << 23);
const I24_MAX: i32 = (1 << 23) - 1;
const SCALE: f64 = (1u32 << 23) as f64;

/// A WGS-84 coordinate in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    #[must_use]
    pub const fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }

    /// From u-blox 1e-7 degree integers.
    #[must_use]
    pub fn from_e7(lat_e7: i32, lon_e7: i32) -> Self {
        Self {
            lat: f64::from(lat_e7) / 1e7,
            lon: f64::from(lon_e7) / 1e7,
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "`as` saturates and maps NaN to 0, then the clamp applies"
)]
fn clamp_i24(v: f64) -> i32 {
    (libm::round(v) as i32).clamp(I24_MIN, I24_MAX)
}

/// lat → i24 = round(lat × 2^23 / 90), clamped.
#[must_use]
pub fn lat_to_i24(lat: f64) -> i32 {
    clamp_i24(lat * SCALE / 90.0)
}

/// lon → i24 = round(lon × 2^23 / 180), clamped.
#[must_use]
pub fn lon_to_i24(lon: f64) -> i32 {
    clamp_i24(lon * SCALE / 180.0)
}

#[must_use]
pub fn i24_to_lat(v: i32) -> f64 {
    f64::from(v) * 90.0 / SCALE
}

#[must_use]
pub fn i24_to_lon(v: i32) -> f64 {
    f64::from(v) * 180.0 / SCALE
}

/// Writes the low 24 bits of `v` little-endian.
pub fn write_u24_le(out: &mut [u8; 3], v: u32) {
    let b = v.to_le_bytes();
    out[0] = b[0];
    out[1] = b[1];
    out[2] = b[2];
}

#[must_use]
pub fn read_u24_le(b: &[u8; 3]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], 0])
}

/// Writes a signed 24-bit value (two's complement) little-endian.
pub fn write_i24_le(out: &mut [u8; 3], v: i32) {
    write_u24_le(out, v.cast_unsigned() & 0x00FF_FFFF);
}

/// Reads a signed 24-bit value and sign-extends it.
#[must_use]
pub fn read_i24_le(b: &[u8; 3]) -> i32 {
    let u = read_u24_le(b);
    (u << 8).cast_signed() >> 8
}

/// Haversine great-circle distance in metres.
#[must_use]
pub fn distance_m(a: LatLon, b: LatLon) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dp = p2 - p1;
    let dl = (b.lon - a.lon).to_radians();
    let s1 = libm::sin(dp / 2.0);
    let s2 = libm::sin(dl / 2.0);
    let h = s1 * s1 + libm::cos(p1) * libm::cos(p2) * s2 * s2;
    2.0 * EARTH_RADIUS_M * libm::asin(libm::sqrt(h.clamp(0.0, 1.0)))
}

/// Initial great-circle bearing from `a` to `b`, degrees in [0, 360).
#[must_use]
pub fn bearing_deg(a: LatLon, b: LatLon) -> f64 {
    let (p1, p2) = (a.lat.to_radians(), b.lat.to_radians());
    let dl = (b.lon - a.lon).to_radians();
    let y = libm::sin(dl) * libm::cos(p2);
    let x = libm::cos(p1) * libm::sin(p2) - libm::sin(p1) * libm::cos(p2) * libm::cos(dl);
    normalize_deg(libm::atan2(y, x).to_degrees())
}

/// Point reached from `p` after `dist_m` along initial bearing `bearing`.
#[must_use]
pub fn destination(p: LatLon, bearing: f64, dist_m: f64) -> LatLon {
    let d = dist_m / EARTH_RADIUS_M;
    let th = bearing.to_radians();
    let p1 = p.lat.to_radians();
    let l1 = p.lon.to_radians();
    let p2 =
        libm::asin(libm::sin(p1) * libm::cos(d) + libm::cos(p1) * libm::sin(d) * libm::cos(th));
    let l2 = l1
        + libm::atan2(
            libm::sin(th) * libm::sin(d) * libm::cos(p1),
            libm::cos(d) - libm::sin(p1) * libm::sin(p2),
        );
    LatLon {
        lat: p2.to_degrees(),
        lon: normalize_lon(l2.to_degrees()),
    }
}

/// Maps any angle to [0, 360).
#[must_use]
pub fn normalize_deg(d: f64) -> f64 {
    let r = d % 360.0;
    if r < 0.0 { r + 360.0 } else { r }
}

#[expect(
    clippy::float_cmp,
    reason = "exactly -180.0 maps to +180.0, so the range is (-180, 180]"
)]
fn normalize_lon(d: f64) -> f64 {
    let r = normalize_deg(d + 180.0) - 180.0;
    if r == -180.0 { 180.0 } else { r }
}

/// Decimal degrees, `[+-]digits[.digits]` with no exponent, as 1e-7 degrees
/// rounded half away from zero. `None` beyond ±`max_deg` or for anything else,
/// `inf` and `NaN` included. Integer-only, so the firmware links no float
/// parsing (ADR 0100).
#[must_use]
pub fn parse_deg_e7(s: &str, max_deg: u32) -> Option<i32> {
    let (neg, digits) = match s.as_bytes().split_first() {
        Some((b'-', rest)) => (true, rest),
        Some((b'+', rest)) => (false, rest),
        _ => (false, s.as_bytes()),
    };
    let e8 = fixed(digits, 8)?;
    if e8 > u64::from(max_deg).checked_mul(100_000_000)? {
        return None;
    }
    let e7 = i32::try_from(e8.checked_add(5)?.checked_div(10)?).ok()?;
    if neg { e7.checked_neg() } else { Some(e7) }
}

/// An unsigned decimal (`123`, `123.45`, `.5`) scaled by 10^`frac`; extra
/// fractional digits are truncated. `None` for anything else or on overflow.
/// Shared by the NMEA fields and [`parse_deg_e7`]; it lives here so the M10
/// build, which parses console coordinates, links nothing of `nmea` (ADR 0038).
pub(crate) fn fixed(s: &[u8], frac: u32) -> Option<u64> {
    let (int, dec) = match s.iter().position(|&b| b == b'.') {
        Some(i) => {
            let (int, dot_dec) = s.split_at_checked(i)?;
            (int, dot_dec.get(1..)?)
        }
        None => (s, &[][..]),
    };
    if int.is_empty() && dec.is_empty() {
        return None;
    }
    let mut v: u64 = 0;
    for &d in int {
        v = v.checked_mul(10)?.checked_add(digit(d)?)?;
    }
    let mut taken = 0;
    for &d in dec {
        let d = digit(d)?;
        if taken < frac {
            v = v.checked_mul(10)?.checked_add(d)?;
            taken = taken.saturating_add(1);
        }
    }
    v.checked_mul(10u64.checked_pow(frac.checked_sub(taken)?)?)
}

fn digit(b: u8) -> Option<u64> {
    char::from(b).to_digit(10).map(u64::from)
}

/// A launch zone: a circle provisioned per deployment (7.4).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Circle {
    pub center: LatLon,
    pub radius_m: f64,
}

impl Circle {
    #[must_use]
    pub const fn new(lat: f64, lon: f64, radius_m: f64) -> Self {
        Self {
            center: LatLon { lat, lon },
            radius_m,
        }
    }

    #[must_use]
    pub fn contains(&self, p: LatLon) -> bool {
        distance_m(self.center, p) <= self.radius_m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_degrees_parse_exactly() {
        assert_eq!(parse_deg_e7("46.152", 90), Some(461_520_000));
        assert_eq!(parse_deg_e7("-9.33", 180), Some(-93_300_000));
        assert_eq!(parse_deg_e7("+0.5", 90), Some(5_000_000));
        assert_eq!(parse_deg_e7(".5", 90), Some(5_000_000));
        assert_eq!(parse_deg_e7("5.", 90), Some(50_000_000));
        assert_eq!(parse_deg_e7("-180", 180), Some(-1_800_000_000));
        assert_eq!(parse_deg_e7("90.0000000", 90), Some(900_000_000));
        // Half away from zero at the eighth decimal.
        assert_eq!(parse_deg_e7("1.00000005", 90), Some(10_000_001));
        assert_eq!(parse_deg_e7("1.000000049", 90), Some(10_000_000));
        assert_eq!(parse_deg_e7("-1.00000005", 90), Some(-10_000_001));
        assert_eq!(parse_deg_e7("-0", 90), Some(0));
    }

    #[test]
    fn decimal_degrees_refuse_everything_else() {
        for bad in [
            "",
            "-",
            "+",
            ".",
            "90.00000001",
            "-90.1",
            "181",
            "1e1",
            "inf",
            "NaN",
            "nan",
            "--1",
            "+-1",
            "1.2.3",
            " 1",
            "1 ",
            "0x10",
            "99999999999999999999",
        ] {
            assert_eq!(parse_deg_e7(bad, 90), None, "{bad:?}");
        }
        assert_eq!(parse_deg_e7("180.00000001", 180), None);
    }

    #[test]
    fn i24_extremes_clamp() {
        assert_eq!(lat_to_i24(0.0), 0);
        assert_eq!(lat_to_i24(90.0), I24_MAX);
        assert_eq!(lat_to_i24(-90.0), I24_MIN);
        assert_eq!(lon_to_i24(180.0), I24_MAX);
        assert_eq!(lon_to_i24(-180.0), I24_MIN);
        assert_eq!(lat_to_i24(f64::NAN), 0);
        assert_eq!(lat_to_i24(1e9), I24_MAX);
    }

    #[test]
    fn i24_resolution() {
        // ≈ 1.2 m in latitude, ≈ 1.7 m in longitude at 46°N (spec 6.2).
        let step_lat = distance_m(
            LatLon::new(46.0, 9.0),
            LatLon::new(46.0 + i24_to_lat(1), 9.0),
        );
        let step_lon = distance_m(
            LatLon::new(46.0, 9.0),
            LatLon::new(46.0, 9.0 + i24_to_lon(1)),
        );
        assert!((1.1..1.3).contains(&step_lat), "{step_lat}");
        assert!((1.5..1.8).contains(&step_lon), "{step_lon}");
    }

    #[test]
    fn i24_byte_codec_sign_extends() {
        let mut b = [0u8; 3];
        for v in [0, 1, -1, I24_MIN, I24_MAX, 1_234_567, -1_234_567] {
            write_i24_le(&mut b, v);
            assert_eq!(read_i24_le(&b), v);
        }
        write_i24_le(&mut b, -1);
        assert_eq!(b, [0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn distance_and_bearing() {
        let a = LatLon::new(46.15, 9.35);
        let b = destination(a, 90.0, 1000.0);
        assert!((distance_m(a, b) - 1000.0).abs() < 0.01);
        assert!((bearing_deg(a, b) - 90.0).abs() < 0.1);
        let n = destination(a, 0.0, 500.0);
        assert!(bearing_deg(a, n) < 0.01 || bearing_deg(a, n) > 359.99);
        assert!((bearing_deg(n, a) - 180.0).abs() < 0.01);
    }

    fn angle_diff(a: f64, b: f64) -> f64 {
        ((a - b + 540.0) % 360.0 - 180.0).abs()
    }

    #[test]
    fn long_range_distance_and_bearing() {
        // Paris → New York on the sphere: ≈ 5837 km, initial bearing ≈ 291.79°.
        let paris = LatLon::new(48.8566, 2.3522);
        let nyc = LatLon::new(40.7128, -74.0060);
        let d = distance_m(paris, nyc);
        assert!((d - 5_837_249.0).abs() < 10.0, "{d}");
        let b = bearing_deg(paris, nyc);
        assert!((b - 291.794).abs() < 0.001, "{b}");
        let back = bearing_deg(nyc, paris);
        assert!((back - 53.6).abs() < 0.5, "{back}");
    }

    #[test]
    fn destination_round_trips_over_long_distances() {
        let a = LatLon::new(46.15, 9.35);
        for brg in [0.0, 30.0, 90.0, 135.0, 200.0, 290.0] {
            let b = destination(a, brg, 3_000_000.0);
            assert!((distance_m(a, b) - 3_000_000.0).abs() < 1.0, "{brg}");
            assert!(angle_diff(bearing_deg(a, b), brg) < 1e-6, "{brg}");
            assert!((-180.0..=180.0).contains(&b.lon), "{b:?}");
        }
        let east = destination(a, 90.0, 1000.0);
        assert!((east.lon - 9.3630).abs() < 1e-3, "{east:?}");
        // Crossing the antimeridian wraps the longitude.
        let w = destination(LatLon::new(0.0, 179.99), 90.0, 10_000.0);
        assert!((w.lon + 179.92).abs() < 0.001, "{w:?}");
        assert!(w.lat.abs() < 1e-9);
    }

    #[test]
    fn angle_normalisation() {
        assert_eq!(normalize_deg(0.0), 0.0);
        assert_eq!(normalize_deg(360.0), 0.0);
        assert_eq!(normalize_deg(-90.0), 270.0);
        assert_eq!(normalize_deg(725.0), 5.0);
        assert_eq!(normalize_lon(9.0), 9.0);
        assert_eq!(normalize_lon(-9.0), -9.0);
        assert_eq!(normalize_lon(180.0), 180.0);
        assert_eq!(normalize_lon(-180.0), 180.0, "(-180, 180]");
        assert_eq!(normalize_lon(190.0), -170.0);
        assert_eq!(normalize_lon(-190.0), 170.0);
        assert_eq!(normalize_lon(540.0), 180.0);
    }

    #[test]
    fn e7_and_i24_conversions() {
        let p = LatLon::from_e7(461_500_000, -93_500_000);
        assert_eq!(p, LatLon::new(46.15, -9.35));
        assert_eq!(i24_to_lat(1 << 22), 45.0);
        assert_eq!(i24_to_lon(-(1 << 22)), -90.0);
        assert_eq!(lat_to_i24(45.0), 1 << 22);
        assert_eq!(lon_to_i24(-90.0), -(1 << 22));
        // Rounds to nearest.
        assert_eq!(lat_to_i24(i24_to_lat(1000) + i24_to_lat(1) * 0.6), 1001);
        assert_eq!(lat_to_i24(i24_to_lat(1000) + i24_to_lat(1) * 0.4), 1000);
        let mut b = [0u8; 3];
        write_u24_le(&mut b, 0x12_3456);
        assert_eq!(b, [0x56, 0x34, 0x12]);
        assert_eq!(read_u24_le(&b), 0x12_3456);
        write_u24_le(&mut b, 0xAB12_3456);
        assert_eq!(read_u24_le(&b), 0x12_3456, "only the low 24 bits");
    }

    #[test]
    fn circle_contains() {
        let z = Circle::new(46.152, 9.330, 120.0);
        assert!(z.contains(destination(z.center, 45.0, 119.0)));
        assert!(!z.contains(destination(z.center, 45.0, 121.0)));
    }
}
