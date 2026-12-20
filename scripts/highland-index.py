"""Build a compact, timetable-derived position index for Highland Council buses.

The council's Passenger open-data portal publishes TransXChange, but not public
vehicle positions. Positions from this index are deliberately labelled estimates.
"""
import hashlib
import io
import json
import csv
import re
import sys
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from collections import defaultdict
from pathlib import Path
bng_to_wgs84=None

OUT = Path(sys.argv[1])
URL = "https://data.discoverpassenger.com/operator/highlandcouncilbuses/dataset/current/download/txc"
if len(sys.argv) > 2:
    payload = Path(sys.argv[2]).read_bytes()
else:
    with urllib.request.urlopen(urllib.request.Request(URL, headers={"User-Agent": "Busmap timetable"}), timeout=90) as response:
        payload = response.read()
archive = zipfile.ZipFile(io.BytesIO(payload)) if payload[:2] == b"PK" else None
files = [(name, archive.read(name)) for name in archive.namelist() if name.lower().endswith(".xml")] if archive else [("network.xml", payload)]

# TransXChange carries route stop references; current Highland files include
# unsuitable local mapping coordinates. Resolve those ATCO references against
# the DfT NaPTAN WGS84 feed before publishing the map index.
naptan={}
if len(sys.argv)==2:
    naptan_url="https://naptan.api.dft.gov.uk/v1/access-nodes?dataFormat=csv&atcoAreaCodes=670"
    with urllib.request.urlopen(urllib.request.Request(naptan_url,headers={"User-Agent":"Busmap stop index"}),timeout=60) as response:
        rows=csv.DictReader(io.TextIOWrapper(response,encoding="utf-8-sig"))
        naptan={r.get("ATCOCode",""):(float(r["Latitude"]),float(r["Longitude"])) for r in rows if r.get("ATCOCode") and r.get("Latitude") and r.get("Longitude")}

def text(node, path, default=""):
    item = node.find(path) if node is not None else None
    return item.text.strip() if item is not None and item.text else default

def seconds(value):
    m = re.fullmatch(r"PT(?:(\d+)H)?(?:(\d+)M)?(?:(\d+(?:\.\d+)?)S)?", value or "")
    return round(float(m[1] or 0)*3600 + float(m[2] or 0)*60 + float(m[3] or 0)) if m else 0

def clock(value):
    try:
        h,m,s = map(int, value.split(":")); return h*3600+m*60+s
    except (ValueError, AttributeError):
        return None

def days(node):
    d = node.find("OperatingProfile/RegularDayType/DaysOfWeek")
    if d is None: return 127
    order = {n:i for i,n in enumerate(["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"])}
    groups = {"MondayToFriday":range(1,6),"MondayToSaturday":range(1,7),"MondayToSunday":range(7),"Weekend":(0,6)}
    mask = 0
    for item in d:
        for day in groups.get(item.tag, [order[item.tag]] if item.tag in order else []): mask |= 1 << day
    return mask or 127

def special_dates(node, kind):
    return [item.text.strip() for item in node.findall(f"OperatingProfile/SpecialDaysOperation/DaysOf{kind}/Date") if item.text]

