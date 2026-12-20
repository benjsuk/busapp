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
keys = {}
for event in events:
    match = re.search(r"([a-f0-9-]{36})\.kml", json.dumps(event.get("KML", "")), re.I)
    if match:
        keys.setdefault(match.group(1), event)
assert keys, "No Stagecoach scheduled KML references returned"
for key in sorted(keys)[:3]:
    raw=get("/api/journey/" + key)
    xml = ET.fromstring(raw)
    print("Event:",json.dumps(keys[key])[:3500])
    print("KML sample:",raw[:2500].decode(errors="replace"))
    print("Placemark names:",[p.findtext("{*}name") for p in xml.iterfind(".//{*}Placemark")][:40])
    points = len(list(xml.iterfind(".//{*}Point")))
    lines = len(list(xml.iterfind(".//{*}LineString")))
    assert points > 1, (key, points, lines)
    print(f"Scheduled route retrieved: {points} stops, {lines} line strings")
assert b"busmap-41" in get("/sw.js")
print("Live version bundle verified")
import io, zipfile
url="https://opendata.stagecoachbus.com/stagecoach-sblb-route-schedule-data-transxchange_2_4.zip"
with urllib.request.urlopen(urllib.request.Request(url,headers={"User-Agent":"Busmap CI"}),timeout=90) as r:
    z=zipfile.ZipFile(io.BytesIO(r.read()))
print("TXC files",len(z.namelist()),z.namelist()[:10])
for filename in z.namelist():
    if "26" in filename and filename.endswith(".xml"):
        root=ET.fromstring(z.read(filename))
        print("TXC example",filename)
        for name in ("Service","VehicleJourney","JourneyPattern","JourneyPatternTimingLink","RouteLink","StopPoint","AnnotatedStopPointRef"):
            x=root.find(".//{*}"+name)
            if x is not None:
                print(name,ET.tostring(x,encoding="unicode")[:4500])
        break
