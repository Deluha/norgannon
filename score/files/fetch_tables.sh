#!/bin/bash
# Downloads the public tables anew, and cuts weather.csv and rivers.csv out of them:
#
#     ./fetch_tables.sh OUT
#
# The tables beside this script are kept as they are: name another folder. See SOURCES.md. It also
# writes two that are too large to be kept here, vermont.csv (46 stations) and australia.csv (11
# stations; the twelfth has no rows in 2014 to 2023). `cargo score --calendar` checks all four.
# About 165 MB. A file that is already there is not fetched again.
set -euo pipefail
export LC_ALL=C
here=$(cd "$(dirname "$0")" && pwd)
out=$(mkdir -p "$1" && cd "$1" && pwd)
[ "$out" != "$here" ] || { echo "name another folder" >&2; exit 2; }
mkdir -p "$out/stations"

# --- weather: NOAA Global Historical Climatology Network Daily, public bucket noaa-ghcn-pds.
# NOAA may revise its records, so counts can move a little.
vermont="
USC00430193 USC00430277 USC00430661 USC00430842 USC00430921 USC00431243 USC00431363
USC00431565 USC00431580 USC00431705 USC00432314 USC00432769 USC00432773 USC00432843
USC00433192 USC00434115 USC00434120 USC00434122 USC00434189 USC00434290 USC00434748
USC00434942 USC00435273 USC00435376 USC00435416 USC00435490 USC00435542 USC00435733
USC00435768 USC00435982 USC00436335 USC00436391 USC00436893 USC00436995 USC00437054
USC00437098 USC00437607 USC00437612 USC00438169 USC00438172 USC00438556 USC00438597
USC00438640 USC00438652 USC00439984 USC00439988
"
australia="
ASN00003030 ASN00009541 ASN00014401 ASN00027058 ASN00054003 ASN00071041 ASN00072160
ASN00087031 ASN00092027 ASN00094191 ASN00097072 ASN00097083
"
# shellcheck disable=SC2086
printf '%s\n' $vermont $australia | xargs -P 4 -I ID sh -c '
  [ -s "$1/stations/ID.csv" ] ||
    { curl -fsS --retry 3 -o "$1/stations/ID.part" \
        https://noaa-ghcn-pds.s3.amazonaws.com/csv/by_station/ID.csv &&
      mv "$1/stations/ID.part" "$1/stations/ID.csv"; }' sh "$out"

build() { # name, first year, last year, station ids
  python3 -I - "$out" "$@" <<'PYTHON'
import csv, sys

folder, name, first, last, *stations = sys.argv[1:]
rows = {}
for station in stations:
    with open(f"{folder}/stations/{station}.csv", newline="") as handle:
        for record in csv.reader(handle):  # station, yyyymmdd, element, value, flags
            if record[0] != station or not first <= record[1][:4] <= last:
                continue
            if record[2] in ("TMAX", "TMIN", "PRCP"):
                day = f"{record[1][:4]}-{record[1][4:6]}-{record[1][6:]}"
                rows.setdefault((station, day), {})[record[2]] = record[3]
with open(f"{folder}/{name}.csv", "w", newline="") as handle:
    out = csv.writer(handle, lineterminator="\n")
    out.writerow(["station", "date", "tmax", "tmin", "prcp"])
    for (station, day), values in sorted(rows.items()):
        out.writerow([station, day, *(values.get(e, "") for e in ("TMAX", "TMIN", "PRCP"))])
print(f"{name}.csv: {len(rows):,} rows")
PYTHON
}
# shellcheck disable=SC2086
build vermont 2014 2023 $vermont
# shellcheck disable=SC2086
build australia 2014 2023 $australia
# The second half of the list, and the last year.
# shellcheck disable=SC2046,SC2086
build weather 2023 2023 $(printf '%s\n' $vermont | tail -n 23)

# --- rivers: daily discharge from USGS gauges in New Jersey, as the package EflowStats of the USGS
# carries it. The service of the USGS itself has the same and far more.
commit=b7766ed974b4c8f49d5fee03208273fe7abf87c7
[ -s "$out/gauges.zip" ] ||
  curl -fsS --retry 3 -o "$out/gauges.zip" \
    "https://raw.githubusercontent.com/DOI-USGS/EflowStats/$commit/inst/extdata/old_code_example/ObservedStreamflowByBasin.zip"
python3 -I - "$out" <<'PYTHON'
import re, sys, zipfile

folder = sys.argv[1]
rows = []
with zipfile.ZipFile(f"{folder}/gauges.zip") as gauges:
    for name in gauges.namelist():
        if not re.search("dailystream", name, re.I):
            continue
        for line in gauges.read(name).decode("latin1").splitlines():
            cells = line.split("\t")  # agency, site, date, discharge, code
            if cells[0] == "USGS" and cells[2][:4] == "1977" and cells[3].strip():
                rows.append((cells[1], cells[2], cells[3]))
with open(f"{folder}/rivers.csv", "w", newline="") as handle:
    handle.write("site,date,discharge\n")
    handle.writelines(",".join(row) + "\n" for row in sorted(rows))
print(f"rivers.csv: {len(rows):,} rows")
PYTHON
