import worker from './worker.mjs';
import assert from 'node:assert/strict';
import {execFileSync} from 'node:child_process';
const fetchLocal=p=>worker.fetch(new Request('https://busapp.benjs.uk'+p));
const {instance:{exports:w}}=await WebAssembly.instantiateStreaming(fetchLocal('/bus.wasm'));
function parse(kind,data){
 const bytes=new TextEncoder().encode(JSON.stringify({kind,data}));
 const p=w.input(bytes.length);
 new Uint8Array(w.memory.buffer,p,bytes.length).set(bytes);
 const n=w.process();
 return JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.output(),n)));
}
assert.equal(parse('buses',{services:[{latitude:53,longitude:-2,serviceNumber:'42',delaySeconds:180}]}).pins[0].rows[0],'Live');
assert.equal(parse('buses',{services:[{latitude:53,longitude:-2,serviceNumber:'42',positionEstimate:true}]}).pins[0].rows[0],'Estimate · No Live Location');
const event={Stop:{Name:'Exchange',Geocode:{Latitude:53,Longitude:-2}},DepartureTime:'2026-12-01T13:35:00Z',Trip:{Service:{ServiceNumber:'12'},DestinationBoard:'Stadium'}};
assert.match(parse('stops',{Events:{Event:[event]}}).pins[0].rows[0],/13:35 scheduled/);
assert.equal((await fetchLocal('/api/buses?lat=0&lng=0')).status,400);
console.log('Worker and WASM checks passed');
const trip={latitude:'57.48',longitude:'-4.22',nextStopName:'Inverness: Falcon Sq',aimedOriginStopDepartureTime:'1797696000000',aimedNextStopArrivalTime:'1797696300000',aimedNextStopDepartureTime:'1797696300000',lastSeenAtTelemetrySource:'1797696420000',aimedFinalStopArrivalTime:'1797696900000'};
const xml='<Placemark><LineString><coordinates>-4.23,57.48 -4.22,57.48</coordinates></LineString></Placemark>'+['Station','Falcon Sq','Airport','Nairn'].map((n,i)=>'<Placemark><name>'+n+'</name><Point><coordinates>'+(-4.23+i/100)+',57.48</coordinates></Point></Placemark>').join('');
const route=parse('journey',{trip,xml});
assert.equal(route.next,1);
assert.equal(route.line.length,2);
assert.equal(route.progress,1);
const scheduled=parse('scheduledJourney',{calls:[{name:'Falcon Sq',point:[57.48,-4.22],time:'16:10 scheduled'}],origin:[57.48,-4.22],route});
assert.equal(scheduled.rows[1].time,'16:10 scheduled');
assert.equal(scheduled.progress,null);
const noGeometry=parse('scheduledJourney',{calls:[{name:'Falcon Sq',point:[57.48,-4.22],time:'16:10 scheduled'}],origin:[57.48,-4.22]});
assert.equal(noGeometry.rows[0].name,'Falcon Sq');
assert.deepEqual(noGeometry.line,[]);
assert.equal(parse('journey',{trip:{...trip,latitude:57.48,longitude:-4.22},xml}).next,route.next);
assert.match(route.rows[2].time,/^~\d{2}:\d{2} · 2 min late$/);
assert.match(route.rows[3].time,/^~\d{2}:\d{2} · 2 min late$/);
const realStop={StopLabel:'6700600044A',Name:'Falcon Sq',Geocode:{Latitude:57.479,Longitude:-4.222}};
const data={Stops:{Stop:[realStop]},Events:{Event:[{StopLabel:realStop.StopLabel,Trip:event.Trip,ScheduledDepartureTime:{value:'2026-12-19T16:11:00.000Z'}}]}};
assert.match(parse('stops',data).pins[0].rows[0],/16:11 scheduled/);
console.log('Route and stop joins passed');
const {readFileSync}=await import('node:fs');
const {runInNewContext}=await import('node:vm');
const Cache=runInNewContext(readFileSync('web/cache.js','utf8')+';MapCache');
const storage={getItem(){return this.data},setItem(_,v){this.data=v}};
const cache=new Cache(storage,2);
const stop=id=>({id,title:id,lat:57.48,lng:-4.22,rows:['16:00'],departures:[{}]});
cache.merge('stops',[stop('a'),stop('b')],1);
cache.merge('stops',[stop('c')],2,['a']);
assert.deepEqual([...cache.stops.keys()],['a','c']);
const restored=new Cache(storage);
assert.equal(restored.stops.get('a').departures.length,0);
assert.equal(restored.stops.get('a').cached,true);
const vehicle={id:'bus-1',trip:{tripId:'a',latitude:'57.48',longitude:'-4.22',heading:'125'}};
cache.merge('buses',[vehicle],100);
cache.merge('buses',[],200);
assert.equal(cache.buses.get(vehicle.id).stale,true);
cache.merge('buses',[{...vehicle,trip:{...vehicle.trip,longitude:'-4.219'}}],300,[],(from,to)=>parse('bearing',{from,to}).bearing);
assert.equal(cache.buses.get(vehicle.id).stale,false);
assert.equal(cache.buses.get(vehicle.id).bearing,90);
assert.equal(cache.buses.size,1);
console.log('Cache retention, stale recovery, local storage and heading passed');
const sdkRequest=new Request('https://busapp.benjs.uk/api/maps-sdk');
assert.equal((await worker.fetch(sdkRequest,{})).status,503);
const sdk=await worker.fetch(sdkRequest,{GAPI:'browser-test',SC_KEY:'server-test'});
assert.equal(sdk.status,302);
assert.equal(sdk.headers.get('cache-control'),'no-store');
const url=new URL(sdk.headers.get('location'));
assert.equal(url.origin,'https://maps.googleapis.com');
assert.equal(url.searchParams.get('key'),'browser-test');
assert.equal(url.searchParams.get('callback'),'busmapReady');
assert(!url.href.includes('server-test'));
console.log('Google Maps SDK configuration passed');

