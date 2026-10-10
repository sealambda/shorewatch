//! Local planar geometry around the spot origin, and the water polygon.

use beacon_core::geo::{EARTH_RADIUS_M, LatLon};
use serde_json::Value;

/// Equirectangular projection to metres east (x) / north (y) of an origin.
/// Accurate to well under a metre over a spot of a few kilometres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proj {
    pub origin: LatLon,
    kx: f64,
    ky: f64,
}

impl Proj {
    #[must_use]
    pub fn new(origin: LatLon) -> Self {
        let ky = EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
        Self {
            origin,
            kx: ky * origin.lat.to_radians().cos(),
            ky,
        }
    }

    #[must_use]
    pub fn to_xy(&self, p: LatLon) -> (f64, f64) {
        (
            (p.lon - self.origin.lon) * self.kx,
            (p.lat - self.origin.lat) * self.ky,
        )
    }

    #[must_use]
    pub fn to_latlon(&self, xy: (f64, f64)) -> LatLon {
        LatLon::new(
            self.origin.lat + xy.1 / self.ky,
            self.origin.lon + xy.0 / self.kx,
        )
    }
}

#[must_use]
pub fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Compass bearing (0 = north, 90 = east) from `a` to `b`, degrees [0, 360).
#[must_use]
pub fn bearing(a: (f64, f64), b: (f64, f64)) -> f64 {
    beacon_core::geo::normalize_deg((b.0 - a.0).atan2(b.1 - a.1).to_degrees())
}

/// Moves `p` by `d` metres along compass heading `h`.
#[must_use]
pub fn advance(p: (f64, f64), h_deg: f64, d: f64) -> (f64, f64) {
    let r = h_deg.to_radians();
    (p.0 + d * r.sin(), p.1 + d * r.cos())
}

/// A simple polygon in projected coordinates (outer ring only).
#[derive(Clone, Debug, PartialEq)]
pub struct Polygon {
    pub ring: Vec<(f64, f64)>,
}