patterns = {}
stats={"files":len(files),"services":0,"patterns":0,"vehicleJourneys":0,"matchedJourneys":0,"timetableTrips":0}
for filename, raw in files:
    try: root = ET.fromstring(raw)
    except ET.ParseError: continue
    for el in root.iter(): el.tag = el.tag.rsplit("}",1)[-1]
    names, locations, links = {}, {}, {}
    # Full StopPoint definitions carry the coordinates; the annotations used in
    # journey links usually contain only names and references to these records.
    for stop in root.findall(".//StopPoint"):
        ident=stop.get("id") or text(stop,"AtcoCode") or text(stop,"StopPointRef")
        lat=text(stop,"Place/Location/Latitude") or text(stop,"Location/Latitude") or text(stop,"Latitude")
        lng=text(stop,"Place/Location/Longitude") or text(stop,"Location/Longitude") or text(stop,"Longitude")
        try:
            point=[round(float(lat),6),round(float(lng),6)]
            for key in {ident,text(stop,"AtcoCode"),text(stop,"StopPointRef")}:
                if key: locations[key]=point
        except ValueError: pass
    for stop in root.findall(".//AnnotatedStopPointRef"):
        ident = text(stop,"StopPointRef")
        name, locality = text(stop,"CommonName",ident), text(stop,"LocalityName")
        names[ident] = f"{locality}, {name}" if locality and locality not in name else name
        if ident in naptan: locations[ident]=list(naptan[ident])
        lat = text(stop,"Latitude") or text(stop,"Location/Latitude")
        lng = text(stop,"Longitude") or text(stop,"Location/Longitude")
        try: locations[ident] = [round(float(lat),6),round(float(lng),6)]
        except ValueError: pass
    for link in root.findall(".//RouteLink"):
        points=[]
        for loc in link.findall("Track/Mapping/Location"):
            try:
                lat,lng=float(text(loc,"Latitude")),float(text(loc,"Longitude"))
                if 0.6<lat<1.3 and 0<lng<0.7:
                    if bng_to_wgs84 is None:
                        from pyproj import Transformer
                        bng_to_wgs84=Transformer.from_crs(27700,4326,always_xy=True)
                    lng,lat=bng_to_wgs84.transform(lng*1000000,lat*1000000)
                points.append([round(lat,6),round(lng,6)])
            except ValueError: pass
        links[link.get("id")] = points
    sections={s.get("id"):s.findall("JourneyPatternTimingLink") for s in root.findall(".//JourneyPatternSection")}
    patterns_by_ref={}
    service_by_id={}
    for service in root.findall(".//Service"):
        stats["services"]+=1
        line = text(service,"Lines/Line/LineName") or text(service,"ServiceCode") or text(service,"Description") or "HC"
        line = re.sub(r"[^A-Za-z0-9 -]", "", line).strip()[:24] or "HC"
        start=text(service,"OperatingPeriod/StartDate","2000-01-01")
        end=text(service,"OperatingPeriod/EndDate","2099-12-31")
        service_by_id[service.get("id")]=(line,start,end)
        for pattern in service.findall(".//JourneyPattern"):
            stats["patterns"]+=1
            refs=text(pattern,"JourneyPatternSectionRefs").split() or [text(ref,".") for ref in pattern.findall("JourneyPatternSectionRefs/JourneyPatternSectionRef")]
            timing=[link for ref in refs for link in sections.get(ref,[])]
            calls=[]; path=[]; elapsed=0
            for link in timing:
                a=text(link,"From/StopPointRef"); b=text(link,"To/StopPointRef")
                segment=links.get(text(link,"RouteLinkRef"),[])
                if not calls:
                    point=locations.get(a) or (segment[0] if segment else None)
                    if not point: break
                    calls.append([a,names.get(a,a),*point,0])
                elapsed += seconds(text(link,"From/WaitTime"))+seconds(text(link,"RunTime"))
                point=locations.get(b) or (segment[-1] if segment else None)
                if not point: break
                calls.append([b,names.get(b,b),*point,elapsed])
                if segment: path.extend(segment if not path or path[-1]!=segment[0] else segment[1:])
            if len(calls)<2: continue
            if len(path)<2 or any(not (49 <= pt[0] <= 61 and -9 <= pt[1] <= 2) for pt in path): path=[[c[2],c[3]] for c in calls]
            ident=hashlib.sha1((filename+"|"+str(pattern.get("id"))+"|"+line).encode()).hexdigest()[:12]
            direction=text(pattern,"Direction")
            dest=text(pattern,"DestinationDisplay") or calls[-1][1]
            indexed={"id":ident,"line":line,"destination":dest,"direction":direction,"start":start,"end":end,"calls":calls,"shape":path,"trips":[]}
            patterns[ident]=indexed
            patterns_by_ref[pattern.get("id")]=indexed
    for trip in root.findall(".//VehicleJourney"):
        stats["vehicleJourneys"]+=1
        ref=text(trip,"JourneyPatternRef")
        direct=patterns_by_ref.get(ref)
        depart=clock(text(trip,"DepartureTime"))
        code=text(trip,"Operational/TicketMachine/JourneyCode") or text(trip,"VehicleJourneyCode") or ref
        service=service_by_id.get(text(trip,"ServiceRef"))
        if direct: stats["matchedJourneys"]+=1
        if depart is not None: stats["timetableTrips"]+=1
        if direct and depart is not None and (service is None or service[0]==direct["line"]):
            direct["trips"].append([code,depart,days(trip),special_dates(trip,"Operation"),special_dates(trip,"NonOperation")])

# Remove patterns with no usable public departures and keep one shared route shape per trip.
records=[{k:v for k,v in p.items() if not k.startswith("_")} for p in patterns.values() if p["trips"]]
OUT.mkdir(parents=True,exist_ok=True)
(OUT/"network.json").write_text(json.dumps(records,separators=(",",":"),ensure_ascii=False))
generation=hashlib.sha256(payload).hexdigest()[:20]
(OUT/"manifest.json").write_text(json.dumps({"generation":generation,"patterns":len(records)},separators=(",",":")))
print(f"Parsed Highland TransXChange: {stats}")
print(f"Indexed {len(records)} Highland Council patterns")
assert records, "No timetable patterns could be extracted"
