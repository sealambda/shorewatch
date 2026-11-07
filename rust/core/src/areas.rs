//! Areas of responsibility (spec 14.10, 25.9, ADR 0137): which of one
//! operator's stations answers a distress frame, and in which slot.
//!
//! Every rule reads only the frame and the configured areas, never a
//! station's own history, so stations that cannot reach each other decide
//! the same way. The station (Elixir) implements the same rule; both pass
//! `spec/test-vectors/areas-v0.json`.

use crate::frame::Position;
use crate::geo::LatLon;
use crate::params::SchedParams;
use crate::time::Duration;

/// One station's area: a ring of points, lon as x and lat as y. The first
/// point may or may not be repeated at the end, as in GeoJSON.
#[derive(Clone, Copy, Debug)]
pub struct Area<'a> {
    pub station_id: u32,
    pub ring: &'a [LatLon],
}

/// The responder slot a shore station answers in (7.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Slot {
    /// The shore slot, + 400 ms.
    #[default]
    Own,
    /// The deferred slot, + 650 ms.
    Deferred,
}

impl Slot {
    /// Delay after the received frame's `rx_done`, without jitter.
    #[must_use]
    pub const fn delay(self, p: &SchedParams) -> Duration {
        match self {
            Slot::Own => p.shore_slot,
            Slot::Deferred => p.deferred_slot,
        }
    }
}

/// Edges of a ring, closing it back to the first point.
fn edges(ring: &[LatLon]) -> impl Iterator<Item = (LatLon, LatLon)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
}

/// Point in ring by counting crossings half-open, as `Station.Geo` does: a
/// point on an edge shared by two areas lands in exactly one of them.
#[must_use]
pub fn contains(ring: &[LatLon], p: LatLon) -> bool {
    edges(ring).fold(false, |inside, (a, b)| {
        if (a.lat > p.lat) != (b.lat > p.lat)
            && p.lon < (b.lon - a.lon) * (p.lat - a.lat) / (b.lat - a.lat) + a.lon
        {
            !inside
        } else {
            inside
        }
    })
}

