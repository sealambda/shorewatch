//! Coverage rasters (ADR 0007): float32 GeoTIFF path loss in dB, EPSG:4326,
//! north-up, pixel-is-area, NaN = no data. Read with the pure-Rust `tiff`
//! crate, so no GDAL is needed.

use std::fs::File;
use std::io::{BufReader, Seek, Write};
use std::path::Path;

use beacon_core::geo::LatLon;
use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::encoder::{TiffEncoder, colortype::Gray32Float};
use tiff::tags::Tag;

/// A path-loss raster in memory.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
    /// Longitude of the left edge of column 0.
    pub lon0: f64,
    /// Latitude of the top edge of row 0.
    pub lat0: f64,
    /// Pixel size in degrees (x = lon, y = lat), both positive.
    pub sx: f64,
    pub sy: f64,
    pub data: Vec<f32>,
}

impl Raster {
    /// Loads a georeferenced float GeoTIFF.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read, lacks the georeference tags, or is not a float
    /// raster.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the grid stores path loss as f32; dB values need no more precision"
    )]
    pub fn load(path: &Path) -> Result<Self, String> {
        let f = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut dec = Decoder::new(BufReader::new(f))
            .map_err(|e| format!("{}: {e}", path.display()))?
            .with_limits(Limits::unlimited());
        let (w, h) = dec.dimensions().map_err(|e| e.to_string())?;
        let scale = dec
            .get_tag_f64_vec(Tag::ModelPixelScaleTag)
            .map_err(|e| format!("{}: ModelPixelScaleTag: {e}", path.display()))?;
        let tie = dec
            .get_tag_f64_vec(Tag::ModelTiepointTag)
            .map_err(|e| format!("{}: ModelTiepointTag: {e}", path.display()))?;
        if scale.len() < 2 || tie.len() < 6 {
            return Err(format!("{}: malformed georeference tags", path.display()));
        }
        let (sx, sy) = (scale[0], scale[1]);
        let lon0 = tie[3] - tie[0] * sx;
        let lat0 = tie[4] + tie[1] * sy;
        let data = match dec.read_image().map_err(|e| e.to_string())? {
            DecodingResult::F32(v) => v,
            DecodingResult::F64(v) => v.into_iter().map(|x| x as f32).collect(),
            _ => return Err(format!("{}: expected a float32 raster", path.display())),
        };
        if data.len() != w as usize * h as usize {
            return Err(format!("{}: expected one band", path.display()));
        }
        Ok(Self {
            width: w as usize,
            height: h as usize,
            lon0,
            lat0,
            sx,
            sy,
            data,
        })
    }

    /// Writes the raster per ADR 0007 (uncompressed strips). Used for test
    /// fixtures and by tools; the coverage pipeline writes the real ones.
    ///
    /// # Errors
    ///
    /// Fails when the TIFF encoder cannot write to `w`.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "TIFF dimensions are u32; the grids are a few hundred pixels across"
    )]
    pub fn write<W: Write + Seek>(&self, w: W) -> Result<(), String> {
        let mut enc = TiffEncoder::new(w).map_err(|e| e.to_string())?;
        let mut img = enc
            .new_image::<Gray32Float>(self.width as u32, self.height as u32)
            .map_err(|e| e.to_string())?;
        let d = img.encoder();
        d.write_tag(Tag::ModelPixelScaleTag, &[self.sx, self.sy, 0.0][..])
            .map_err(|e| e.to_string())?;
        d.write_tag(
            Tag::ModelTiepointTag,
            &[0.0, 0.0, 0.0, self.lon0, self.lat0, 0.0][..],
        )
        .map_err(|e| e.to_string())?;
        // GeoKeyDirectory: version 1.1.0, 3 keys: GTModelType = Geographic(2),
        // GTRasterType = PixelIsArea(1), GeographicType = WGS84(4326).
        let keys: [u16; 16] = [1, 1, 0, 3, 1024, 0, 1, 2, 1025, 0, 1, 1, 2048, 0, 1, 4326];
        d.write_tag(Tag::GeoKeyDirectoryTag, &keys[..])
            .map_err(|e| e.to_string())?;
        d.write_tag(Tag::GdalNodata, "nan")
            .map_err(|e| e.to_string())?;
        img.write_data(&self.data).map_err(|e| e.to_string())
    }

    #[expect(
        clippy::cast_sign_loss,
        reason = "col and row are checked non-negative just above"
    )]
    fn at(&self, col: isize, row: isize) -> f32 {
        if col < 0 || row < 0 || col as usize >= self.width || row as usize >= self.height {
            return f32::NAN;
        }
        self.data[row as usize * self.width + col as usize]
    }

    /// Bilinear sample at `p`; falls back to the nearest valid neighbour next
    /// to no-data pixels. NaN outside the raster or in no-data areas.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "floor of a pixel coordinate already checked to lie inside the grid"
    )]
    pub fn sample(&self, p: LatLon) -> f64 {
        let fx = (p.lon - self.lon0) / self.sx - 0.5;
        let fy = (self.lat0 - p.lat) / self.sy - 0.5;
        let (cx, cy) = ((fx + 0.5).floor(), (fy + 0.5).floor());
        if cx < 0.0 || cy < 0.0 || cx >= self.width as f64 || cy >= self.height as f64 {
            return f64::NAN;
        }
        let x0 = fx.floor() as isize;
        let y0 = fy.floor() as isize;
        let tx = fx - x0 as f64;
        let ty = fy - y0 as f64;
        let v = [
            (self.at(x0, y0), (1.0 - tx) * (1.0 - ty)),
            (self.at(x0 + 1, y0), tx * (1.0 - ty)),
            (self.at(x0, y0 + 1), (1.0 - tx) * ty),
            (self.at(x0 + 1, y0 + 1), tx * ty),
        ];
        if v.iter().all(|(x, _)| x.is_finite()) {
            return v.iter().map(|(x, w)| f64::from(*x) * w).sum();
        }
        // Nearest valid neighbour (largest weight).
        v.iter()
            .filter(|(x, _)| x.is_finite())
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(f64::NAN, |(x, _)| f64::from(*x))
    }
}

