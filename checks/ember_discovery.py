import json
import urllib.request

for path in ["/v1/locations/map/","/v1/locations/map/search/","/v1/routes/E7/stops/","/v1/routes/","/v1/gtfs/realtime/"]:
    url="https://api.ember.to"+path
    try:
        with urllib.request.urlopen(urllib.request.Request(url,headers={"User-Agent":"Busmap data integration"}),timeout=20) as response:
            raw=response.read()
            print(path,response.status,len(raw),response.headers.get("Content-Type"))
            if "json" in response.headers.get("Content-Type",""):print(json.dumps(json.loads(raw))[:5000])
    except Exception as error:
        print(path,error)
