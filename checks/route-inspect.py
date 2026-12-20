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

# Exercise each route 1 departure at Falcon Square, rather than only the first
# departure on a line. Include the neighbouring timetable call the UI uses.
falcon_matches=0
for query_at in [None, tomorrow]:
    target = "/api/stops?lat=57.479&lng=-4.222"
    if query_at:
        target += "&at="+str(int(query_at.timestamp()*1000))
    board=json.loads(get(target))
    names={s["StopLabel"]:s.get("Name","") for s in board.get("Stops",{}).get("Stop",[])}
    events=board.get("Events",{}).get("Event",[])
    count={"1":0,"5A":0}
    for e in events:
        trip=e.get("Trip",{}); service=trip.get("Service",{})
        line=service.get("ServiceNumber")
        if line not in count or count[line]>=5 or "falcon" not in names.get(e["StopLabel"],"").lower():
            continue
        at=int(datetime.fromisoformat(e["ScheduledDepartureTime"]["value"].replace("Z","+00:00")).timestamp()*1000)
        direction={"inbound":"I","outbound":"O"}.get(service.get("Direction"),"U")
        dest=trip.get("DestinationBoard","")
        hints=[]
        for other in events:
            if other["StopLabel"]==e["StopLabel"] or other.get("Trip",{}).get("TripId")!=trip["TripId"] or other.get("Trip",{}).get("Service",{}).get("ServiceId")!=service["ServiceId"]:
                continue
            t=other.get("ScheduledDepartureTime",{}).get("value")
            if t:
                stamp=int(datetime.fromisoformat(t.replace("Z","+00:00")).timestamp()*1000)
                if abs(stamp-at)<=3600000:
                    hints.append((abs(stamp-at),other["StopLabel"],stamp))
        hint=min(hints) if hints else None
        path="/api/journey/sc-"+"~".join([line,trip["TripId"],e["StopLabel"],str(at),direction,dest.encode().hex()])
        if hint:path+="~"+hint[1]+"~"+str(hint[2])
        try:
            xml=ET.fromstring(get(path)); status=len(list(xml.iterfind(".//{*}Point")))
            if line=="1" and status>3 and xml.find(".//{*}LineString") is not None: falcon_matches+=1
        except urllib.error.HTTPError as ex:
            status=ex.read().decode(errors="replace")
        print("Falcon Square",line,trip["TripId"],e["StopLabel"],e["ScheduledDepartureTime"]["value"],direction,dest,"hint",hint,"result",status)
        count[line]+=1
        if all(n>=5 for n in count.values()):break

assert falcon_matches>=2, "Falcon Square route 1 full tracks unavailable"
