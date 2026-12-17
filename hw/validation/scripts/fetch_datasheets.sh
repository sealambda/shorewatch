#!/usr/bin/env bash
# Fetch the validation datasheets into hw/validation/datasheets/ (not committed, spec 21.10)
# and check them against hw/validation/datasheets.sha256. A source "LCSC:Cxxxx" takes the
# datasheet LCSC lists for that product (its API's pdfUrl). Re-run after a design change to refresh.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p datasheets/rak4630 datasheets/samsung datasheets/tagconnect
UA='Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 Chrome/126 Safari/537.36'
RAK=https://images.docs.rakwireless.com/wisduo/rak4630-module/datasheet

while read -r file src; do
  [[ -z "$file" || "$file" == \#* ]] && continue
  [[ -s "datasheets/$file" ]] && continue
  if [[ "$src" == LCSC:* ]]; then
    # The product's own datasheet (pdfUrl). The product page also links "similar products"
    # datasheets, so scraping its first PDF link fetched other parts (review/sensors-flash.md F1).
    src=$(curl -sSL -A "$UA" --max-time 60 "https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=${src#LCSC:}" |
      python3 -I -c 'import json,sys; print(json.load(sys.stdin)["result"]["pdfUrl"])')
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
lis2dh12-lcsc-C110926.pdf LCSC:C110926
lsm6dsv-lcsc-C5267399.pdf LCSC:C5267399
max-m10s.pdf           https://www.u-blox.com/sites/default/files/MAX-M10S_DataSheet_UBX-20035208.pdf
max-m10s-lcsc.pdf      LCSC:C4153167
max-m10s-integration-manual.pdf https://content.u-blox.com/sites/default/files/MAX-M10S_IntegrationManual_UBX-20053088.pdf
mlt-8540h.pdf          LCSC:C95298
ncp15xh103.pdf         LCSC:C77131
nrf52840-ps.pdf        LCSC:C190794
p25q32sh-lcsc-C2833294.pdf LCSC:C2833294
p25q32sh-suh-lcsc-C2925186.pdf LCSC:C2925186
rak4630-lcsc.pdf       LCSC:C32315253
rt9080.pdf             LCSC:C841192
smf5v0a.pdf            LCSC:C19077497
spa06-003.pdf          LCSC:C30589048
u.fl-r-smt-1.pdf       LCSC:C88374
b39162b4300f210-lcsc-C2650962.pdf LCSC:C2650962
b39162b4327p810-lcsc-C2650956.pdf LCSC:C2650956
b39162b9621p810-lcsc-C5556163.pdf LCSC:C5556163
ta0757a-lcsc-C498204.pdf LCSC:C498204
afs14a04-1575.42-lcsc-C6119261.pdf LCSC:C6119261
saffb1g56ac0f0a-lcsc-C910729.pdf LCSC:C910729
saffb1g56kb0f0a-lcsc-C91647.pdf LCSC:C91647
rt9080-30gj5-lcsc-C965900.pdf LCSC:C965900
sx1262.pdf             https://cdn.sparkfun.com/assets/6/b/5/1/4/SX1262_datasheet.pdf
lcm1027a2445f.pdf      https://wmsc.lcsc.com/wmsc/upload/file/pdf/v2/lcsc/2103261932_LEADER-LCM1027A2445F_C2759984.pdf
tagconnect/TC2030-CTX_1.pdf https://www.tag-connect.com/wp-content/uploads/bsk-pdf-manager/TC2030-CTX_1.pdf
tagconnect/TC2030-IDC-NL-Datasheet-Rev-B.pdf https://www.tag-connect.com/wp-content/uploads/bsk-pdf-manager/2019/12/TC2030-IDC-NL-Datasheet-Rev-B.pdf
samsung/CL05A105KA5NQN.html https://product.samsungsem.com/mlcc/CL05A105KA5NQN.do
samsung/CL05A475KP5NRN.html https://product.samsungsem.com/mlcc/CL05A475KP5NRN.do
samsung/CL05A475MP5NRN.html https://product.samsungsem.com/mlcc/CL05A475MP5NRN.do
samsung/CL05B104KO5NNN.html https://product.samsungsem.com/mlcc/CL05B104KO5NNN.do
samsung/CL10A106KP8NNN.html https://product.samsungsem.com/mlcc/CL10A106KP8NNN.do
samsung/CL10A106MA8NRN.html https://product.samsungsem.com/mlcc/CL10A106MA8NRN.do
rak4630/rak4630_pinout.svg  $RAK/rak4630_pinout.svg
rak4630/schematic-1.png     $RAK/schematic-1.png
rak4630/schematic-2.png     $RAK/schematic-2.png
rak4630/pcb_footprint.png   $RAK/pcb_footprint.png
rak4630/mechanical_drawing.png $RAK/mechanical_drawing.png
EOF

# Vendors revise datasheets in place: a mismatch means re-read, not re-download.
(cd datasheets && shasum -a 256 -c ../datasheets.sha256 --quiet) && echo "datasheets: all checksums match"