/// Builds a free-space path-loss raster around `site` (test fixture).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "the grid stores path loss as f32; dB values need no more precision"
)]
pub fn free_space_fixture(site: LatLon, half_size_deg: f64, n: usize, f_hz: f64) -> Raster {
    let sx = 2.0 * half_size_deg / n as f64;
    let lon0 = site.lon - half_size_deg;
    let lat0 = site.lat + half_size_deg;
    let mut data = Vec::with_capacity(n * n);
    for row in 0..n {
        for col in 0..n {
            let p = LatLon::new(
                lat0 - (row as f64 + 0.5) * sx,
                lon0 + (col as f64 + 0.5) * sx,
            );
            data.push(crate::channel::fspl_db(beacon_core::geo::distance_m(site, p), f_hz) as f32);
        }
    }
    Raster {
        width: n,
        height: n,
        lon0,
        lat0,
        sx,
        sy: sx,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_read_round_trip_and_sampling() {
        let site = LatLon::new(46.16, 9.33);
        let mut r = free_space_fixture(site, 0.02, 40, 869.525e6);
        r.data[0] = f32::NAN;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("fixture.tif");
        r.write(File::create(&path).unwrap()).unwrap();
        let back = Raster::load(&path).unwrap();
        assert_eq!(back.width, 40);
        assert!((back.lon0 - r.lon0).abs() < 1e-12 && (back.lat0 - r.lat0).abs() < 1e-12);
        assert!(back.data[0].is_nan());
        assert_eq!(back.data[1..], r.data[1..]);
        // Sampling 1 km east of the site ≈ free space at 1 km.
        let p = beacon_core::geo::destination(site, 90.0, 1000.0);
        let pl = back.sample(p);
        let fs = crate::channel::fspl_db(1000.0, 869.525e6);
        assert!((pl - fs).abs() < 1.0, "{pl} vs {fs}");
        // Outside → NaN; next to a NaN pixel → still finite.
        assert!(back.sample(LatLon::new(47.0, 9.33)).is_nan());
        let corner = LatLon::new(r.lat0 - 0.6 * r.sy, r.lon0 + 0.6 * r.sx);
        assert!(back.sample(corner).is_finite());
    }

    #[test]
    fn reads_analysis_fixtures_if_present() {
        // ADR 0007 fixtures written by the Python pipeline (uncompressed and DEFLATE).
        let dir = crate::scenario::repo_root().join("analysis/radio_coverage/tests/fixtures");
        for name in ["flat-lake.tif", "flat-lake-deflate.tif"] {
            let p = dir.join(name);
            if !p.exists() {
                eprintln!("skipping: {} not generated yet", p.display());
                continue;
            }
            let r = Raster::load(&p).unwrap();
            assert!(r.width > 0 && r.height > 0);
            assert!(r.data.iter().any(|v| v.is_finite()), "{name}");
            let side: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(p.with_extension("json")).unwrap())
                    .unwrap();
            // Cross-language conformance: the sidecar lists expected samples.
            let checks = side["checks"].as_array().cloned().unwrap_or_default();
            assert!(!checks.is_empty(), "{name}: sidecar has no checks");
            for c in checks {
                let ll = LatLon::new(c["lat"].as_f64().unwrap(), c["lon"].as_f64().unwrap());
                let got = r.sample(ll);
                match c["pl_db"].as_f64() {
                    None => assert!(got.is_nan(), "{name} {c}: expected no data, got {got}"),
                    Some(want) => assert!((got - want).abs() < 1e-3, "{name} {c}: got {got}"),
                }
            }
        }
    }
}