impl Polygon {
    #[must_use]
    pub fn contains(&self, p: (f64, f64)) -> bool {
        let mut inside = false;
        let n = self.ring.len();
        if n < 3 {
            return false;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = self.ring[i];
            let (xj, yj) = self.ring[j];
            if (yi > p.1) != (yj > p.1) && p.0 < (xj - xi) * (p.1 - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// Area-weighted centroid.
    #[must_use]
    pub fn centroid(&self) -> (f64, f64) {
        let n = self.ring.len();
        let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (x0, y0) = self.ring[i];
            let (x1, y1) = self.ring[(i + 1) % n];
            let c = x0 * y1 - x1 * y0;
            a += c;
            cx += (x0 + x1) * c;
            cy += (y0 + y1) * c;
        }
        if a.abs() < 1e-9 {
            let k = n.max(1) as f64;
            return (
                self.ring.iter().map(|p| p.0).sum::<f64>() / k,
                self.ring.iter().map(|p| p.1).sum::<f64>() / k,
            );
        }
        (cx / (3.0 * a), cy / (3.0 * a))
    }

    /// Distance from `p` to the nearest edge.
    pub fn edge_distance(&self, p: (f64, f64)) -> f64 {
        let n = self.ring.len();
        (0..n)
            .map(|i| seg_dist(p, self.ring[i], self.ring[(i + 1) % n]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Nearest point on the boundary.
    #[must_use]
    pub fn nearest_edge_point(&self, p: (f64, f64)) -> (f64, f64) {
        let n = self.ring.len();
        let mut best = (f64::INFINITY, p);
        for i in 0..n {
            let q = seg_closest(p, self.ring[i], self.ring[(i + 1) % n]);
            let d = dist(p, q);
            if d < best.0 {
                best = (d, q);
            }
        }
        best.1
    }

    /// Loads the first polygon of a GeoJSON file (Feature, `FeatureCollection`,
    /// Polygon or `MultiPolygon`) and projects it.
    ///
    /// # Errors
    ///
    /// Fails on invalid JSON, a file without a polygon, or a ring of fewer than three points.
    pub fn from_geojson(text: &str, proj: &Proj) -> Result<Self, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let ring = first_ring(&v).ok_or("no polygon in GeoJSON")?;
        let pts: Vec<(f64, f64)> = ring
            .iter()
            .filter_map(|c| Some(proj.to_xy(LatLon::new(c.get(1)?.as_f64()?, c.get(0)?.as_f64()?))))
            .collect();
        if pts.len() < 3 {
            return Err("polygon ring has fewer than 3 points".into());
        }
        Ok(Self { ring: pts })
    }
}

fn first_ring(v: &Value) -> Option<&Vec<Value>> {
    match v.get("type")?.as_str()? {
        "FeatureCollection" => v.get("features")?.as_array()?.iter().find_map(first_ring),
        "Feature" => first_ring(v.get("geometry")?),
        "Polygon" => v.get("coordinates")?.as_array()?.first()?.as_array(),
        "MultiPolygon" => v
            .get("coordinates")?
            .as_array()?
            .first()?
            .as_array()?
            .first()?
            .as_array(),
        _ => None,
    }
}

fn seg_closest(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 == 0.0 {
        return a;
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    (a.0 + t * dx, a.1 + t * dy)
}

fn seg_dist(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    dist(p, seg_closest(p, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trip_and_scale() {
        let pr = Proj::new(LatLon::new(46.15, 9.35));
        let p = LatLon::new(46.16, 9.36);
        let xy = pr.to_xy(p);
        let back = pr.to_latlon(xy);
        assert!((back.lat - p.lat).abs() < 1e-12 && (back.lon - p.lon).abs() < 1e-12);
        let d_true = beacon_core::geo::distance_m(pr.origin, p);
        assert!(
            (dist((0.0, 0.0), xy) - d_true).abs() < 0.5,
            "{} vs {d_true}",
            dist((0.0, 0.0), xy)
        );
    }

    #[test]
    fn polygon_ops() {
        let sq = Polygon {
            ring: vec![(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)],
        };
        assert!(sq.contains((50.0, 50.0)));
        assert!(!sq.contains((150.0, 50.0)));
        let c = sq.centroid();
        assert!((c.0 - 50.0).abs() < 1e-9 && (c.1 - 50.0).abs() < 1e-9);
        assert!((sq.edge_distance((50.0, 10.0)) - 10.0).abs() < 1e-9);
        assert_eq!(sq.nearest_edge_point((50.0, -5.0)), (50.0, 0.0));
    }

    #[test]
    fn bearings() {
        assert!((bearing((0.0, 0.0), (0.0, 1.0)) - 0.0).abs() < 1e-9);
        assert!((bearing((0.0, 0.0), (1.0, 0.0)) - 90.0).abs() < 1e-9);
        let p = advance((0.0, 0.0), 90.0, 10.0);
        assert!((p.0 - 10.0).abs() < 1e-9 && p.1.abs() < 1e-9);
    }

    #[test]
    fn loads_spot_water() {
        let path = crate::scenario::repo_root().join("scenarios/upper-como/water.geojson");
        let text = std::fs::read_to_string(path).unwrap();
        let pr = Proj::new(LatLon::new(46.15, 9.35));
        let w = Polygon::from_geojson(&text, &pr).unwrap();
        assert!(w.contains(pr.to_xy(LatLon::new(46.14, 9.355))), "mid-lake");
        for (lat, lon, what) in [
            (46.148_633, 9.330_871, "station site"),
            (46.1525, 9.329, "Domaso"),
            (46.12407, 9.33303, "Piona abbey"),
        ] {
            assert!(
                !w.contains(pr.to_xy(LatLon::new(lat, lon))),
                "{what} is on land"
            );
        }
    }
}