// Check the native adapter contract without requesting billable map loads.
const hooks={},nodes=new Set(),lines=[];
const native={
 addListener(name,fn){hooks[name]=fn},
 getCenter:()=>({toJSON:()=>({lat:57.48,lng:-4.22})}),
 panTo(p){this.last=p},setCenter(p){this.last=p}
};
class Overlay {
 static preventMapHitsAndGesturesFrom(){}
 static preventMapHitsFrom(){}
 setMap(map){this.map=map;if(map){this.onAdd();this.draw()}else this.onRemove()}
 getMap(){return this.map}
 getPanes(){return {overlayMouseTarget:{append:n=>nodes.add(n)}}}
 getProjection(){return {fromLatLngToDivPixel:()=>({x:12,y:34})}}
}
class Line {
 constructor(){lines.push(this)}
 setMap(map){this.map=map}
 setPath(path){this.path=path}
 setOptions(o){this.options=o}
}
const adapter=runInNewContext(readFileSync('web/google.js','utf8')+';googleLayers',{
 google:{maps:{OverlayView:Overlay,Polyline:Line,LatLng:class{}}},
 L:{latLng:([lat,lng])=>({lat,lng})},
 document:{createElement:()=>({style:{},setAttribute(){},append(){},remove(){nodes.delete(this)}})}
})(native,{});
const layer=adapter.api.layerGroup().addTo(adapter.map);
const pin=adapter.api.marker([57,-4],{icon:{iconSize:[42,31],className:'bus'}}).addTo(layer);
assert.equal(nodes.size,1);
assert.match(pin.getElement().style.transform,/12px,34px/);
pin.setLatLng([58,-4]);assert.equal(pin.getLatLng().lat,58);
const line=adapter.api.polyline([],{color:'red',weight:4}).addTo(layer);
line.setStyle({color:'blue'}).setLatLngs([[57,-4],[58,-4]]);
assert.equal(lines[0].path[1].lat,58);
let changes=0;
adapter.map.on('moveend',()=>changes++);
hooks.center_changed();hooks.center_changed();hooks.idle();
assert.equal(changes,1);
layer.clearLayers();assert.equal(nodes.size,0);assert.equal(lines[0].map,null);
console.log('Map marker, route and pan adapter checks passed');
const at=parse('london','2026-12-21T09:00');
assert.equal(at,Date.parse('2026-12-21T09:00:00Z'));
assert.equal(parse('london','2026-07-21T09:00'),Date.parse('2026-07-21T08:00:00Z'));
function board(label,minute,activity){
 const t={value:'2026-12-21T09:'+minute+':00Z',StopActivity:activity};
 return {Stops:{Stop:[{...realStop,StopLabel:label,WalkLeg:{LegPath:{TotalDistance:75}}}]},Events:{Event:[{StopLabel:label,Trip:{TripId:'2183',DestinationBoard:'City',Service:{ServiceId:'XAPO003.O',ServiceNumber:'3'}},ScheduledArrivalTime:t,ScheduledDepartureTime:t}]}};
}
const query={from:board('origin','05','pickUpOnly'),to:board('end','25','setDownOnly'),at};
const plans=parse('plan',query).routes;
assert.equal(plans[0].leave,'09:04');
assert.equal(plans[0].finish,'09:26');
assert.equal(plans[0].legs[0].line,'3');
query.to=board('end','25','pickUpOnly');
assert.equal(parse('plan',query).routes.length,0);
assert.equal((await fetchLocal('/api/stops?lat=57&lng=-4&at=invalid')).status,400);
assert.equal((await fetchLocal('/api/postcode?q=invalid')).status,400);

