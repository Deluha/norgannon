#!/bin/bash
# Download daily weather records of 58 stations and build two CSV files with real gaps.
#
#   ./fetch_ghcn.sh [FOLDER]        FOLDER is "data" by default, which git ignores
#
# Source: NOAA Global Historical Climatology Network Daily (GHCN-Daily), public bucket
# noaa-ghcn-pds. About 165 MB in 58 files; a file already there is not fetched again.
# Result: vermont.csv (46 stations) and australia.csv (11 stations; the twelfth has no
# rows in 2014 to 2023), one row per station and day that has a value for the highest or
# lowest temperature or for rain. NOAA may revise records, so counts can move a little.
set -euo pipefail
folder=${1:-data}
mkdir -p "$folder/stations"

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

printf '%s\n' $vermont $australia | xargs -P 4 -I ID sh -c '
  [ -s "$1/stations/ID.csv" ] ||
    { curl -fsS --retry 3 -o "$1/stations/ID.part" \
        https://noaa-ghcn-pds.s3.amazonaws.com/csv/by_station/ID.csv &&
      mv "$1/stations/ID.part" "$1/stations/ID.csv"; }' sh "$folder"

build() { # name, station ids
  python3 -I - "$folder" "$@" <<'PYTHON'
import csv, sys

folder, name, *stations = sys.argv[1:]
rows = {}
for station in stations:
    with open(f"{folder}/stations/{station}.csv", newline="") as handle:
        for record in csv.reader(handle):  # station, yyyymmdd, element, value, flags
            if record[0] != station or not "2014" <= record[1][:4] <= "2023":
                continue
            if record[2] in ("TMAX", "TMIN", "PRCP"):
                day = f"{record[1][:4]}-{record[1][4:6]}-{record[1][6:]}"
                rows.setdefault((station, day), {})[record[2]] = record[3]
with open(f"{folder}/{name}.csv", "w", newline="") as handle:
    out = csv.writer(handle)
    out.writerow(["station", "date", "tmax", "tmin", "prcp"])
    for (station, day), values in sorted(rows.items()):
        out.writerow([station, day, *(values.get(e, "") for e in ("TMAX", "TMIN", "PRCP"))])
print(f"{folder}/{name}.csv: {len(rows):,} rows")
PYTHON
}
build vermont $vermont
build australia $australia
