"""Check actual Stagecoach scheduled routes against the published track index."""
import json
import urllib.request
import urllib.error
import urllib.parse
import xml.etree.ElementTree as ET
from datetime import datetime, timedelta, timezone

BASE = "https://busapp.benjs.uk"
def get(path):
    req = urllib.request.Request(BASE + path, headers={"User-Agent": "Busmap CI"})
    with urllib.request.urlopen(req, timeout=30) as response:
        return response.read()

tomorrow = (datetime.now(timezone.utc) + timedelta(days=1)).replace(hour=9,minute=0,second=0,microsecond=0)
data = json.loads(get("/api/stops?lat=57.4808&lng=-4.2253&at="+str(int(tomorrow.timestamp()*1000))))
events = data.get("Events", {}).get("Event", [])
matched = set()
attempted = set()
for event in events:
    trip = event.get("Trip", {})
    service = trip.get("Service", {})
    line = service.get("ServiceNumber")
    if trip.get("Operator") == "Ember" or not line or line in attempted:
        continue
    t = event.get("ScheduledDepartureTime",{}).get("value")
    if not t or not trip.get("TripId") or not event.get("StopLabel"):
        continue
    attempted.add(line)
    at = int(datetime.fromisoformat(t.replace("Z","+00:00")).timestamp()*1000)
    direction = {"inbound":"I","outbound":"O"}.get(service.get("Direction"),"U")
    dest = trip.get("DestinationBoard","").encode().hex()
    path = "/api/journey/sc-"+"~".join([line,trip["TripId"],event["StopLabel"],str(at),direction,dest])
    try:
        xml = ET.fromstring(get(path))
    except urllib.error.HTTPError as exc:
        print("Unmatched",line,trip["TripId"],event["StopLabel"],t,exc.code)
        continue
    points = len(list(xml.iterfind(".//{*}Point")))
    shape = xml.find(".//{*}LineString/{*}coordinates")
    assert points > 1 and shape is not None and len(shape.text.split())>points
    print(f"Stagecoach {line}: {points} ordered stops, {len(shape.text.split())} road geometry points")
    matched.add(line)
    if len(matched)>=5:
        break
assert matched, "No matching Stagecoach routes from the official archive"
import re
from pathlib import Path
version = re.search(r'^version = "([^"]+)"',Path("Cargo.toml").read_text(),re.M).group(1)
assert ("busmap-"+version).encode() in get("/sw.js")
print("Live published route previews verified:",sorted(matched))