// A reachable town-centre bus must survive a longer walk from the origin.
const evening=Date.parse('2026-12-22T22:00:00Z');
const eveningBoard=(label,time,walk)=>{
 const feed=board(label,'45',label==='Queensgate'?'pickUpOnly':'setDownOnly');
 feed.Stops.Stop[0].Name=label;feed.Stops.Stop[0].WalkLeg.LegPath.TotalDistance=walk;
 const event=feed.Events.Event[0];event.Trip.Service.ServiceNumber='13A';
 event.ScheduledArrivalTime.value=event.ScheduledDepartureTime.value='2026-12-22T'+time+':00Z';return feed;
};
const eveningQuery={at:evening,from:eveningBoard('Queensgate','22:45',1500),to:eveningBoard('Culloden','23:10',225)};
const eveningPlan=parse('plan',eveningQuery).routes;
assert.equal(eveningPlan[0].legs[0].line,'13A');assert.equal(eveningPlan[0].walkIn,20);assert.equal(eveningPlan[0].leave,'22:25');
assert.equal(parse('plan',{...eveningQuery,at:evening+30*60000}).routes.length,0,'Reject a bus if the walk makes it unreachable');
assert.equal(parse('planningLimits',{}).maxWalkMetres,2000);
assert.equal((await fetchLocal('/api/stops?lat=57&lng=-4&walk=2000')).status,400);
assert.equal((await fetchLocal('/api/stops?lat=57&lng=-4&at='+Date.now()+'&walk=99999')).status,400);
console.log('Future journeys, UK time, boarding and request validation passed');
const past=parse('stops',board('origin','05','pickUpOnly')).pins[0];
const oneMinuteLate={id:past.id,departures:past.departures,now:at+360000,vehicles:[{
 tripId:'2183',serviceId:'XAPO003.O',nextStopReference:'origin',lastSeenAtTelemetrySource:String(at+355000)
}]};
assert.equal(parse('board',oneMinuteLate).departures[0].status,'1 min overdue');
Object.assign(oneMinuteLate.vehicles[0],{nextStopReference:'end',previousStopOnRoute:'origin'});
assert.equal(parse('board',oneMinuteLate).departures.length,0);
console.log('WASM stop board retention and departure passed');

// Exercise both map-only drag zoom and pinches starting on a control.
const listeners={},zoomLevels=[];
const gestures=runInNewContext(readFileSync('web/gestures.js','utf8')+';mapGestures',{
 performance,Event,document:{body:{classList:{contains:()=>false}},dispatchEvent(){},addEventListener(type,fn){listeners[type]=fn}}
});
const surface={closest:()=>null,contains:t=>t===surface,getBoundingClientRect:()=>({left:0,top:0})};
gestures({getContainer:()=>surface,getZoom:()=>16,zoomAround:(_,z)=>zoomLevels.push(z)});
const finger=(identifier,clientY,target=surface)=>({identifier,clientY,clientX:80,target});
function touch(type,touches,changedTouches=touches){
 let blocked=false;
 listeners['touch'+type]({type:'touch'+type,touches,changedTouches,cancelable:true,preventDefault(){blocked=true},stopPropagation(){}});
 return blocked;
}
const control={closest:()=>true},a=finger(1,100,control),b=finger(2,200);
touch('start',[a]);touch('start',[a,b],[b]);
assert(touch('move',[a,finger(2,300)]));touch('end',[],[a,b]);
assert.equal(zoomLevels.pop(),17);
touch('start',[b]);touch('end',[],[b]);touch('start',[b]);touch('move',[finger(2,95)]);touch('end',[],[b]);
assert.equal(zoomLevels.pop(),15);
const other=finger(3,300,control);
touch('start',[a]);touch('start',[a,other],[other]);
assert.equal(touch('move',[a,other]),false);
console.log('Map pinch, drag zoom and document zoom checks passed');
assert.equal(parse('lookup',{q:'iv1 1pg'}).path,'postcode?q=IV11PG');
assert.equal(parse('lookup',{q:'A9 road'}).query,'A9 road');
assert.equal(parse('lookup',{q:'King & Queen'}).query,'King & Queen');
assert.deepEqual(parse('rankPredictions',[{index:0,distance:450000},{index:1,distance:2200}]).map(p=>p.index),[1,0]);
const localPlaces=JSON.parse(await (await fetchLocal('/places.json')).text());
assert.match(parse('placeMatches',{q:'Cowan House Inverness',items:localPlaces})[0].title,/Cowan House/);
const walkResponse=(seconds)=>({code:'Ok',routes:[{duration:seconds,distance:seconds*1.25}],waypoints:[{distance:0},{distance:0}]});
const walkingQuery={...query,to:board('end','25','setDownOnly'),walking:walkResponse(600)};
assert.equal(parse('plan',walkingQuery).routes[0].mode,'walk');
assert.equal(parse('plan',walkingQuery).routes[0].fastest,true);
assert.equal(parse('plan',walkingQuery).routes[0].finish,'09:10');
assert.equal(parse('plan',{...walkingQuery,walking:walkResponse(2700)}).routes[0].legs[0].line,'3');
assert.equal(parse('plan',{at,walking:walkResponse(600),busAvailable:false}).routes[0].mode,'walk');
assert.equal(parse('plan',{at,walking:{code:'NoRoute'}}).routes.length,0);
const leastWalking=parse('plan',{...walkingQuery,sort:'walking'}).routes;
assert.equal(leastWalking[0].legs[0].line,'3');assert.equal(leastWalking.at(-1).mode,'walk');
assert.equal(parse('plan',{...walkingQuery,sort:'duration'}).routes[0].mode,'walk');
// Sorting must choose candidates before the 12-result cap, not just reorder it.
const manyFrom=structuredClone(walkingQuery.from),manyTo=structuredClone(walkingQuery.to);
manyFrom.Events.Event=[];manyTo.Events.Event=[];
for(let i=0;i<13;i++){
 const a=structuredClone(walkingQuery.from.Events.Event[0]),b=structuredClone(walkingQuery.to.Events.Event[0]);
 a.Trip.TripId=b.Trip.TripId='sort-'+i;
 b.ScheduledArrivalTime.value=b.ScheduledDepartureTime.value=new Date(at+(25+i)*60000).toISOString();
 // Last departure has a later arrival but a shorter ride, so duration must retain it.
 a.ScheduledDepartureTime.value=new Date(at+(5+i*2)*60000).toISOString();
 manyFrom.Events.Event.push(a);manyTo.Events.Event.push(b);
}
const shortest=parse('plan',{at,from:manyFrom,to:manyTo,sort:'duration'}).routes;
assert.equal(shortest[0].legs[0].tripId,'sort-12');
console.log('Longer access walks and genuine least-walking/duration ranking passed');

