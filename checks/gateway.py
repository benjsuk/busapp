"""Check public native API routes using public Inverness locations."""
import json
import urllib.request
import urllib.error
import urllib.parse
import uuid
import math

BASE = "https://busapp.benjs.uk/api/desktop/"
def call(path, body=None):
    request = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body else None,
                                     headers={"Content-Type":"application/json", "User-Agent":"Busmap CI/0.2.0"})
    try:
        with urllib.request.urlopen(request,timeout=20) as response:
            return response.status,response.headers.get_content_type(),response.read()
    except urllib.error.HTTPError as e:
        return e.code,e.headers.get_content_type(),e.read()
token=str(uuid.uuid4())
status,_,raw=call("places",{"input":"12 Academy Street Inverness","lat":57.48,"lng":-4.22,"sessionToken":token})
assert status==200, f"Places API failed: {status} {raw[:250].decode(errors='replace')}"
suggestion=json.loads(raw)["suggestions"][0]["placePrediction"]
status,_,raw=call("place",{"id":suggestion["placeId"],"sessionToken":token})
assert status==200 and json.loads(raw)["location"]["latitude"]>57
print("Native Places autocomplete and coordinate retrieval passed.")
status,_,raw=call("session",{"style":"roadmap"})
if status!=200:
    print("Map Tiles API session unavailable:",json.loads(raw).get("status",status),json.loads(raw).get("reason",""))
else:
    session=json.loads(raw)["session"]
    z=16;lat=57.48;lng=-4.22
    x=int((lng+180)/360*2**z)
    y=int((1-math.asinh(math.tan(math.radians(lat)))/math.pi)/2*2**z)
    query=urllib.parse.urlencode({"session":session})
    status,ctype,raw=call(f"tile/{z}/{x}/{y}?"+query)
    assert status==200 and ctype.startswith("image/") and len(raw)>1000
    query=urllib.parse.urlencode({"session":session,"zoom":z,"north":57.49,"south":57.47,"east":-4.20,"west":-4.24})
    status,_,raw=call("viewport?"+query)
    assert status==200 and json.loads(raw)["copyright"]
    print("Google native tile and attribution retrieval passed.")

# Check Ember alongside the Stagecoach response, using a future morning.
from datetime import datetime, timedelta, timezone
future=(datetime.now(timezone.utc)+timedelta(days=1)).replace(hour=9,minute=0,second=0,microsecond=0)
def api(path):
    request=urllib.request.Request("https://busapp.benjs.uk/api/"+path,headers={"User-Agent":"Busmap CI/0.2.0","Accept":"application/json"})
    try:
        with urllib.request.urlopen(request,timeout=35) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        print("Gateway response",error.code,error.read(250))
        raise
data=json.loads(api(f"stops?lat=57.47843&lng=-4.22586&at={int(future.timestamp()*1000)}"))
ember=[event for event in data["Events"]["Event"] if event["Trip"].get("Operator")=="Ember"]
assert ember, "Ember Inverness departures missing"
print("Ember timetable:",len(ember),"departures",sorted({event["Trip"]["Service"]["ServiceNumber"] for event in ember}))
trip=ember[0]["Trip"]["TripId"]
assert b"LineString" in api("journey/"+trip), "Ember journey geometry missing"
for lat,lng in [(57.48,-4.22),(55.95,-3.19),(55.86,-4.25)]:
    live=json.loads(api(f"buses?lat={lat}&lng={lng}"))
    buses=[vehicle for vehicle in live["services"] if vehicle.get("operator")=="Ember"]
    print("Ember live vehicles near",lat,lng,len(buses))
    if buses:
        assert all("lastSeenAtTelemetrySource" in bus and "emberCalls" in bus for bus in buses)
        for bus in buses:
            for call in bus["emberCalls"]:
                if call.get("expected") is not None:
                    assert abs(call["expected"]-call["scheduled"])<=12*3600000, "Ember prediction differs by a service day"
        print("Ember live vehicle and journey data passed.")
        break

# Compare deployed SDK key fingerprint without logging credentials.
import hashlib
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None
try:
    urllib.request.build_opener(NoRedirect()).open(urllib.request.Request("https://busapp.benjs.uk/api/maps-sdk",headers={"User-Agent":"Busmap CI/0.2.0"}),timeout=15)
except urllib.error.HTTPError as error:
    if error.code==302:
        key=urllib.parse.parse_qs(urllib.parse.urlparse(error.headers["Location"]).query)["key"][0]
        print("SDK key fingerprint",hashlib.sha256(key.encode()).hexdigest()[:12])
    else:
        print("SDK redirect status",error.code)

with urllib.request.urlopen(urllib.request.Request('https://busapp.benjs.uk/api/stops?lat=57.45374&lng=-4.18607',headers={'User-Agent':'Busmap CI/1.2.1','Accept':'application/json'}),timeout=25) as response:
    board=json.load(response)
    milton=[s for s in board.get('Stops',{}).get('Stop',[]) if 'Milton of Leys' in s.get('Name','')]
    assert len(milton)>=5, f'Milton of Leys stops missing: {len(milton)}'
    print('LIVE Milton of Leys stops:', len(milton), [(s['Name'],s['Geocode']) for s in milton[:3]])
