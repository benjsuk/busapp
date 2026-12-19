import csv
import io
import json
import re
import urllib.request
import zipfile
from collections import Counter
from google.transit import gtfs_realtime_pb2

def download(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent":"Busmap data integration"}), timeout=20) as response:
        return response.read()

static = download("https://cdn.ember.to/gtfs/static/Ember_GTFS_latest.zip")
print("STATIC BYTES",len(static))
with zipfile.ZipFile(io.BytesIO(static)) as z:
    for name in z.namelist():
        if not name.endswith(".txt"):continue
        rows=list(csv.DictReader(io.TextIOWrapper(z.open(name),encoding="utf-8-sig")))
        print("STATIC",name,len(rows),json.dumps(rows[:2])[:2000])
        if name=="stops.txt":print("INVERNESS",json.dumps([r for r in rows if "inverness" in r.get("stop_name","").lower()])[:4000])
        if name=="calendar_dates.txt":print("CALENDAR RANGE",min(r["date"] for r in rows),max(r["date"] for r in rows))
        if name=="calendar.txt":print("CALENDAR RANGE",min(r["start_date"] for r in rows),max(r["end_date"] for r in rows))
        if name=="stop_times.txt":print("PICKUP",Counter(r.get("pickup_type","") for r in rows), "DROPOFF", Counter(r.get("drop_off_type","") for r in rows))
raw=download("https://api.ember.to/v1/gtfs/realtime/")
feed=gtfs_realtime_pb2.FeedMessage();feed.ParseFromString(raw)
print("REALTIME",len(raw),len(feed.entity),feed.header)
for field in ("vehicle","trip_update","alert"):
    entities=[e for e in feed.entity if e.HasField(field)]
    print("ENTITIES",field,len(entities))
    if entities:print(entities[0])
site=download("https://www.ember.to/map/").decode()
for src in re.findall(r'<script[^>]+src="([^"]+)"',site):
    if not src.startswith("/") or not ("e756" in src or "app-" in src):continue
    js=download("https://www.ember.to"+src).decode()
    for endpoint in sorted(set(re.findall(r'GET /v1/[^"\x27`\s]+',js))):
        if re.search(r'map|gtfs|stops|journeys|live',endpoint,re.I): print("PUBLIC CANDIDATE",endpoint)