assert.match(parse('walkRequest',{from:{lat:57.48084,lng:-4.22526},to:{lat:57.47975,lng:-4.22353}}),/routed-foot/);
const windowStart=Date.parse('2026-12-21T09:00:00Z');
assert.equal(parse('departureWindow',{now:windowStart,at:windowStart}).valid,true);
assert.equal(parse('departureWindow',{now:windowStart,at:windowStart+28*86400000}).valid,true);
assert.equal(parse('departureWindow',{now:windowStart,at:windowStart+28*86400000+1}).valid,false);
assert.equal(parse('departureWindow',{now:windowStart,at:windowStart-60001}).valid,false);
assert.equal(parse('london','2026-03-29T01:30'),null);
const shell=await fetchLocal('/app.js'),etag=shell.headers.get('etag');
assert.ok(etag);
assert.equal((await worker.fetch(new Request('https://busapp.benjs.uk/app.js',{headers:{'If-None-Match':etag}}))).status,304);
const faviconSvg=await fetchLocal('/favicon.svg');
assert.equal(faviconSvg.status,200);
assert.equal(faviconSvg.headers.get('content-type'),'image/svg+xml');
assert.match(await faviconSvg.text(),/<svg/);
const faviconIco=await fetchLocal('/favicon.ico');
assert.equal(faviconIco.status,200);
assert.equal(faviconIco.headers.get('content-type'),'image/x-icon');
assert.ok((await faviconIco.arrayBuffer()).byteLength>100);
console.log('Favicon checks passed');

// A scheduled Stagecoach departure provides its own KML, even without a live bus.
const routeUrl='https://tis-kml-stagecoach.s3.amazonaws.com/kml/12345678-1234-1234-1234-123456789abc.kml';
const scheduledEvent={...event,StopLabel:realStop.StopLabel,KML:routeUrl,Trip:{TripId:'scheduled-1',Service:{ServiceId:'line-1',ServiceNumber:'3'}},ScheduledDepartureTime:{value:'2026-12-21T09:00:00Z'}};
const routeBoard=parse('stops',{Stops:{Stop:[realStop,realStop]},Events:{Event:[scheduledEvent,scheduledEvent]}});
assert.equal(routeBoard.pins.length,1);
assert.equal(routeBoard.pins[0].departures.length,1);
const scheduledDeparture=routeBoard.pins[0].departures[0];
assert.equal(scheduledDeparture.kmlUrl,undefined);
assert.equal(scheduledDeparture.calls.length,1);
const wholeRoute=parse('scheduledJourney',{calls:scheduledDeparture.calls,origin:[57.479,-4.222],route,exactRoute:true,scheduled:scheduledDeparture.scheduled});
assert.equal(wholeRoute.rows.length,route.rows.length);
assert.deepEqual(wholeRoute.line,route.line);
const fallback=parse('scheduledJourney',{calls:[...scheduledDeparture.calls,...scheduledDeparture.calls],origin:[57.479,-4.222]});
assert.equal(fallback.rows.length,1);
assert.equal(parse('version',null),readFileSync('Cargo.toml','utf8').match(/^version = "([^"]+)"/m)[1]);
console.log('Scheduled departure board KML exclusion, full preview, duplicate removal and version passed');

const previewSegments=parse('mapSegments',{route:{legs:[{line:'3',from:{lat:57.479,lng:-4.222},to:{lat:57.48,lng:-4.22},routeRef:'sc-test.kml'}]},from:{lat:57.478,lng:-4.222},to:{lat:57.481,lng:-4.22}});
assert.deepEqual(previewSegments.map(p=>p.mode),['walk','bus','walk']);
assert.equal(previewSegments[1].key,'sc-test');
assert.match(previewSegments[0].url,/geometries=geojson/);
assert.deepEqual(parse('segmentGeometry',{segment:{mode:'walk'},data:{code:'Ok',routes:[{geometry:{coordinates:[[-4.222,57.479],[-4.22,57.48]]}}]}}),[[57.479,-4.222],[57.48,-4.22]]);
const mapTrack='<Placemark><LineString><coordinates>-4.24,57.48 -4.23,57.48 -4.22,57.48 -4.21,57.48</coordinates></LineString></Placemark>';
assert.deepEqual(parse('segmentGeometry',{segment:{mode:'bus',from:{lat:57.48,lng:-4.23},to:{lat:57.48,lng:-4.22}},xml:mapTrack}),[[57.48,-4.23],[57.48,-4.22]]);
console.log('Selected journey bus clipping and walking geometry passed');

