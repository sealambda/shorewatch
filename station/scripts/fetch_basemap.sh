#!/usr/bin/env bash
# Cut the offline basemap for the spot (spec 14.5 "Offline maps", ADR 0028).
#
# BUILD-TIME ONLY: needs internet once and the `pmtiles` CLI (pinned in
# flake.nix, `nix develop`). The station never fetches anything at
# runtime; without these files the map shows the spot polygons on a plain
# background. Writes into priv/basemap/, outside priv/static because the
# basemap controller serves it (ADR 0028):
#
#   spot.pmtiles       Protomaps OpenStreetMap extract of BBOX (zoom <= 15)
#   fonts/, sprites/   glyphs and sprites for the @protomaps/basemaps style
#
# Usage: scripts/fetch_basemap.sh [BBOX] [SOURCE]
#   BBOX    min_lon,min_lat,max_lon,max_lat (default: the whole of Lake Como,
#           scenarios/lake-como/spot.toml's bbox, as the coverage assets)
#   SOURCE  a Protomaps daily build URL, e.g. https://build.protomaps.com/20261001.pmtiles
#           (default: yesterday's build)
#   BASEMAP_OUT=dir  write there instead of priv/basemap, e.g. a second test
#           area served with BEACON_BASEMAP=dir/spot.pmtiles
set -euo pipefail

cd "$(dirname "$0")/.."
BBOX="${1:-9.05,45.79,9.45,46.20}"
SOURCE="${2:-https://build.protomaps.com/$(date -u -v-1d +%Y%m%d 2>/dev/null || date -u -d yesterday +%Y%m%d).pmtiles}"
OUT="${BASEMAP_OUT:-priv/basemap}"
# protomaps/basemaps-assets, pinned (ADR 0028).
ASSETS="https://raw.githubusercontent.com/protomaps/basemaps-assets/028c18f713baecad011301ff7a69acc39bcc2ae7"
# Latin script and general punctuation; enough for Italian place names.
FONTS=("Noto Sans Regular" "Noto Sans Medium" "Noto Sans Italic")
RANGES=(0-255 256-511 8192-8447)

command -v pmtiles >/dev/null || { echo "pmtiles CLI not found: run inside 'nix develop' (pinned in flake.nix)" >&2; exit 1; }
mkdir -p "$OUT"

echo "Extracting $BBOX from $SOURCE (zoom ≤ 15) into $OUT/spot.pmtiles"
pmtiles extract "$SOURCE" "$OUT/spot.pmtiles" --bbox="$BBOX" --maxzoom=15

echo "Fetching glyphs and sprites from protomaps/basemaps-assets"
for font in "${FONTS[@]}"; do
  mkdir -p "$OUT/fonts/$font"
  for r in "${RANGES[@]}"; do
    curl -fsSL "$ASSETS/fonts/${font// /%20}/$r.pbf" -o "$OUT/fonts/$font/$r.pbf"
  done
done
curl -fsSL "$ASSETS/fonts/OFL.txt" -o "$OUT/fonts/OFL.txt"
mkdir -p "$OUT/sprites"
for f in dark.json dark.png dark@2x.json dark@2x.png; do
  curl -fsSL "$ASSETS/sprites/v4/$f" -o "$OUT/sprites/$f"
done

ls -lh "$OUT" "$OUT/spot.pmtiles"
echo "Basemap © OpenStreetMap contributors (ODbL), Protomaps. Attribution is shown on the map."
