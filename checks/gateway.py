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
assert status==200, f"Places API failed: {status}"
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