// Only visually overlapping markers form a chooser, even when their touch targets overlap.
assert.deepEqual(parse('screenCluster',{selected:'a',items:[
 {id:'a',x:100,y:100,w:19,h:19,shape:'circle'},
 {id:'b',x:111,y:109,w:19,h:19,shape:'circle'},
 {id:'near',x:121,y:109,w:19,h:19,shape:'circle'},
 {id:'c',x:139,y:100,w:48,h:31},
 {id:'far',x:180,y:180,w:19,h:19}
]}),['a','b']);
const scheduledMs=Date.parse('2026-12-20T07:20:00Z');
const emberEarly=parse('buses',{services:[{operator:'Ember',latitude:57.48,longitude:-4.22,serviceNumber:'E7',aimedNextStopArrivalTime:scheduledMs,expectedNextStopArrivalTime:scheduledMs-1443*60000}]}).pins[0];
assert.equal(emberEarly.rows[1],'3 min early');
const emberLate=parse('buses',{services:[{operator:'Ember',latitude:57.48,longitude:-4.22,serviceNumber:'E7',aimedNextStopArrivalTime:scheduledMs,expectedNextStopArrivalTime:scheduledMs+1444*60000}]}).pins[0];
assert.equal(emberLate.rows[1],'4 min late');
const midnight=parse('buses',{services:[{operator:'Ember',latitude:57.48,longitude:-4.22,serviceNumber:'E7',aimedNextStopArrivalTime:Date.parse('2026-12-20T23:58:00Z'),expectedNextStopArrivalTime:Date.parse('2026-12-21T00:02:00Z')}]}).pins[0];
assert.equal(midnight.rows[1],'4 min late');
console.log('Overlapping touch targets and Ember service-day normalization passed');

// A stale Ember STOPPED_AT reference should advance once the vehicle's GPS
// position is clearly beyond the stop on its actual route shape.
const workerSource=readFileSync('worker.mjs','utf8');
const progressSource=workerSource.slice(workerSource.indexOf('function emberNextCall('),workerSource.indexOf('async function emberBuses('));
const emberNext=runInNewContext('const distanceMeters=(lat,lng,a,b)=>111195*Math.hypot(lat-a,(lng-b)*Math.cos(lat*Math.PI/180));\n'+progressSource+'\nemberNextCall');
const e8Calls=[{stop:'union',sequence:1,point:[57.48,-4.225],scheduled:1000},{stop:'next',sequence:2,point:[57.48,-4.215],scheduled:2000}];
const e8Shape=[[57.48,-4.227],[57.48,-4.225],[57.48,-4.223],[57.48,-4.215]];
assert.equal(emberNext({lat:57.48,lng:-4.223,sequence:1,status:1,stop:'union',bearing:90},e8Calls,e8Shape).index,1);
assert.equal(emberNext({lat:57.48,lng:-4.225,sequence:1,status:1,stop:'union',bearing:90},e8Calls,e8Shape).atStop,true);
assert.equal(emberNext({lat:57.48,lng:-4.226,sequence:1,status:2,stop:'union',bearing:90},e8Calls,e8Shape).index,0);
assert.equal(emberNext({lat:57.49,lng:-4.223,sequence:1,status:2,stop:'union',bearing:90},e8Calls,e8Shape).index,0);
const e8Xml='<Placemark><LineString><coordinates>-4.225,57.48 -4.215,57.48</coordinates></LineString></Placemark>'+e8Calls.map(c=>'<Placemark><name>'+c.stop+'</name><Point><coordinates>'+c.point[1]+','+c.point[0]+'</coordinates></Point></Placemark>').join('');
assert.equal(parse('journey',{trip:{operator:'Ember',latitude:57.48,longitude:-4.223,nextStopIndex:1,nextStopName:'union',emberCalls:e8Calls},xml:e8Xml}).next,1);
console.log('Ember stop progression, stop sequence and stale position correction passed');

// Route previews expose only stops on the selected portion of a bus journey.
const focusedXml='<Placemark><LineString><coordinates>-4.24,57.48 -4.23,57.48 -4.22,57.48 -4.21,57.48</coordinates></LineString></Placemark>'+
 ['Before','Board','Alight','After'].map((name,i)=>'<Placemark><name>'+name+'</name><Point><coordinates>'+(-4.24+i*.01)+',57.48</coordinates></Point></Placemark>').join('');
const focusPreview=parse('segmentPreview',{segment:{mode:'bus',from:{lat:57.48,lng:-4.23},to:{lat:57.48,lng:-4.22}},xml:focusedXml});
assert.deepEqual(focusPreview.stops.map(s=>s.name),['Board','Alight']);
assert.equal(focusPreview.line.length,2);
assert.equal(parse('serviceColour','3'),'#ffae00');
assert.equal(parse('serviceColour','5A'),'#ffae00');
assert.equal(parse('serviceColour','M96'),'#c92b38');
assert.equal(parse('serviceColour','100'),'#c92b38');
assert.equal(parse('serviceColour','E8'),'#007f78');
assert.equal(parse('serviceForeground','5A'),'#172c42');
assert.equal(parse('serviceForeground','E8'),'#ffffff');
assert.equal(parse('serviceColour','E8'),parse('serviceColour','E9'));
assert.notEqual(parse('serviceColour','3'),parse('serviceColour','E8'));
console.log('Route stop clipping and standardised route colours passed');

