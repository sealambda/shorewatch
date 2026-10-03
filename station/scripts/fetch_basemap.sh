#!/usr/bin/env bash
# Cut an offline basemap for the spot (spec 14.5 "Offline maps").
#
# BUILD-TIME ONLY: needs internet once and the `pmtiles` CLI
# (https://github.com/protomaps/go-pmtiles/releases). The station never
# fetches tiles at runtime; without the file the map shows the spot polygons
# on a plain background.
#
# Usage: scripts/fetch_basemap.sh [BBOX] [SOURCE]
#   BBOX    min_lon,min_lat,max_lon,max_lat (default: upper Lake Como placeholder)
#   SOURCE  a Protomaps daily build URL, e.g. https://build.protomaps.com/20261001.pmtiles
#           (default: yesterday's build)
set -euo pipefail

cd "$(dirname "$0")/.."
BBOX="${1:-9.25,46.08,9.42,46.19}"
SOURCE="${2:-https://build.protomaps.com/$(date -u -v-1d +%Y%m%d 2>/dev/null || date -u -d yesterday +%Y%m%d).pmtiles}"
OUT="priv/static/basemap/spot.pmtiles"

command -v pmtiles >/dev/null || { echo "pmtiles CLI not found: install go-pmtiles first" >&2; exit 1; }
mkdir -p "$(dirname "$OUT")"
echo "Extracting $BBOX from $SOURCE (zoom ≤ 15) into $OUT"
pmtiles extract "$SOURCE" "$OUT" --bbox="$BBOX" --maxzoom=15
ls -lh "$OUT"
echo "Basemap © OpenStreetMap contributors (ODbL), Protomaps. Attribution is shown on the map."
