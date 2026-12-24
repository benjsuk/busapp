"""Index the Stagecoach Bluebird/Highlands published TransXChange timetable."""
import hashlib
import io
import json
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from pathlib import Path

out = Path(sys.argv[1])
url = "https://opendata.stagecoachbus.com/stagecoach-sblb-route-schedule-data-transxchange_2_4.zip"
with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent":"Busmap timetable"}), timeout=90) as response:
    archive_bytes = response.read()
    archive = zipfile.ZipFile(io.BytesIO(archive_bytes))

def write(name, value):
    path = out / (name + ".json")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, separators=(",", ":"), ensure_ascii=False))

def txt(element, path, default=""):
    item = element.find(path)
    return item.text.strip() if item is not None and item.text else default

def seconds(value):
    m = re.fullmatch(r"PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?", value)
    if not m:
        return 0
    h, minute, sec = (float(v or 0) for v in m.groups())
    return round(h * 3600 + minute * 60 + sec)

def clock(value):
    h,m,s = map(int,value.split(":"))
    return h * 3600 + m * 60 + s

def day_mask(trip):
    days = trip.find("OperatingProfile/RegularDayType/DaysOfWeek")
    if days is None:
        return 127
    order = ["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"]
    groups = {"MondayToFriday":range(1,6),"MondayToSaturday":range(1,7),"Weekend":(0,6),"MondayToSunday":range(7)}
    mask=0
    for child in days:
        for day in groups.get(child.tag,[order.index(child.tag)] if child.tag in order else []):
            mask |= 1 << day
    return mask or 127

def safe(value):
    return bool(re.fullmatch(r"[A-Za-z0-9_-]{1,40}", value))

index = defaultdict(list)
shapes = {}
for filename in archive.namelist():
    if not filename.endswith(".xml"):
        continue
    root = ET.fromstring(archive.read(filename))
    for elem in root.iter():
        elem.tag = elem.tag.rsplit("}",1)[-1]
    names = {}
    for stop in root.findall(".//AnnotatedStopPointRef"):
        name, locality = txt(stop,"CommonName"), txt(stop,"LocalityName")
        names[txt(stop,"StopPointRef")] = f"{locality}, {name}" if locality and locality not in name else name
    links = {}
    for link in root.findall(".//RouteLink"):
        coords = []
        for loc in link.findall("Track/Mapping/Location"):
            try:
                coords.append([round(float(txt(loc,"Latitude")),6),round(float(txt(loc,"Longitude")),6)])
            except ValueError:
                continue
        links[link.get("id")] = coords
    sections = {s.get("id"):s.findall("JourneyPatternTimingLink") for s in root.findall(".//JourneyPatternSection")}
    patterns = {}
    for service in root.findall(".//Service"):
        start = txt(service,"OperatingPeriod/StartDate","2000-01-01")
        end = txt(service,"OperatingPeriod/EndDate","2099-12-31")
        for pattern in service.findall(".//JourneyPattern"):
            timing = [link for ref in txt(pattern,"JourneyPatternSectionRefs").split() for link in sections.get(ref,[])]
            if not timing:
                continue
            calls, shape, offsets = [], [], []
            elapsed = 0
            for link in timing:
                points = links.get(txt(link,"RouteLinkRef"),[])
                if len(points) < 2:
                    break
                if not calls:
                    stop_id = txt(link,"From/StopPointRef")
                    calls.append([stop_id,names.get(stop_id,stop_id),*points[0]])
                    offsets.append(0)
                elapsed += seconds(txt(link,"From/WaitTime")) + seconds(txt(link,"RunTime"))
                stop_id = txt(link,"To/StopPointRef")
                calls.append([stop_id,names.get(stop_id,stop_id),*points[-1]])
                offsets.append(elapsed)
                shape.extend(points if not shape or shape[-1]!=points[0] else points[1:])
            else:
                if len(calls)<2 or len(shape)<2:
                    continue
                key = hashlib.sha256(json.dumps([calls,shape],separators=(",", ":")).encode()).hexdigest()[:24]
                shapes[key] = [calls,shape]
                patterns[pattern.get("id")] = (key,offsets,start,end,txt(pattern,"Direction"),txt(pattern,"DestinationDisplay"),timing)
    for trip in root.findall(".//VehicleJourney"):
        code=txt(trip,"Operational/TicketMachine/JourneyCode")
        line=txt(trip,"LineRef").rsplit(":",1)[-1]
        pattern=patterns.get(txt(trip,"JourneyPatternRef"))
        if not pattern or not safe(code) or not safe(line):
            continue
        try:
            departure=clock(txt(trip,"DepartureTime"))
        except ValueError:
            continue
        key,offsets,start,end,direction,dest,timing=pattern
        # Journey-specific timing link overrides can alter running time.
        overrides={txt(o,"JourneyPatternTimingLinkRef"):o for o in trip.findall("VehicleJourneyTimingLink")}
        if overrides:
            elapsed=0
            offsets=[0]
            for link in timing:
                override=overrides.get(link.get("id"))
                run=txt(override,"RunTime") if override is not None else ""
                wait=txt(override,"From/WaitTime") if override is not None else ""
                elapsed+=seconds(wait or txt(link,"From/WaitTime"))+seconds(run or txt(link,"RunTime"))
                offsets.append(elapsed)
        index[(line.upper(),code)].append([key,departure,offsets,start,end,direction,txt(trip,"DestinationDisplay",dest),day_mask(trip)])
for key,shape in shapes.items():
    write("shape/"+key,shape)
# Coordinates must remain visible even when a stop has no upcoming service.
stop_locations = {}
for calls, _ in shapes.values():
    for stop_id, name, lat, lng in calls:
        stop_locations[stop_id] = [name, lat, lng]
write("stops", stop_locations)
routes = defaultdict(list)
for (line,code),variants in index.items():
    for variant in variants:
        calls=shapes[variant[0]][0]
        routes[line].append([*variant[:7],code,[c[0] for c in calls],calls[-1][1],variant[7]])
for line,variants in routes.items():
    write("route/"+line,variants)
write("manifest", {"generation":hashlib.sha256(archive_bytes).hexdigest()[:20]})
print(f"Indexed {len(shapes)} full route patterns and {len(index)} Stagecoach journey codes")
# This is an actual Inverness 26A trip code reported by the Stagecoach feed.
print("26A route timetable variants:",len(routes.get("26A",[])))
assert len(shapes)>100 and len(index)>1000