// Stagecoach live vehicle records have no operator field, unlike the other feeds.
const paletteStyle=new Map();
const paletteWindow={webkit:{messageHandlers:{busmapSupporter:{}}},
 busmapPersonalRoutePalette:{Stagecoach:{background:'#11aaff',foreground:'#000000'}}};
const paletteFixture=runInNewContext(readFileSync('web/icons.js','utf8')+
 `;configureColours(line=>parse('serviceColour',line),parse('routePalette',null),line=>parse('serviceForeground',line));
 applyPersonalPalette();
 const marker={style:{}};
 styleServiceBadge(marker,'M96',undefined);
 ({marker:marker.style.backgroundColor,ink:routeInk('M96',undefined),ember:routeInk('E8','Ember')});`,{
 window:paletteWindow,parse,document:{documentElement:{style:{
  setProperty:(key,value)=>paletteStyle.set(key,value),removeProperty:key=>paletteStyle.delete(key)
 }}}
});
assert.equal(paletteFixture.marker,'var(--bus-stagecoach-background,#c92b38)');
assert.equal(paletteStyle.get('--bus-stagecoach-background'),'#11aaff');
assert.equal(paletteFixture.ink,'#11aaff');
assert.equal(paletteFixture.ember,'#007f78');

// Highland Council's public timetable is rendered as a clearly marked
// between-stop estimate with a direction bearing and a selectable full route.
const savedFetch=globalThis.fetch,savedCaches=globalThis.caches;
const now=new Date(),localParts=new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/London',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23',year:'numeric',month:'2-digit',day:'2-digit'}).formatToParts(now),local=n=>Number(localParts.find(p=>p.type===n)?.value);
const date=local('year')+'-'+String(local('month')).padStart(2,'0')+'-'+String(local('day')).padStart(2,'0'),day=date.replaceAll('-','');
const departure=local('hour')*3600+local('minute')*60+local('second')-30;
const councilPattern={id:'012345abcdef',line:'HC1',destination:'End',direction:'outbound',start:'2000-01-01',end:'2099-12-31',calls:[['A','Start',57.477,-4.225,0],['B','End',57.480,-4.220,600]],shape:[[57.477,-4.225],[57.480,-4.220]],trips:[['T1',departure,127]]};
globalThis.caches={default:{match:async()=>null,put:async()=>{}}};
let requestedWalk;
globalThis.fetch=async (input,options)=>{const url=String(input);if(url.includes('stop-event-query'))requestedWalk=JSON.parse(options.body).Walking.MaxWalkDistance;if(url.includes('/highland-data/network.json'))return Response.json([councilPattern]);if(url.includes('api.ember.to/v1/gtfs/realtime'))return new Response(new Uint8Array());if(url.includes('/ember-data/calendar.json')||url.includes('/ember-data/trips.json')||url.includes('/ember-data/cell/'))return Response.json({});if(url.includes('stagecoachbus.com')||url.includes('stagecoach-technology.net'))return Response.json({services:[]});throw Error('simulated unavailable upstream')};
try{
 const response=await worker.fetch(new Request('https://busapp.benjs.uk/api/buses?lat=57.48&lng=-4.22'),{}, {waitUntil(){}}),payload=await response.json();
 const estimate=payload.services.find(service=>service.operator==='Highland Council');
 assert.equal(estimate.positionEstimate,true);assert.equal(estimate.serviceNumber,'HC1');assert.equal(estimate.nextStopName,'End');assert.ok(Number.isFinite(estimate.heading));
 let goKey,goTTL;
 const goResponse=await worker.fetch(new Request('https://busapp.benjs.uk/api/buses?lat=57.48&lng=-4.22&go=1'),{}, {waitUntil(){}});
 assert.equal(goResponse.headers.get('Cache-Control'),'no-store');
 const originalPut=globalThis.caches.default.put;
 globalThis.caches.default.put=async(key,response)=>{goKey=key.url;goTTL=response.headers.get('Cache-Control');};
 await worker.fetch(new Request('https://busapp.benjs.uk/api/buses?lat=57.48&lng=-4.22&go=1'),{}, {waitUntil(){}});
 globalThis.caches.default.put=originalPut;
 assert.ok(goKey.endsWith('&go=1'));assert.equal(goTTL,'public, max-age=3');
 const stopResponse=await worker.fetch(new Request('https://busapp.benjs.uk/api/stops?lat=57.48&lng=-4.22'),{}, {waitUntil(){}}),stopData=await stopResponse.json(),board=parse('stops',stopData).pins.find(pin=>pin.title==='Start');
 assert.ok(board?.departures.some(d=>d.operator==='Highland Council'&&d.routeRef?.startsWith('hc-')),JSON.stringify({stops:stopData.Stops,pins:parse('stops',stopData).pins}));
 const tripId='hc-'+councilPattern.id+'-'+day+'-'+departure;
 const routeResponse=await worker.fetch(new Request('https://busapp.benjs.uk/api/journey/'+tripId+'.kml'),{}, {waitUntil(){}});
 assert.equal(routeResponse.status,200);assert.match(await routeResponse.text(),/<LineString>/);

 let planningCacheKey;globalThis.caches.default.put=async key=>{planningCacheKey=key.url};
 const planAt=Date.now();
 const wider=await worker.fetch(new Request('https://busapp.benjs.uk/api/stops?lat=57.489&lng=-4.225&at='+planAt+'&walk=2000'),{}, {waitUntil(){}});
 assert.equal(requestedWalk,2000);assert.ok(planningCacheKey.endsWith('&walk=2000'));
 assert.ok((await wider.json()).Stops.Stop.some(s=>s.StopLabel==='A'),'Council planning must include a reachable stop beyond the nearby radius');
 await worker.fetch(new Request('https://busapp.benjs.uk/api/stops?lat=57.489&lng=-4.225&at='+planAt),{}, {waitUntil(){}});
 assert.equal(requestedWalk,670);assert.ok(!planningCacheKey.includes('&walk=2000'),'Nearby and planning responses must not share cache keys');
 console.log('Highland Council estimated position, direction and route preview passed');
}finally{globalThis.fetch=savedFetch;if(savedCaches===undefined)delete globalThis.caches;else globalThis.caches=savedCaches}

