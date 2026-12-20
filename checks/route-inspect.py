import json, urllib.request
url = 'https://busapp.benjs.uk/api/stops?lat=57.4808&lng=-4.2253'
with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'Busmap CI'}),timeout=30) as r:
    data=json.load(r)
print('Root keys:', list(data))
events=data.get('Events',{}).get('Event',[])
for event in events[:2]:
    print('Event fields:', json.dumps(event)[:6000])
def scan(value,path='',hits=None):
    if hits is None: hits=set()
    if isinstance(value,dict):
        for k,v in value.items(): scan(v,path+'/'+k,hits)
    elif isinstance(value,list):
        for v in value: scan(v,path+'[]',hits)
    elif isinstance(value,str) and '.kml' in value.lower():
        hits.add(path)
    return hits
print('KML paths:', scan(data))
