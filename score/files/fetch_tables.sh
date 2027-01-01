#!/bin/bash
# Downloads the public tables anew, and cuts weather.csv, rivers.csv, bikes.csv and gauges.csv out of
# them:
#
#     ./fetch_tables.sh OUT
#
# The tables beside this script are kept as they are: name another folder. See SOURCES.md. It also
# writes four that are too large to be kept here: vermont.csv (46 stations), australia.csv (11
# stations; the twelfth has no rows in 2014 to 2023), hour.csv (two years of bike hire) and alaska.csv
# (116 gauges, three years). `cargo score --calendar` checks all eight.
# About 175 MB. A file that is already there is not fetched again.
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
  { curl -fsS --retry 3 -o "$out/gauges.part" \
      "https://raw.githubusercontent.com/DOI-USGS/EflowStats/$commit/inst/extdata/old_code_example/ObservedStreamflowByBasin.zip" &&
    mv "$out/gauges.part" "$out/gauges.zip"; }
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

# --- bikes: bike hire in Washington by the hour, from the UCI Machine Learning Repository. The last
# quarter of 2012, with every column. It holds the days of Hurricane Sandy.
[ -s "$out/bikes.zip" ] ||
  { curl -fsSL --retry 3 -o "$out/bikes.part" \
      "https://archive.ics.uci.edu/static/public/275/bike+sharing+dataset.zip" &&
    mv "$out/bikes.part" "$out/bikes.zip"; }
python3 -I - "$out" <<'PYTHON'
import hashlib, sys, zipfile

folder = sys.argv[1]
with zipfile.ZipFile(f"{folder}/bikes.zip") as bikes:
    hours = bikes.read("hour.csv")
if hashlib.sha256(hours).hexdigest() != "e03de4ee4ef4dc376ac6e04bf829673c6269e8eba5c60fa121640fa2f829504f":
    sys.exit("hour.csv is not the file that was measured")
header, *rows = hours.splitlines(keepends=True)
part = [row for row in rows if row.split(b",")[1] >= b"2012-10-01"]
for name, some in ("hour", rows), ("bikes", part):
    with open(f"{folder}/{name}.csv", "wb") as handle:
        handle.writelines([header, *some])
    print(f"{name}.csv: {len(some):,} rows")
PYTHON

# --- gauges: daily discharge in Alaska, from the service of the USGS. One request for each year. The
# part is the six gauges with the numbers from 15238648 to 15239060. Two of them measure nothing in
# winter. The USGS may revise its records, so counts can move a little.
for year in 2021 2022 2023; do
  [ -s "$out/alaska-$year.json" ] ||
    { curl -fsS --compressed --retry 3 -o "$out/alaska-$year.part" \
        "https://waterservices.usgs.gov/nwis/dv/?format=json&stateCd=ak&parameterCd=00060&statCd=00003&startDT=$year-01-01&endDT=$year-12-31&siteStatus=all" &&
      mv "$out/alaska-$year.part" "$out/alaska-$year.json"; }
done
python3 -I - "$out" <<'PYTHON'
import json, sys

folder = sys.argv[1]
flow = {}
for year in 2021, 2022, 2023:
    with open(f"{folder}/alaska-{year}.json") as handle:
        for series in json.load(handle)["value"]["timeSeries"]:
            site = series["sourceInfo"]["siteCode"][0]["value"]
            # A gauge may have a second instrument. The first value of a day counts.
            for instrument in series["values"]:
                for one in instrument["value"]:
                    flow.setdefault((site, one["dateTime"][:10]), one["value"])
rows = sorted((*key, value) for key, value in flow.items())
part = [row for row in rows if "15238648" <= row[0] <= "15239060"]
for name, some in ("alaska", rows), ("gauges", part):
    with open(f"{folder}/{name}.csv", "w", newline="") as handle:
        handle.write("site,date,discharge\n")
        handle.writelines(",".join(row) + "\n" for row in some)
    print(f"{name}.csv: {len(some):,} rows")
PYTHON