// Stagecoach stop coordinates come from the timetable index, not the departure
// board, so a stop with no upcoming departures stays on the map.
{
 const savedFetch=globalThis.fetch,savedCaches=globalThis.caches;
 globalThis.caches={default:{match:async()=>null,put:async()=>{}}};
 globalThis.fetch=async input=>{
  const url=String(input);
  if(url.includes('stagecoach-data/stops.json'))return Response.json({'67001234A':['Oakdene Court',57.45,-4.15]});
  if(url.includes('stagecoach-data/manifest.json'))return Response.json({generation:'aaaaaaaaaaaaaaaaaaaa'});
  if(url.includes('stop-event-query'))return Response.json({Stops:{Stop:[]},Events:{Event:[]}});
  if(url.includes('/highland-data/network.json'))return Response.json([]);
  if(url.includes('api.ember.to/v1/gtfs/realtime'))return new Response(new Uint8Array());
  if(url.includes('/ember-data/calendar.json')||url.includes('/ember-data/trips.json')||url.includes('/ember-data/cell/'))return Response.json({});
  if(url.includes('stagecoachbus.com')||url.includes('stagecoach-technology.net'))return Response.json({services:[]});
  throw Error('simulated unavailable upstream');
 };
 try{
  const res=await worker.fetch(new Request('https://busapp.benjs.uk/api/stops?lat=57.45&lng=-4.15'),{}, {waitUntil(){}});
  const data=await res.json();
  assert.ok(data.Stops.Stop.some(s=>s.StopLabel==='67001234A'&&s.Name==='Oakdene Court'),'Indexed Stagecoach stop must be returned without departures');
  const pin=parse('stops',data).pins.find(p=>p.title==='Oakdene Court');
  assert.ok(pin,'Indexed stop must render as a map pin');
  assert.equal(pin.rows[0],'No departures returned for this stop');
  console.log('Stagecoach stop locations independent of departure boards passed');
 }finally{globalThis.fetch=savedFetch;if(savedCaches===undefined)delete globalThis.caches;else globalThis.caches=savedCaches}
}

execFileSync('python3',['checks/highland-index-fixture.py'],{stdio:'inherit'});
execFileSync(process.execPath,['checks/failover.mjs'],{stdio:'inherit'});

// Exercise the actual renderer with a scheduled selection, which deliberately
// has no live-bus rows. Its resolved route may still carry a delay summary.
const drawSource=readFileSync('web/map.js','utf8').split(' async function draw(p,version){')[1].split(' let goBusId=')[0];
function timelineNode(){
 const classes=new Set(['loading']);
 return {children:[],dataset:{},style:{setProperty(){}},textContent:'',
  get childElementCount(){return this.children.length},
  append(...nodes){this.children.push(...nodes)},prepend(...nodes){this.children.unshift(...nodes)},
  replaceChildren(...nodes){this.children=nodes},setAttribute(){},querySelector(){return null},
  classList:{remove:k=>classes.delete(k),contains:k=>classes.has(k)}};
}
async function renderJourneyFixture(planned,routeData,failedLive=false){
 const timeline=timelineNode(),point=[57.48,-4.22],pin={planned,line:'1',title:'Inverness',lat:point[0],lng:point[1],trip:{kmlUrl:failedLive?'00000000-0000-4000-8000-000000000001.kml':'sc-regression.kml'}};
 let traced;const requests=[];
 const dot={getLatLng:()=>({equals:()=>true}),setRadius(){return this},setStyle(){return this},getTooltip:()=>null,bindTooltip(){}};
 const draw=runInNewContext('(async function draw(p,version){'+drawSource+')',{
  revision:1,uiText:text=>text,direction(){},load:async(kind,trip,key)=>{requests.push(key);if(failedLive&&key!=='sc-regression')throw Error('Live route unavailable');return routeData},process:(kind,data)=>{const result=parse(kind,data);return kind==='scheduledJourney'&&routeData.delaySummary?{...result,delaySummary:routeData.delaySummary}:result},origin:{lat:point[0],lng:point[1]},
  departure:{routeRef:'sc-regression.kml',time:'16:10 scheduled',calls:[{name:'Falcon Sq',point,time:'16:10 scheduled'}]},
  element:(tag,cls,text)=>Object.assign(timelineNode(),{textContent:text}),
  $:selector=>selector==='#rows .timeline'?timeline:timelineNode(),document:{querySelector:()=>null},
  L:{latLng:()=>({distanceTo:()=>0}),circleMarker:()=>({addTo:()=>dot})},markers:new Map(),motion:new WeakMap(),
  routeInk:()=> '#ffae00',operatorBrand:operator=>operator,personalPalette:{},routePalette:{local:'#ffffff',outline:'#000000'},route:{removeLayer(){}},dots:[],
  trace:(...args)=>{traced=args},reconcile:(parent,fresh)=>parent.replaceChildren(...fresh.children),focus:false
 });
 await draw(pin,1);
 return {timeline,pin,traced,requests};
}
const withDelay={...route,delaySummary:'Live'};
const previewRender=await renderJourneyFixture(true,withDelay);
assert.ok(previewRender.timeline.childElementCount>=2);
assert.equal(previewRender.timeline.classList.contains('loading'),false);
assert.equal(previewRender.pin.rows,undefined);
assert.deepEqual(previewRender.traced[0],route.line);
const liveRender=await renderJourneyFixture(false,withDelay);
assert.equal(liveRender.pin.rows[0],withDelay.delaySummary);
const missingRender=await renderJourneyFixture(false,{rows:[],line:[]});
assert.equal(missingRender.timeline.classList.contains('loading'),false);
assert.equal(missingRender.timeline.textContent,'Full route unavailable');
console.log('Scheduled/live route rendering, missing metadata and loading recovery passed');

