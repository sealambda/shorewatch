#!/usr/bin/env bash
# Fetch the validation datasheets into hw/validation/datasheets/ (not committed, spec 21.10)
# and check them against hw/validation/datasheets.sha256. A source "LCSC:Cxxxx" takes the
# datasheet attached to that LCSC product page. Re-run after a design change to refresh.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p datasheets/rak4630
UA='Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 Chrome/126 Safari/537.36'
RAK=https://images.docs.rakwireless.com/wisduo/rak4630-module/datasheet

while read -r file src; do
  [[ -z "$file" || "$file" == \#* ]] && continue
  [[ -s "datasheets/$file" ]] && continue
  if [[ "$src" == LCSC:* ]]; then
    src=$(curl -sSL -A "$UA" --max-time 60 "https://www.lcsc.com/product-detail/${src#LCSC:}.html" |
      grep -o 'https://datasheet\.lcsc\.com/datasheet/pdf/[^"'"'"' \\]*\.pdf' | head -1)
  fi
  curl -sSfL -A "$UA" --max-time 300 -o "datasheets/$file" "$src" || echo "FAILED $file"
done <<EOF
1n4148w.pdf            LCSC:C81598
ao3400a.pdf            LCSC:C20917
ao3401a.pdf            LCSC:C15127
bq24073.pdf            https://www.ti.com/lit/ds/symlink/bq24073.pdf
h5vu13u.pdf            LCSC:C20615795
jst_s2b-ph-sm4-tb.pdf  LCSC:C295747
kt-0603r.pdf           LCSC:C2286
lis2dh12.pdf           LCSC:C110926
lsm6dsv32x.pdf         LCSC:C22461202
max-m10s.pdf           https://www.u-blox.com/sites/default/files/MAX-M10S_DataSheet_UBX-20035208.pdf
max-m10s-lcsc.pdf      LCSC:C4153167
max-m10s-integration-manual.pdf https://content.u-blox.com/sites/default/files/MAX-M10S_IntegrationManual_UBX-20053088.pdf
mlt-8540h.pdf          LCSC:C95298
ncp15xh103.pdf         LCSC:C77131
nrf52840-ps.pdf        LCSC:C190794
p25q32sh.pdf           LCSC:C2833294
rak4630-lcsc.pdf       LCSC:C32315253
rt9080.pdf             LCSC:C841192
smf5v0a.pdf            LCSC:C19077497
spa06-003.pdf          LCSC:C30589048
u.fl-r-smt-1.pdf       LCSC:C88374
rak4630/rak4630_pinout.svg  $RAK/rak4630_pinout.svg
rak4630/schematic-1.png     $RAK/schematic-1.png
rak4630/schematic-2.png     $RAK/schematic-2.png
rak4630/pcb_footprint.png   $RAK/pcb_footprint.png
rak4630/mechanical_drawing.png $RAK/mechanical_drawing.png
EOF

# Vendors revise datasheets in place: a mismatch means re-read, not re-download.
(cd datasheets && shasum -a 256 -c ../datasheets.sha256 --quiet) && echo "datasheets: all checksums match"
