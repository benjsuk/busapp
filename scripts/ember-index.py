"""Build a compact index of Ember's published GTFS schedule."""
import csv
import io
import json
import sys
import zipfile
import urllib.request
from collections import defaultdict
from datetime import date, timedelta
from pathlib import Path

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
request = urllib.request.Request("https://cdn.ember.to/gtfs/static/Ember_GTFS_latest.zip", headers={"User-Agent":"Busmap/0.2 transit data"})
with urllib.request.urlopen(request, timeout=90) as response:
    archive = zipfile.ZipFile(io.BytesIO(response.read()))
def rows(name):
    with archive.open(name+".txt") as file:
        return list(csv.DictReader(io.TextIOWrapper(file,encoding="utf-8-sig")))
def write(name, value):
    path = out / (name+".json")
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_text(json.dumps(value,separators=(",",":"),ensure_ascii=False))
def seconds(value):
    h,m,s=map(int,value.split(":"))
    return h*3600+m*60+s
stops={r["stop_id"]:[r["stop_name"],float(r["stop_lat"]),float(r["stop_lon"])] for r in rows("stops")}
trips={r["trip_id"]:[r["route_id"],r["service_id"],r["trip_headsign"],r["shape_id"]] for r in rows("trips")}
calendars={r["service_id"]:r for r in rows("calendar")}
exceptions={(r["service_id"],r["date"]):r["exception_type"] for r in rows("calendar_dates")}
days=defaultdict(list)
today=date.today()
for offset in range(-2,35):
    day=today+timedelta(days=offset)
    stamp=day.strftime("%Y%m%d")
    weekday=day.strftime("%A").lower()
    for service, r in calendars.items():
        exception=exceptions.get((service,stamp))
        if exception=="1" or (exception!="2" and r["start_date"]<=stamp<=r["end_date"] and r[weekday]=="1"):
            days[stamp].append(service)
calls=defaultdict(list)
tripcalls=defaultdict(list)
for r in rows("stop_times"):
    call=[r["trip_id"],int(r["stop_sequence"]),seconds(r["arrival_time"]),seconds(r["departure_time"]),int(r["pickup_type"]),int(r["drop_off_type"])]
    calls[r["stop_id"]].append(call)
    tripcalls[r["trip_id"]].append([r["stop_id"],*call[1:]])
for trip, records in tripcalls.items():
    records.sort(key=lambda row:row[1])
    trips[trip].append(records)
    write("trip/"+trip,trips[trip])
# Geographic cells contain boarding data. The trip index carries full stop sequences.
cells=defaultdict(dict)
for ident, stop in stops.items():
    cell=f"{int(stop[1]*20)}_{int(stop[2]*20//1)}"
    cells[cell][ident]=[*stop,calls[ident]]
for cell, records in cells.items():write("cell/"+cell,records)
write("stops",stops)
write("calendar",days)
write("trips",{k:v[:4] for k,v in trips.items()})
shapes=defaultdict(list)
for r in rows("shapes"):
    shapes[r["shape_id"]].append((int(r["shape_pt_sequence"]),round(float(r["shape_pt_lat"]),6),round(float(r["shape_pt_lon"]),6)))
for ident, points in shapes.items():
    points.sort()
    write("shape/"+ident,[[p[1],p[2]] for p in points])
print(f"Indexed {len(stops)} stops and {len(trips)} trips in {len(cells)} cells")