const timetableOnly=parse('stops',{Stops:{Stop:[realStop]},Events:{Event:[{StopLabel:realStop.StopLabel,ScheduledDepartureTime:{value:'2026-12-21T09:00:00Z'},Trip:{TripId:'schedule-only',Service:{ServiceId:'line-1',ServiceNumber:'1'},DestinationBoard:'Culloden'}}]}}).pins[0];
const timetableBoard=parse('board',{id:timetableOnly.id,departures:timetableOnly.departures,vehicles:[],now:Date.parse('2026-12-21T08:00:00Z')});
assert.equal(timetableBoard.departures.length,1);
assert.match(timetableBoard.departures[0].time,/09:00 scheduled/);
assert.equal(parse('scheduledJourney',{calls:scheduledDeparture.calls,origin:[57.479,-4.222],route:withDelay,exactRoute:true}).delaySummary,undefined);
console.log('Timetable departure fallback without live vehicles passed');

const recoveredRender=await renderJourneyFixture(true,withDelay,true);
assert.deepEqual(recoveredRender.requests,['00000000-0000-4000-8000-000000000001','sc-regression']);
assert.equal(recoveredRender.timeline.classList.contains('loading'),false);
assert.deepEqual(recoveredRender.traced[0],route.line);
const matchSource=readFileSync('web/map.js','utf8').split(' function match(d){')[1].split(' function selectPin(')[0];
const staleBus={stale:true,trip:{tripId:'one',serviceId:'service'}};
const matching=runInNewContext('(function match(d){'+matchSource+')',{models:{buses:{pins:[staleBus]}}});
assert.equal(matching({tripId:'one',serviceId:'service'}),undefined);
staleBus.stale=false;
assert.equal(matching({tripId:'one',serviceId:'service'}),staleBus);
console.log('Live-route failure and stale-vehicle timetable fallback passed');

// Portable sharing uses the same Rust implementation in native and WASM.
const shareStart=Date.parse('2026-12-22T12:00:00Z');
const sharedPayload={v:1,steps:[{mode:'ride',title:'Inbhir Nis · Café',at:shareStart+1200000,duration:1200000,point:{lat:57.48,lng:-4.22,title:'Alight'},boardingPoint:{lat:57.48,lng:-4.24,title:'Board'},tripId:'share-1',serviceId:'s',routeRef:'sc-share.kml'}],position:{lat:57.5,lng:-4.3}};
const portable=parse('sharedJourney',sharedPayload);
assert.equal(portable.steps[0].title,sharedPayload.steps[0].title);
assert.equal(portable.position,undefined);
assert.equal(portable.segments[0].key,'sc-share');
assert.equal(portable.segments[0].tripId,'share-1');
assert.ok(parse('sharedJourney',{v:2,steps:[]}).error);
const tracking=parse('sharedJourneyStatus',{journey:sharedPayload,now:shareStart+600000,geometry:{0:[[57.48,-4.24],[57.48,-4.22]]},buses:[]});
assert.equal(tracking.etaMinutes,10);
assert.equal(tracking.positionSource,'Estimated progress');
assert.equal(tracking.position[1],-4.23);
console.log('Shared itinerary portability, private-state exclusion and expected tracking passed');
const versionReply=await fetchLocal('/api/version');
assert.equal(versionReply.status,200);
assert.equal(versionReply.headers.get('cache-control'),'no-store');
assert.equal((await versionReply.json()).version,parse('version',null));
const relevant=parse('sharedJourneyVehicles',{journey:sharedPayload,buses:[{trip:{tripId:'other',serviceId:'s'}},{trip:{tripId:'share-1',serviceId:'s',lastSeenAtTelemetrySource:shareStart}}]});
assert.equal(relevant.length,1);assert.equal(relevant[0].trip.tripId,'share-1');
console.log('Independent server version and matching shared-journey telemetry passed');

await import('./checks/go-focus.mjs');
