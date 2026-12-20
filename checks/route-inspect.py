"""Verify scheduled Stagecoach route references against the live gateway."""
import json
import re
import urllib.request
import xml.etree.ElementTree as ET

BASE = "https://busapp.benjs.uk"
def get(path):
    req = urllib.request.Request(BASE + path, headers={"User-Agent": "Busmap CI"})
    with urllib.request.urlopen(req, timeout=30) as response:
        return response.read()

data = json.loads(get("/api/stops?lat=57.4808&lng=-4.2253"))
events = data.get("Events", {}).get("Event", [])
keys = set()
for event in events:
    match = re.search(r"([a-f0-9-]{36})\.kml", json.dumps(event.get("KML", "")), re.I)
    if match:
        keys.add(match.group(1))
assert keys, "No Stagecoach scheduled KML references returned"
for key in sorted(keys)[:3]:
    xml = ET.fromstring(get("/api/journey/" + key))
    points = len(list(xml.iterfind(".//{*}Point")))
    lines = len(list(xml.iterfind(".//{*}LineString")))
    assert points > 1 and lines > 0, (key, points, lines)
    print(f"Scheduled route retrieved: {points} stops, {lines} line strings")
assert b"busmap-41" in get("/sw.js")
print("Live version bundle verified")