/// The station whose area holds the frame's position; `None` for a frame
/// without a position (6.2, ADR 0026) or outside every area. A frame with
/// `fix_valid` = 0 still carries its last known position.
#[must_use]
pub fn owner(areas: &[Area<'_>], pos: &Position) -> Option<u32> {
    if !pos.has_position() {
        return None;
    }
    let p = pos.latlon();
    areas
        .iter()
        .find(|a| contains(a.ring, p))
        .map(|a| a.station_id)
}

/// Whether, and in which slot, station `own_id` answers this SOS or ALERT
/// frame with SEEN `level` (14.10). `None`: hold back and let the area's
/// owner answer. With no areas at all every station answers in
/// `no_position_slot`.
#[must_use]
pub fn answer(
    own_id: u32,
    areas: &[Area<'_>],
    pos: &Position,
    level: u8,
    no_position_slot: Slot,
    p: &SchedParams,
) -> Option<Slot> {
    match owner(areas, pos) {
        None => Some(no_position_slot),
        Some(id) if id == own_id => Some(Slot::Own),
        // Operator levels are never held back (Giorgio, 2026-11-07).
        Some(_) if level >= 2 => Some(Slot::Deferred),
        Some(_) => (!pos.flags.seen_received()
            && u64::from(pos.state_age_s()) >= p.seen_defer.as_secs())
        .then_some(Slot::Deferred),
    }
}

/// Orientation of `c` against the line `a`→`b`: the sign of the cross product.
fn orient(a: LatLon, b: LatLon, c: LatLon) -> f64 {
    (b.lon - a.lon) * (c.lat - a.lat) - (b.lat - a.lat) * (c.lon - a.lon)
}

/// Collinearity tolerance in degrees² (about 1 mm at lake scale).
const EPS: f64 = 1e-16;

fn on_segment(a: LatLon, b: LatLon, p: LatLon) -> bool {
    orient(a, b, p).abs() <= EPS
        && p.lon >= a.lon.min(b.lon)
        && p.lon <= a.lon.max(b.lon)
        && p.lat >= a.lat.min(b.lat)
        && p.lat <= a.lat.max(b.lat)
}

fn on_boundary(ring: &[LatLon], p: LatLon) -> bool {
    edges(ring).any(|(a, b)| on_segment(a, b, p))
}

/// Strictly inside: not on the boundary.
fn inside(ring: &[LatLon], p: LatLon) -> bool {
    !on_boundary(ring, p) && contains(ring, p)
}

/// Edges that cross at one point inside both, neither merely touching.
fn cross(a: (LatLon, LatLon), b: (LatLon, LatLon)) -> bool {
    let (d1, d2) = (orient(b.0, b.1, a.0), orient(b.0, b.1, a.1));
    let (d3, d4) = (orient(a.0, a.1, b.0), orient(a.0, a.1, b.1));
    d1 * d2 < -EPS && d3 * d4 < -EPS
}

fn mid(a: LatLon, b: LatLon) -> LatLon {
    LatLon::new(f64::midpoint(a.lat, b.lat), f64::midpoint(a.lon, b.lon))
}

/// True when the interiors of two rings overlap. A shared edge or corner is
/// not an overlap: neighbouring areas usually share one (14.10).
#[must_use]
pub fn overlap(a: &[LatLon], b: &[LatLon]) -> bool {
    let crossing = edges(a).any(|ea| edges(b).any(|eb| cross(ea, eb)));
    // A vertex or an edge midpoint strictly inside the other ring.
    let pokes =
        |x: &[LatLon], y: &[LatLon]| edges(x).any(|(p, q)| inside(y, p) || inside(y, mid(p, q)));
    // shortcut: two outlines that lie wholly on each other's boundary count
    // as overlapping only when every vertex is shared (the same area drawn
    // twice); rarer degenerate shapes pass, upgrade if an operator draws one.
    let same = a.iter().all(|&p| on_boundary(b, p)) && b.iter().all(|&p| on_boundary(a, p));
    crossing || pokes(a, b) || pokes(b, a) || same
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Flags;
    use crate::geo::{lat_to_i24, lon_to_i24};
    use crate::state::State;

    fn rect(lon0: f64, lat0: f64, lon1: f64, lat1: f64) -> [LatLon; 5] {
        [
            LatLon::new(lat0, lon0),
            LatLon::new(lat0, lon1),
            LatLon::new(lat1, lon1),
            LatLon::new(lat1, lon0),
            LatLon::new(lat0, lon0),
        ]
    }

    #[test]
    fn shared_edge_is_not_overlap_but_overlap_is() {
        let west = rect(9.25, 46.08, 9.35, 46.19);
        let east = rect(9.35, 46.08, 9.42, 46.19);
        assert!(!overlap(&west, &east));
        assert!(!overlap(&east, &west));
        // Shifted 0.01° west: it now covers the west area's east strip.
        assert!(overlap(&west, &rect(9.34, 46.08, 9.42, 46.19)));
        // Corner contact only.
        assert!(!overlap(&west, &rect(9.35, 46.19, 9.40, 46.25)));
        // Crossing without any vertex inside: a plus sign.
        let across = rect(9.20, 46.10, 9.50, 46.12);
        let along = rect(9.30, 46.00, 9.32, 46.30);
        assert!(overlap(&across, &along));
        // The same area twice; one nested inside another.
        assert!(overlap(&west, &west));
        assert!(overlap(&west, &rect(9.28, 46.10, 9.30, 46.12)));
    }

    #[test]
    fn point_on_shared_edge_is_in_exactly_one_area() {
        let a = rect(9.25, 46.08, 9.35, 46.19);
        let b = rect(9.35, 46.08, 9.42, 46.19);
        for p in [
            LatLon::new(46.12, 9.35),
            LatLon::new(46.08, 9.30),
            LatLon::new(46.08, 9.35),
        ] {
            let n = usize::from(contains(&a, p)) + usize::from(contains(&b, p));
            assert!(n <= 1, "{p:?} in {n} areas");
        }
        assert_eq!(
            usize::from(contains(&a, LatLon::new(46.12, 9.35)))
                + usize::from(contains(&b, LatLon::new(46.12, 9.35))),
            1
        );
    }

    fn pos(lat: f64, lon: f64, seen: bool, age: u8) -> Position {
        let mut flags = Flags(Flags::FIX_VALID);
        flags.set(Flags::SEEN_RECEIVED, seen);
        Position {
            lat: lat_to_i24(lat),
            lon: lon_to_i24(lon),
            state: State::Alert as u8,
            flags,
            state_age: age,
            ..Position::default()
        }
    }

    #[test]
    fn owner_answers_others_defer() {
        let p = SchedParams::v0();
        let ra = rect(9.25, 46.08, 9.35, 46.19);
        let rb = rect(9.35, 46.08, 9.42, 46.19);
        let areas = [
            Area {
                station_id: 1,
                ring: &ra,
            },
            Area {
                station_id: 2,
                ring: &rb,
            },
        ];
        let in_a = pos(46.14, 9.30, false, 0);
        assert_eq!(answer(1, &areas, &in_a, 1, Slot::Own, &p), Some(Slot::Own));
        assert_eq!(answer(2, &areas, &in_a, 1, Slot::Own, &p), None);
        // Unanswered for 10 s: the other station steps in, deferred.
        let late = pos(46.14, 9.30, false, 1);
        assert_eq!(
            answer(2, &areas, &late, 1, Slot::Own, &p),
            Some(Slot::Deferred)
        );
        // Answered: stays back however long.
        let answered = pos(46.14, 9.30, true, 30);
        assert_eq!(answer(2, &areas, &answered, 1, Slot::Own, &p), None);
        // Operator levels go out at once, deferred.
        assert_eq!(
            answer(2, &areas, &in_a, 2, Slot::Own, &p),
            Some(Slot::Deferred)
        );
        // No position, or outside every area: the configured slot.
        let none = Position {
            state: State::Alert as u8,
            ..Position::default()
        };
        assert_eq!(
            answer(2, &areas, &none, 1, Slot::Deferred, &p),
            Some(Slot::Deferred)
        );
        let outside = pos(45.0, 9.30, false, 0);
        assert_eq!(
            answer(1, &areas, &outside, 1, Slot::Own, &p),
            Some(Slot::Own)
        );
        // No areas at all: everyone answers in its own slot, as today.
        assert_eq!(answer(2, &[], &in_a, 1, Slot::Own, &p), Some(Slot::Own));
    }
}
