import {assets,version} from './assets.mjs';
// Native desktop requests never receive a Google API key. The public routes
// validate their inputs and use a Cloudflare rate limiter before upstream calls.
async function desktop(req,url,env){
 const path=url.pathname;
 const key=env.PLACES_SERVER_KEY||env.GAPI;
 if(!key||!env.DESKTOP_LIMITER)return Response.json({error:'Desktop maps unavailable'},{status:503});
 const {success}=await env.DESKTOP_LIMITER.limit({key:req.headers.get('CF-Connecting-IP')||'unknown'});
 if(!success)return Response.json({error:'Too many requests'},{status:429});
 const fail=()=>Response.json({error:'Invalid request'},{status:400});
 const reply=(body,status=200)=>Response.json(body,{status,headers:{'Cache-Control':'no-store'}});
 const sessionValid=s=>typeof s==='string'&&s.length>0&&s.length<=512&&/^[A-Za-z0-9_.~+=/-]+$/.test(s);
 const googleRequest=async(target,options={})=>{
  const r=await fetch(String(target),{...options,signal:AbortSignal.timeout(10000),redirect:'manual'});
  const headers={'Cache-Control':'no-store','Content-Type':r.headers.get('Content-Type')||'application/json'};
  if(!r.ok){
   let reason;
   try{const problem=await r.json();reason=String(problem.error?.message||problem.error?.status||'').replaceAll(key,'[redacted]').slice(0,160)}catch{}
   return reply({error:'Maps service unavailable',status:r.status,...(reason?{reason}:{})},r.status===429?429:502);
  }
  return new Response(r.body,{status:200,headers});
 };
 try{
  if(req.method==='POST'){
   const text=await req.text();if(text.length>2048)return fail();
   let data;try{data=JSON.parse(text)}catch{return fail()}
   if(path==='/api/desktop/session'){
    if(!['roadmap','satellite','terrain'].includes(data.style))return fail();
    const target=new URL('https://tile.googleapis.com/v1/createSession');target.searchParams.set('key',key);
    return await googleRequest(target,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({mapType:data.style,language:'en-GB',region:'GB',imageFormat:'png',...(data.style==='roadmap'?{styles:[{featureType:'poi',elementType:'labels',stylers:[{visibility:'off'}]},{featureType:'transit',elementType:'labels',stylers:[{visibility:'off'}]}]}:{}),...(data.style!=='roadmap'?{layerTypes:['layerRoadmap']}:{} )})});
   }
   if(path==='/api/desktop/places'){
    const {input,lat,lng,sessionToken}=data;
    if(typeof input!=='string'||input.trim().length<3||input.length>160||!Number.isFinite(lat)||!Number.isFinite(lng)||lat<49||lat>61||lng< -9||lng>2||!sessionValid(sessionToken)||sessionToken.length>36)return fail();
    return await googleRequest('https://places.googleapis.com/v1/places:autocomplete',{method:'POST',headers:{'Content-Type':'application/json','X-Goog-Api-Key':key,'X-Goog-FieldMask':'suggestions.placePrediction.placeId,suggestions.placePrediction.text,suggestions.placePrediction.distanceMeters'},body:JSON.stringify({input,sessionToken,languageCode:'en-GB',regionCode:'gb',includedRegionCodes:['gb'],origin:{latitude:lat,longitude:lng},locationBias:{circle:{center:{latitude:lat,longitude:lng},radius:30000}}})});
   }
   if(path==='/api/desktop/place'){
    if(typeof data.id!=='string'||!/^[-_a-zA-Z0-9]{1,256}$/.test(data.id)||!sessionValid(data.sessionToken)||data.sessionToken.length>36)return fail();
    const target=new URL('https://places.googleapis.com/v1/places/'+data.id);target.searchParams.set('sessionToken',data.sessionToken);
    return await googleRequest(target,{headers:{'X-Goog-Api-Key':key,'X-Goog-FieldMask':'id,location,formattedAddress'}});
   }
   return fail();
  }
  if(req.method!=='GET')return fail();
  const session=url.searchParams.get('session');if(!sessionValid(session))return fail();
  if(path==='/api/desktop/viewport'){
   const values=Object.fromEntries(['zoom','north','south','east','west'].map(k=>[k,Number(url.searchParams.get(k))]));
   if(Object.keys(values).some(k=>!url.searchParams.has(k))||!Number.isInteger(values.zoom)||values.zoom<9||values.zoom>19||!Object.values(values).every(Number.isFinite)||values.north>62||values.south<48||values.north<=values.south||values.east>3||values.west< -10||values.east<=values.west)return fail();
   const target=new URL('https://tile.googleapis.com/tile/v1/viewport');target.search=new URLSearchParams({...values,session,key});
   return await googleRequest(target);
  }
  const match=path.match(/^\/api\/desktop\/tile\/(\d{1,2})\/(\d{1,6})\/(\d{1,6})$/);
  if(!match)return fail();
  const [z,x,y]=match.slice(1).map(Number),max=2**z;
  if(z<9||z>19||x<0||x>=max||y<0||y>=max)return fail();
  const latitude=row=>Math.atan(Math.sinh(Math.PI*(1-2*row/max)))*180/Math.PI;
  if((x+1)*360/max-180 < -10 || x*360/max-180 > 3 || latitude(y+1)>62 || latitude(y)<48)return fail();
  const target=new URL('https://tile.googleapis.com/v1/2dtiles/'+z+'/'+x+'/'+y);target.search=new URLSearchParams({session,key});
  return await googleRequest(target);
 }catch(e){return reply({error:'Maps service unavailable',reason:String(e?.message||e?.name||'Connection failed').replaceAll(key,'[redacted]').slice(0,160)},502)}
}
// Ember's published GTFS schedule is indexed daily; live positions and predictions
// are decoded from its official GTFS-Realtime feed.
const emberBase='https://raw.githubusercontent.com/benjsuk/busapp/ember-data/';
async function emberIndex(path){
 const r=await fetch(emberBase+path+'.json',{signal:AbortSignal.timeout(6000),cf:{cacheTtl:300,cacheEverything:true}});
 if(r.status===404)return null;
 if(!r.ok)throw Error('Ember timetable unavailable');
 return r.json();
}
function protobuf(bytes){
 const fields=new Map();let i=0;
 function varint(){let n=0,f=1,low=0;for(let k=0;k<10&&i<bytes.length;k++){const b=bytes[i++];n+=(b&127)*f;if(k<5)low|=(b&127)<<(7*k);if(b<128)return n>Number.MAX_SAFE_INTEGER?low:n;f*=128}throw Error('Invalid protobuf')}
 while(i<bytes.length){
  const tag=varint(),id=Math.floor(tag/8),wire=tag%8;let value;
  if(wire===0)value=varint();
  else if(wire===2){const n=varint();if(n>bytes.length-i)throw Error('Truncated protobuf');value=bytes.subarray(i,i+n);i+=n}
  else if(wire===5){if(i+4>bytes.length)throw Error('Truncated protobuf');value=new DataView(bytes.buffer,bytes.byteOffset+i,4).getFloat32(0,true);i+=4}
  else if(wire===1){i+=8;continue}
  else throw Error('Unsupported protobuf field');
  if(!fields.has(id))fields.set(id,[]);fields.get(id).push(value)
 }
 return fields;
}
const first=(f,k)=>f.get(k)?.[0];
const child=(f,k)=>protobuf(first(f,k)||new Uint8Array());
const utf8=new TextDecoder();
const string=(f,k)=>{const v=first(f,k);return v instanceof Uint8Array?utf8.decode(v):''};
async function emberRealtime(){
 const r=await fetch('https://api.ember.to/v1/gtfs/realtime/',{signal:AbortSignal.timeout(6000),cf:{cacheTtl:10,cacheEverything:true}});
 if(!r.ok)throw Error('Ember live feed unavailable');
 const feed=protobuf(new Uint8Array(await r.arrayBuffer())),vehicles=[],updates=new Map();
 for(const raw of feed.get(2)||[]){
  const e=protobuf(raw);
  if(first(e,4)){
   const v=child(e,4),trip=child(v,1),p=child(v,2),vehicle=child(v,8);
   vehicles.push({id:string(vehicle,1)||string(e,1),trip:string(trip,1),date:string(trip,3),lat:first(p,1),lng:first(p,2),bearing:first(p,3),timestamp:first(v,5)*1000,sequence:first(v,3),status:first(v,4)??2,stop:string(v,7)});
  }
  if(first(e,3)){
   const u=child(e,3),trip=child(u,1),calls=new Map();
   for(const rawCall of u.get(2)||[]){
    const c=protobuf(rawCall),a=child(c,2),d=child(c,3);
    calls.set(first(c,1),{arrival:first(a,2)*1000,departure:first(d,2)*1000,arrivalDelay:first(a,1)==null?null:first(a,1)|0,departureDelay:first(d,1)==null?null:first(d,1)|0,stop:string(c,4),relationship:first(c,5)});
   }
   updates.set(string(trip,1)+'-'+string(trip,3),{calls,cancelled:first(trip,4)===3});
  }
 }
 return {vehicles,updates};
}
const distanceMeters=(lat,lng,a,b)=>111195*Math.hypot(lat-a,(lng-b)*Math.cos(lat*Math.PI/180));
const emberDates=new Map();
const londonOffset=new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/London',timeZoneName:'shortOffset'});
function emberTime(day,seconds){
 if(!emberDates.has(day)){
  const midnight=Date.UTC(+day.slice(0,4),+day.slice(4,6)-1,+day.slice(6,8));
  const tz=londonOffset.formatToParts(midnight+12*3600000).find(p=>p.type==='timeZoneName')?.value;
  if(emberDates.size>64)emberDates.clear();
  emberDates.set(day,midnight-Number(tz?.replace('GMT','')||0)*3600000);
 }
 return emberDates.get(day)+seconds*1000;
}
// Ember occasionally reports a prediction against the previous/next service
// date. Align a one-day discrepancy with the published call, preserving delays.
function emberExpected(scheduled,prediction,kind){
 const raw=prediction?.[kind],delay=prediction?.[kind+'Delay'];
 if(Number.isFinite(raw)&&raw>0){
  const difference=raw-scheduled;
  if(Math.abs(difference)<=12*3600000)return raw;
  if(Math.abs(difference)<=36*3600000)return scheduled+difference-Math.round(difference/86400000)*86400000;
 }
 if(Number.isFinite(delay)&&Math.abs(delay)<=12*3600)return scheduled+delay*1000;
 return null;
}
const iso=time=>({value:new Date(time).toISOString()});
const emberKey=(id,day)=>'ember-'+id+'-'+day;
async function emberStops(lat,lng,at,live,maxWalk=670){
 const radius=maxWalk===670?780:maxWalk/1.25,latSpan=radius/111195,lngSpan=latSpan/Math.cos(lat*Math.PI/180);
 const [calendar,trips]=await Promise.all([emberIndex('calendar'),emberIndex('trips')]);
 if(!calendar||!trips)throw Error('Ember index unavailable');
 const keys=[];
 for(let x=Math.floor((lat-latSpan)*20);x<=Math.floor((lat+latSpan)*20);x++)
  for(let y=Math.floor((lng-lngSpan)*20);y<=Math.floor((lng+lngSpan)*20);y++)keys.push('cell/'+x+'_'+y);
 const cells=await Promise.all(keys.map(emberIndex)),stops=[],events=[];
 const start=at??Date.now()-45*60000,end=start+8*3600000;
 const days=Object.entries(calendar).filter(([day])=>Math.abs(emberTime(day,43200)-start)<2*86400000).map(([day,services])=>[day,new Set(services)]);
 for(const cell of cells)for(const [id,[name,a,b,calls]] of Object.entries(cell||{})){
  const distance=distanceMeters(lat,lng,a,b);if(distance>(maxWalk===670?670:maxWalk/1.25))continue;
  stops.push({StopLabel:id,Name:name,Geocode:{Latitude:a,Longitude:b},WalkLeg:{LegPath:{TotalDistance:Math.ceil(distance*1.25)}}});
  for(const [trip,seq,arrival,departure,pickup,dropoff] of calls){
   const meta=trips[trip];if(!meta)continue;
   for(const [day,services] of days){
    if(!services.has(meta[1]))continue;
    const scheduled=emberTime(day,departure);
    const update=live?.updates.get(trip+'-'+day);if(update?.cancelled)continue;
    const prediction=update?.calls.get(seq);
    if(prediction?.relationship===1)continue;
    const expected=emberExpected(scheduled,prediction,"departure"),expectedArrival=emberExpected(emberTime(day,arrival),prediction,"arrival");
    if(Math.max(scheduled,expected||0)<start||scheduled>end)continue;
    const activity=pickup===1?'setDownOnly':dropoff===1?'pickUpOnly':'pickUpAndSetDown';
    events.push({StopLabel:id,Trip:{TripId:emberKey(trip,day),DestinationBoard:meta[2],Operator:'Ember',Service:{ServiceId:'ember-'+meta[0],ServiceNumber:meta[0]}},ScheduledArrivalTime:{...iso(emberTime(day,arrival)),StopActivity:activity},ScheduledDepartureTime:{...iso(scheduled),StopActivity:activity},...(Number.isFinite(expected)?{EstimatedDepartureTime:iso(expected)}:{}),...(Number.isFinite(expectedArrival)?{EstimatedArrivalTime:iso(expectedArrival)}:{})});
   }
  }
 }
 events.sort((a,b)=>a.ScheduledDepartureTime.value.localeCompare(b.ScheduledDepartureTime.value));
 return {Stops:{Stop:stops},Events:{Event:events}};
}
// Match a live vehicle to the ordered route shape near its reported stop.
// A stale stop reference must not keep a bus at a stop it has physically passed.
function emberNextCall(vehicle,calls,shape){
 if(!calls.length)return {index:-1,atStop:false};
 let index=calls.findIndex(c=>c.sequence===vehicle.sequence&&Number.isFinite(vehicle.sequence));
 const reported=calls.findIndex(c=>c.stop===vehicle.stop);
 if(index<0)index=reported;
 if(index<0)index=calls.findIndex(c=>(c.expected??c.scheduled)>=vehicle.timestamp);
 if(index<0)index=calls.length-1;
 const point=[vehicle.lat,vehicle.lng],reportedIndex=index;
 const nearStop=()=>distanceMeters(point[0],point[1],...calls[index].point);
 if(vehicle.status===1&&nearStop()<45)return {index,atStop:true};
 if(!Array.isArray(shape)||shape.length<2||index>=calls.length-1)return {index,atStop:false};
 const progress=[0];
 for(let i=1;i<shape.length;i++)progress.push(progress[i-1]+distanceMeters(...shape[i-1],...shape[i]));
 const project=(p,start,end,heading)=>{
  let best=null;
  const scale=111195*Math.cos(p[0]*Math.PI/180);
  for(let i=start;i<end;i++){
   const a=shape[i],b=shape[i+1];
   const x=(a[1]-p[1])*scale,y=(a[0]-p[0])*111195;
   const dx=(b[1]-a[1])*scale,dy=(b[0]-a[0])*111195;
   const length=dx*dx+dy*dy;if(length===0)continue;
   const fraction=Math.max(0,Math.min(1,-(x*dx+y*dy)/length));
   const error=Math.hypot(x+dx*fraction,y+dy*fraction);
   const bearing=(Math.atan2(dx,dy)*180/Math.PI+360)%360;
   const angle=Number.isFinite(heading)?Math.abs(((bearing-heading+540)%360)-180):0;
   const score=error+angle/180*20;
   if(!best||score<best.score)best={index:i,along:progress[i]+fraction*(progress[i+1]-progress[i]),error,score};
  }
  return best;
 };
 // Sequential anchors avoid choosing the wrong occurrence of a stop on a loop.
 const anchors=[];let start=0;
 for(let i=0;i<Math.min(calls.length,index+3);i++){
  const projected=project(calls[i].point,start,shape.length-1);
  if(!projected)return {index:reportedIndex,atStop:false};
  anchors.push(projected);start=projected.index;
 }
 const before=anchors[Math.max(0,index-1)],after=anchors[Math.min(anchors.length-1,index+2)];
 const gps=project(point,before.index,Math.min(shape.length-1,after.index+1),vehicle.bearing);
 if(!gps||gps.error>80)return {index:reportedIndex,atStop:false};
 while(index+1<anchors.length){
  const stop=anchors[index],next=anchors[index+1];
  const threshold=Math.max(30,Math.min(80,(next.along-stop.along)*0.35));
  if(stop.error>100||next.along<stop.along||gps.along-stop.along<threshold)break;
  index++;
 }
 return {index,atStop:false};
}
async function emberBuses(lat,lng,live){
 if(!live)throw Error('Ember realtime unavailable');
 const trips=await emberIndex('trips');if(!trips)throw Error('Ember timetable unavailable');
 const nearby=live.vehicles.filter(v=>Number.isFinite(v.lat)&&Number.isFinite(v.lng)&&distanceMeters(lat,lng,v.lat,v.lng)<=20000&&trips[v.trip]&&/^\d{8}$/.test(v.date));
 const stops=nearby.length?await emberIndex('stops'):null;
 const shapes=new Map();
 const services=(await Promise.all(nearby.map(async v=>{
  const meta=trips[v.trip],update=live.updates.get(v.trip+'-'+v.date);
  if(update?.cancelled)return null;
  const detail=await emberIndex('trip/'+v.trip).catch(()=>null);
  const rawCalls=detail?.[4]||[];
  let shift=0;
  if(rawCalls.length&&Number.isFinite(v.timestamp)){
   const first=emberTime(v.date,rawCalls[0][2]),last=emberTime(v.date,rawCalls.at(-1)[2]);
   if(v.timestamp<first-12*3600000||v.timestamp>last+12*3600000){
    const difference=v.timestamp-(first+last)/2;
    if(Math.abs(difference)<=36*3600000)shift=Math.round(difference/86400000)*86400000;
   }
  }
  const calls=rawCalls.map(c=>{
   const stop=stops?.[c[0]],prediction=update?.calls.get(c[1]);
   if(!stop)return null;
   const scheduled=emberTime(v.date,c[2])+shift;
   return {stop:c[0],sequence:c[1],name:stop[0],point:stop.slice(1),scheduled,expected:emberExpected(scheduled,prediction,"arrival")};
  }).filter(Boolean);
  const shapeId=detail?.[3];
  if(shapeId&&!shapes.has(shapeId))shapes.set(shapeId,emberIndex('shape/'+shapeId).catch(()=>null));
  const shape=shapeId?await shapes.get(shapeId):null;
  const location=emberNextCall(v,calls,shape),next=calls[location.index],previous=(v.stop||Number.isFinite(v.sequence))?calls[location.index-1]:null;
  return {operator:'Ember',vehicleId:'ember-'+v.id,tripId:emberKey(v.trip,v.date),serviceId:'ember-'+meta[0],serviceNumber:meta[0],latitude:v.lat,longitude:v.lng,heading:v.bearing,lastSeenAtTelemetrySource:v.timestamp,finalStopName:meta[2],fleetNumber:v.id,kmlUrl:'/api/journey/'+emberKey(v.trip,v.date)+'.kml',emberCalls:calls,nextStopIndex:location.index>=0?location.index:null,nextStopName:next?.name,nextStopReference:next?.stop,currentStopOnRoute:location.atStop?next?.stop:null,previousStopOnRoute:previous?.stop,aimedNextStopArrivalTime:next?.scheduled,expectedNextStopArrivalTime:next?.expected,aimedOriginStopDepartureTime:calls[0]?.scheduled,aimedFinalStopArrivalTime:calls.at(-1)?.scheduled};
 }))).filter(Boolean);
 return {services};
}
const escapeXml=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
async function emberJourney(id){
 const match=id.match(/^ember-([A-Za-z0-9_-]{1,80})-(\d{8})$/);
 if(!match)return new Response('Invalid trip',{status:400});
 const [trip,stops]=await Promise.all([emberIndex('trip/'+match[1]),emberIndex('stops')]);
 if(!trip||!stops)return new Response('Trip unavailable',{status:404});
 const shape=await emberIndex('shape/'+trip[3]);
 const points=(shape||trip[4].map(c=>stops[c[0]].slice(1))).map(p=>p[1]+','+p[0]).join(' ');
 const calls=trip[4].map(c=>{const s=stops[c[0]];return '<Placemark><name>'+escapeXml(s[0])+'</name><description>'+emberTime(match[2],c[2])+'</description><Point><coordinates>'+s[2]+','+s[1]+'</coordinates></Point></Placemark>'}).join('');
 return new Response('<kml><Document><Placemark><LineString><coordinates>'+points+'</coordinates></LineString></Placemark>'+calls+'</Document></kml>',{headers:{'Content-Type':'application/vnd.google-earth.kml+xml','Cache-Control':'public, max-age=300'}});
}

const stagecoachBase='https://raw.githubusercontent.com/benjsuk/busapp/stagecoach-data/';
let stagecoachGeneration={value:'release-0.4.2',expires:0};
async function stagecoachRevision(){
 if(stagecoachGeneration.expires>Date.now())return stagecoachGeneration.value;
 try{
  const response=await fetch(stagecoachBase+'manifest.json',{signal:AbortSignal.timeout(4000),cf:{cacheTtlByStatus:{'200-299':60,'404':0,'500-599':0},cacheEverything:true}});
  const generation=response.ok?(await response.json()).generation:null;
  if(typeof generation==='string'&&/^[a-f0-9]{20}$/.test(generation))stagecoachGeneration.value=generation;
 }catch{}
 stagecoachGeneration.expires=Date.now()+60000;
 return stagecoachGeneration.value;
}
async function stagecoachIndex(path,revision){
 const r=await fetch(stagecoachBase+path+'.json?v='+revision,{signal:AbortSignal.timeout(7000),cf:{cacheTtlByStatus:{'200-299':3600,'404':0,'500-599':0},cacheEverything:true}});
 return r.ok?await r.json():null;
}
// Stop locations come from the published timetable index, not the departure
// boards, so a stop stays visible even when it has no upcoming departures.
async function stagecoachStops(lat,lng,maxWalk){
 const revision=await stagecoachRevision();
 const index=await stagecoachIndex('stops',revision);
 if(!index)throw Error('Stagecoach stop index unavailable');
 const limit=maxWalk===670?670:maxWalk/1.25;
 const stops=[];
 for(const [id,[name,a,b]] of Object.entries(index)){
  if(typeof name!=='string'||!Number.isFinite(a)||!Number.isFinite(b))continue;
  const distance=distanceMeters(lat,lng,a,b);
  if(distance>limit)continue;
  stops.push({StopLabel:id,Name:name,Geocode:{Latitude:a,Longitude:b},WalkLeg:{LegPath:{TotalDistance:Math.ceil(distance*1.25)}}});
 }
 return {Stops:{Stop:stops}};
}
async function stagecoachJourney(key){
 const match=key.match(/^sc-([A-Za-z0-9_-]{1,40})~([A-Za-z0-9_-]{1,40})~([A-Za-z0-9_-]{1,40})~(\d{13})~([IOU])~([a-f0-9]{0,128})(?:~([A-Za-z0-9_-]{1,40})~(\d{13}))?$/);
 if(!match)return new Response('Invalid trip',{status:400});
 const [,line,trip,stop,stamp,direction,destinationHex,hintStop,hintStamp]=match,at=Number(stamp);
 const destination=new TextDecoder().decode(Uint8Array.from(destinationHex.match(/../g)||[],p=>parseInt(p,16))).trim().toLowerCase();
 const revision=await stagecoachRevision();
 const variants=await stagecoachIndex('route/'+line.toUpperCase(),revision);
 if(!variants?.length)return new Response('Route unavailable',{status:404});
 const parts=new Intl.DateTimeFormat('en-CA',{timeZone:'Europe/London',year:'numeric',month:'2-digit',day:'2-digit'}).formatToParts(at);
 const component=type=>parts.find(p=>p.type===type)?.value;
 const date=component('year')+'-'+component('month')+'-'+component('day');
 const prev=new Date(Date.parse(date+'T00:00:00Z')-86400000).toISOString().slice(0,10);
 const candidates=[];
 for(const variant of variants){
  const [id,departure,offsets,start,end,dir,dest,code,stopIds,terminal,days=127]=variant;
  if(direction!=='U'&&dir!==(direction==='I'?'inbound':'outbound'))continue;
  for(const day of [date,prev]){
   if(day<start||day>end||!(days&(1<<new Date(day+"T12:00:00Z").getUTCDay())))continue;
   for(let i=0;i<stopIds.length;i++){
    if(stopIds[i]!==stop)continue;
    const time=emberTime(day.replaceAll('-',''),departure+offsets[i]);
    const error=Math.abs(time-at);
    if(error<=480000){
     const destinationMatch=!!destination&&[dest,terminal].some(v=>String(v).toLowerCase().includes(destination));
     let hintError=Infinity;
     if(hintStop)for(let h=0;h<stopIds.length;h++)if(stopIds[h]===hintStop)hintError=Math.min(hintError,Math.abs((offsets[h]-offsets[i])*1000-(Number(hintStamp)-at)));
     candidates.push({variant,day,error,shift:at-time,codeMatch:code===trip,destinationMatch,hintError});
    }
   }
  }
 }
 candidates.sort((a,b)=>Number(b.hintError<=120000)-Number(a.hintError<=120000)||Number(b.destinationMatch)-Number(a.destinationMatch)||a.error-b.error||Number(b.codeMatch)-Number(a.codeMatch)||b.variant[3].localeCompare(a.variant[3]));
 const best=candidates[0];
 if(!best)return new Response('Matching route unavailable',{status:404});
 const conflicting=candidates.some(c=>(c.hintError<=120000)===(best.hintError<=120000)&&c.error===best.error&&c.codeMatch===best.codeMatch&&c.destinationMatch===best.destinationMatch&&c.variant[3]===best.variant[3]&&c.variant[0]!==best.variant[0]);
 if(conflicting)return new Response('Matching route ambiguous',{status:404});
 best.shape=await stagecoachIndex('shape/'+best.variant[0],revision);
 if(!best.shape)return new Response('Route unavailable',{status:404});
 const [calls,shape]=best.shape,[,departure,offsets]=best.variant;
 const start=emberTime(best.day.replaceAll('-',''),departure)+best.shift;
 const points=shape.map(p=>p[1]+','+p[0]).join(' ');
 const stops=calls.map((c,i)=>'<Placemark><name>'+escapeXml(c[1])+'</name><description>'+(start+offsets[i]*1000)+'</description><Point><coordinates>'+c[3]+','+c[2]+'</coordinates></Point></Placemark>').join('');
 return new Response('<kml><Document><Placemark><LineString><coordinates>'+points+'</coordinates></LineString></Placemark>'+stops+'</Document></kml>',{headers:{'Content-Type':'application/vnd.google-earth.kml+xml','Cache-Control':'no-store'}});
}

// The council publishes timetables but no public vehicle position feed. The
// resulting positions are interpolated between timed stops and marked as estimates.
const highlandBase='https://raw.githubusercontent.com/benjsuk/busapp/highland-data/';
let highlandNetwork={value:null,expires:0};
async function highlandIndex(){
 if(highlandNetwork.value&&highlandNetwork.expires>Date.now())return highlandNetwork.value;
 const r=await fetch(highlandBase+'network.json?coordinates=bng-tracks-1.0.9',{signal:AbortSignal.timeout(7000),cf:{cacheTtl:1800,cacheEverything:true}});
 if(!r.ok)throw Error('Highland Council timetable unavailable');
 const value=await r.json();if(!Array.isArray(value))throw Error('Invalid Highland Council index');
 highlandNetwork={value,expires:Date.now()+60000};return value;
}
const highlandTripId=(p,day,depart)=>'hc-'+p.id+'-'+day+'-'+depart;
function highlandKml(p,day,depart){
 const start=emberTime(day,depart),path=p.shape.map(c=>c[1]+','+c[0]).join(' ');
 const stops=p.calls.map(c=>'<Placemark><name>'+escapeXml(c[1])+'</name><description>'+Math.round(start+c[4]*1000)+'</description><Point><coordinates>'+c[3]+','+c[2]+'</coordinates></Point></Placemark>').join('');
 return new Response('<kml><Document><Placemark><LineString><coordinates>'+path+'</coordinates></LineString></Placemark>'+stops+'</Document></kml>',{headers:{'Content-Type':'application/vnd.google-earth.kml+xml','Cache-Control':'no-store'}});
}
async function highlandJourney(key){
 const m=key.match(/^hc-([a-f0-9]{12})-(\d{8})-(\d{1,6})$/);if(!m)return new Response('Invalid trip',{status:400});
 const [,id,day,departure]=m,depart=Number(departure),patterns=await highlandIndex(),p=patterns.find(x=>x.id===id&&x.trips.some(t=>t[1]===depart));
 if(!p)return new Response('Route unavailable',{status:404});return highlandKml(p,day,depart);
}
const londonDayFormatter=new Intl.DateTimeFormat('en-CA',{timeZone:'Europe/London',year:'numeric',month:'2-digit',day:'2-digit'});
function highlandLocalDay(time){
 const parts=londonDayFormatter.formatToParts(time),get=t=>parts.find(x=>x.type===t)?.value;
 return get('year')+get('month')+get('day');
}
function highlandPoint(p,now,start){
 const calls=p.calls,times=calls.map(c=>start+c[4]*1000);let next=times.findIndex(t=>t>=now);if(next<0)next=calls.length-1;
 const a=Math.max(0,next-1),b=Math.min(calls.length-1,next),span=times[b]-times[a],f=span>0?Math.max(0,Math.min(1,(now-times[a])/span)):0;
 const lat=calls[a][2]+(calls[b][2]-calls[a][2])*f,lng=calls[a][3]+(calls[b][3]-calls[a][3])*f;
 const y=Math.sin((calls[b][3]-calls[a][3])*Math.PI/180)*Math.cos(calls[b][2]*Math.PI/180),x=Math.cos(calls[a][2]*Math.PI/180)*Math.sin(calls[b][2]*Math.PI/180)-Math.sin(calls[a][2]*Math.PI/180)*Math.cos(calls[b][2]*Math.PI/180)*Math.cos((calls[b][3]-calls[a][3])*Math.PI/180);
 return {lat,lng,bearing:(Math.atan2(y,x)*180/Math.PI+360)%360,next,previous:a};
}
const highlandPatternBounds=new WeakMap();
function highlandBounds(pattern){
 let bounds=highlandPatternBounds.get(pattern);
 if(!bounds){
  bounds={south:Infinity,north:-Infinity,west:Infinity,east:-Infinity};
  for(const [,,lat,lng] of pattern.calls){
   bounds.south=Math.min(bounds.south,lat);bounds.north=Math.max(bounds.north,lat);
   bounds.west=Math.min(bounds.west,lng);bounds.east=Math.max(bounds.east,lng);
  }
  highlandPatternBounds.set(pattern,bounds);
 }
 return bounds;
}
async function highlandServices(lat,lng,at,stops,maxWalk=670){
 const radius=stops?(maxWalk===670?670:maxWalk/1.25):20000;
 const lngScale=Math.cos(lat*Math.PI/180);
 const patterns=(await highlandIndex()).filter(p=>{
  // An interpolated position cannot be outside the bounds of its calls.
  const bounds=highlandBounds(p);
  const dy=Math.max(0,bounds.south-lat,lat-bounds.north);
  const dx=Math.max(0,bounds.west-lng,lng-bounds.east);
  return 111195*Math.hypot(dy,dx*lngScale)<=radius;
 }),now=at??Date.now(),day=highlandLocalDay(now),previous=new Date(Date.parse(day.slice(0,4)+'-'+day.slice(4,6)+'-'+day.slice(6,8)+'T00:00:00Z')-86400000).toISOString().slice(0,10).replaceAll('-','');
 const serviceDays=[previous,day],services=[],stopMap=new Map(),eventKeys=new Set();
 if(stops)for(const p of patterns)for(const c of p.calls){const distance=distanceMeters(lat,lng,c[2],c[3]);if(distance<=(maxWalk===670?670:maxWalk/1.25)){const stopId=c[0];stopMap.set(stopId,{StopLabel:stopId,Name:c[1],Geocode:{Latitude:c[2],Longitude:c[3]},WalkLeg:{LegPath:{TotalDistance:Math.round(distance*1.25)}}});}}
 for(const p of patterns)for(const serviceDay of serviceDays){
  const mask=1<<new Date(serviceDay.slice(0,4)+'-'+serviceDay.slice(4,6)+'-'+serviceDay.slice(6,8)+'T12:00:00Z').getUTCDay();
  if(serviceDay<p.start.replaceAll('-','')||serviceDay>p.end.replaceAll('-',''))continue;
  for(const trip of p.trips){
   const [code,depart,daysMask=127,operates=[],doesNotOperate=[]]=trip;
   if(doesNotOperate.includes(serviceDay)||(!operates.includes(serviceDay)&&!(daysMask&mask)))continue;
   const start=emberTime(serviceDay,depart),end=start+p.calls.at(-1)[4]*1000,tripId=highlandTripId(p,serviceDay,depart),callTimes=p.calls.map(c=>start+c[4]*1000);
   if(stops){
    for(let i=0;i<p.calls.length;i++){
     const c=p.calls[i],when=callTimes[i];if(when<now-60000||when>now+8*3600000||distanceMeters(lat,lng,c[2],c[3])>20000)continue;
     if(distanceMeters(lat,lng,c[2],c[3])>(maxWalk===670?670:maxWalk/1.25))continue;
     const stopId=c[0];
     const eventKey=stopId+'|'+tripId+'|'+when;if(eventKeys.has(eventKey))continue;eventKeys.add(eventKey);
     services.push({StopLabel:stopId,ScheduledDepartureTime:{value:new Date(when).toISOString()},Trip:{TripId:tripId,Operator:'Highland Council',positionEstimate:true,Service:{ServiceId:'hc-'+p.id,ServiceNumber:p.line,Direction:p.direction,Description:p.destination},DestinationBoard:p.destination,originStopName:p.calls[0][1],finalStopName:p.calls.at(-1)[1],aimedOriginStopDepartureTime:start,aimedNextStopArrivalTime:when,aimedFinalStopArrivalTime:end,kmlUrl:'/api/journey/'+tripId+'.kml'}});
    }
   }else if(now>=start-60000&&now<=end+180000){
    const point=highlandPoint(p,now,start);if(distanceMeters(lat,lng,point.lat,point.lng)>20000)continue;
    const next=p.calls[point.next];
    services.push({operator:'Highland Council',vehicleId:tripId,tripId,serviceId:'hc-'+p.id,serviceNumber:p.line,latitude:point.lat,longitude:point.lng,heading:point.bearing,calculatedHeading:point.bearing,lastSeenAtTelemetrySource:now,positionEstimate:true,positionEstimateSource:'Published timetable · interpolated between stops',originStopName:p.calls[0][1],nextStopName:next?.[1]||p.calls.at(-1)[1],finalStopName:p.calls.at(-1)[1],aimedOriginStopDepartureTime:start,aimedNextStopArrivalTime:callTimes[point.next]||end,aimedFinalStopArrivalTime:end,kmlUrl:'/api/journey/'+tripId+'.kml',serviceDescription:p.destination});
   }
  }
 }
 return stops?{Stops:{Stop:[...stopMap.values()]},Events:{Event:services}}:{services};
}

// Citylink's public tracker currently exposes a short rolling window. Query
// both ends of the Inverness corridor once per snapshot, never per map tile.
const citylinkBase='https://citylink.tmpanel.co.uk';
const citylinkOperator='Scottish Citylink';
const citylinkDate=(day,value)=>{
 const m=String(value??'').match(/^(?:(\d{4})-(\d{2})-(\d{2})T)?(\d{2}):(\d{2})(?::(\d{2}))?$/);
 if(!m||+m[4]>23||+m[5]>59)return null;
 return emberTime(m[1]?m[1]+m[2]+m[3]:day,+m[4]*3600 + +m[5]*60 + +(m[6]||0));
};
async function citylinkSnapshot(origin){
 const key=new Request(origin+'/internal-cache/citylink-inverness-v1');
 const cached=await caches.default.match(key);
 if(cached)return cached.json();
 const signal=AbortSignal.timeout(5500);
 const home=await fetch(citylinkBase+'/',{signal,redirect:'manual'});
 if(!home.ok)throw Error('Tracker unavailable');
 const token=(await home.text()).match(/<meta name="BgpJnMu"\s+content="([^"]+)"/)?.[1];
 const cookies=home.headers.getSetCookie?.()??home.headers.getAll?.('Set-Cookie')??[];
 const cookie=cookies.map(value=>value.split(';')[0]).join('; ');
 if(!token||!cookie)throw Error('Tracker session unavailable');
 const post=async(method,data)=>{
  const r=await fetch(citylinkBase+'/Tracker/'+method,{method:'POST',signal,redirect:'manual',
   headers:{rCm0d1rJ:token,Cookie:cookie,Origin:citylinkBase,Referer:citylinkBase+'/', 'X-Requested-With':'XMLHttpRequest'},
   body:new URLSearchParams(data)});
  if(!r.ok)throw Error('Tracker response '+r.status);
  return r.json();
 };
 const ends=['Inverness Bus Station','Edinburgh Bus Station'];
 const trips=new Map();
 for(const from of [0,1]){
  const list=await post('GetJourney',{FromStage:ends[from],ToStage:ends[1-from],RouteID:'0',TicketNumber:'',IsStageSelection:'true'});
  const entries=[...String(list.JourneyList||'').matchAll(/<div\b[^>]*\bdata-jrnyid="[^"]*"[^>]*>/gi)].slice(0,12);
  for(const [tag] of entries){
   const fields=Object.fromEntries([...tag.matchAll(/\bdata-([a-z-]+)="([^"]*)"/g)].map(([,k,v])=>[k,v]));
   const date=fields.startdate?.match(/^(\d{2})\/(\d{2})\/(\d{4}) (\d{2}:\d{2}:\d{2})$/);
   if(!date||!/^P?M9[01]$/.test(fields.routeno)||!/^\d{1,10}$/.test(fields.jrnyid)||!/^\d{1,25}$/.test(fields.journeyid))continue;
   const day=date[3]+date[2]+date[1],start=citylinkDate(day,date[4]);
   if(!start||start<Date.now()-7*3600000||start>Date.now()+30*3600000)continue;
   const id='cl-'+fields.jrnyid+'-'+start;
   trips.set(id,{id,day,start,line:fields.routeno,jrny:fields.jrnyid,live:fields.journeyid});
  }
 }
 const ordered=[...trips.values()].sort((a,b)=>Number(b.live!=='0')-Number(a.live!=='0')||a.start-b.start).slice(0,12);
 const read=async trip=>{
  const {entity}=await post('GetJourneyStage',{JrnyID:trip.jrny,JourneyID:trip.live});
  const source=typeof entity==='string'?JSON.parse(entity):entity;
  const calls=[];
  for(const s of (source?.Table1||[]).slice(0,90)){
   const lat=Number(s.Lat),lng=Number(s.Lng);
   let when=citylinkDate(trip.day,s.NormalDeparture);
   if(!when||lat<49||lat>61||lng< -9||lng>2||!Number.isFinite(lat+lng)||!s.StageName)continue;
   if(when<trip.start-12*3600000)when+=86400000;
   if(when<trip.start-3600000||when>trip.start+9*3600000||when<(calls.at(-1)?.when||0))continue;
   calls.push({name:String(s.StageName).slice(0,150),lat,lng,when,
    observed:trip.live!=='0'?citylinkDate(trip.day,s.StageOutDtTime??s.StageInDtTime):null});
  }
  const gps=source?.Table2?.[0];
  return calls.length>=2?{...trip,calls,gps:gps?{lat:Number(gps.Lat),lng:Number(gps.Lng),time:citylinkDate(trip.day,gps.GeoDtTime)}:null}:null;
 };
 const value=[];
 for(let offset=0;offset<ordered.length;offset+=3){
  const batch=await Promise.allSettled(ordered.slice(offset,offset+3).map(read));
  for(const item of batch)if(item.status==='fulfilled'&&item.value)value.push(item.value);
 }
 if(value.length)await caches.default.put(key,Response.json(value,{headers:{'Cache-Control':'public, max-age=75'}})).catch(()=>{});
 return value;
}
const citylinkStop=c=>'cl-'+c.lat.toFixed(5)+'-'+c.lng.toFixed(5);
async function citylinkServices(origin,lat,lng,at,stops,maxWalk){
 // Edinburgh–Inverness pilot, including the intermediate corridor.
 if(lat<55.8||lat>57.75||lng< -4.65||lng> -2.95||at&&at>Date.now()+30*3600000)return null;
 const trips=await citylinkSnapshot(origin),now=Date.now(),services=[],locations=new Map();
 for(const t of trips){
  const first=t.calls[0],last=t.calls.at(-1),route='/api/journey/'+t.id+'.kml';
  const metadata={operator:citylinkOperator,tripId:t.id,serviceId:'cl-'+t.line,serviceNumber:t.line,
   originStopName:first.name,finalStopName:last.name,aimedOriginStopDepartureTime:first.when,
   aimedFinalStopArrivalTime:last.when,kmlUrl:route};
  const anchor=t.calls.findLast(c=>c.observed&&c.observed<=now&&Math.abs(c.observed-c.when)<=90*60000);
  const delay=anchor?anchor.observed-anchor.when:0;
  if(stops){
   for(const c of t.calls){
    const distance=distanceMeters(lat,lng,c.lat,c.lng);
    if(distance>(maxWalk===670?670:maxWalk/1.25))continue;
    const id=citylinkStop(c);
    locations.set(id,{StopLabel:id,Name:c.name,Geocode:{Latitude:c.lat,Longitude:c.lng},WalkLeg:{LegPath:{TotalDistance:Math.round(distance*1.25)}}});
    if(c.when<(at??now)-60000||c.when>(at??now)+8*3600000)continue;
    const time=iso(c.when);
    services.push({StopLabel:id,ScheduledArrivalTime:{...time,...(c===first?{StopActivity:'pickUpOnly'}:c===last?{StopActivity:'setDownOnly'}:{})},
     ...(c!==last?{ScheduledDepartureTime:time}:{}),
     Trip:{...metadata,TripId:t.id,Operator:citylinkOperator,Service:{ServiceId:metadata.serviceId,ServiceNumber:t.line,Description:last.name},DestinationBoard:last.name}});
   }
  }else if(now>=first.when+delay&&now<=last.when+delay){
   const p=highlandPoint({calls:t.calls.map(c=>[null,c.name,c.lat,c.lng,(c.when-first.when)/1000])},now,first.when+delay);
   const gps=t.gps,live=gps?.time&&now-gps.time>=0&&now-gps.time<=120000&&
    Number.isFinite(gps.lat+gps.lng)&&distanceMeters(p.lat,p.lng,gps.lat,gps.lng)<30000;
   const point=live?gps:p;
   if(distanceMeters(lat,lng,point.lat,point.lng)>20000)continue;
   services.push({...metadata,vehicleId:t.id,latitude:point.lat,longitude:point.lng,
    heading:p.bearing,lastSeenAtTelemetrySource:live?gps.time:now,positionEstimate:!live,
    positionEstimateSource:anchor?'Estimated position · live stop timings':'Estimated position · timetable',
    nextStopName:t.calls[p.next].name,aimedNextStopArrivalTime:t.calls[p.next].when,
    ...(anchor?{expectedNextStopArrivalTime:t.calls[p.next].when+delay}: {})});
  }
 }
 return stops?{Stops:{Stop:[...locations.values()]},Events:{Event:services}}:{services};
}
async function citylinkJourney(origin,path){
 const id=path.match(/^\/api\/journey\/(cl-\d{1,10}-\d{13})(?:\.kml)?$/)?.[1];
 if(!id)return new Response('Invalid trip',{status:400});
 const t=(await citylinkSnapshot(origin)).find(trip=>trip.id===id);
 if(!t)return new Response('Route unavailable',{status:404});
 const calls=t.calls.map(c=>'<Placemark><name>'+escapeXml(c.name)+'</name><description>'+c.when+
  '</description><Point><coordinates>'+c.lng+','+c.lat+'</coordinates></Point></Placemark>').join('');
 return new Response('<kml><Document>'+calls+'</Document></kml>',{headers:{'Content-Type':'application/vnd.google-earth.kml+xml','Cache-Control':'no-store'}});
}

// Operator-scoped vehicle requests are shared across map positions via the edge cache.
const busTimesBase='https://bustimes.org';
const busTimesMaxPositionAge=120000;
const busTimesOperators={FABD:'First Bus',FGLA:'First Bus',FLIX:'FlixBus',LOTH:'Lothian Buses'};
// Keep existing trip IDs and shared links valid across the adapter expansion.
const busTimesRef=(id,day)=>'fb-'+id+'-'+day;
function busTimesArea(lat,lng){
 const codes=[];
 if(lat>=56.97&&lat<=57.34&&lng>=-2.50&&lng<=-1.90)codes.push('FABD');
 if(lat>=55.63&&lat<=56.11&&lng>=-4.68&&lng<=-3.79)codes.push('FGLA');
 if(lat>=55.63&&lat<=56.13&&lng>=-3.85&&lng<=-2.62)codes.push('LOTH');
 if(lat>=54.6&&lat<=59&&lng>=-6.5&&lng<=-1.4)codes.push('FLIX');
 return codes;
}
async function busTimesJson(path,ttl,signal){
 const response=await fetch(busTimesBase+path,{signal,redirect:'manual',cf:{cacheTtlByStatus:{'200-299':ttl,'400-599':-1},cacheEverything:true}});
 if(!response.ok)throw Error('Bus Times response '+response.status);
 return response.json();
}
async function busTimesServices(lat,lng,at,stops,maxWalk,go){
 const codes=busTimesArea(lat,lng);
 if(!codes.length)return null;
 const signal=AbortSignal.timeout(4500),now=Date.now();
 if(!stops){
  const feeds=await Promise.allSettled(codes.map(async code=>{
   const rows=await busTimesJson('/vehicles.json?operator='+code,go?5:10,signal);
   return rows.flatMap(v=>{
    const [longitude,latitude]=v.coordinates||[],seen=Date.parse(v.datetime);
    const day=String(v.date||'').replaceAll('-',''),line=v.service?.line_name;
    // Operator-scoped results may omit the redundant operator_id field.
    if((v.operator_id&&v.operator_id!==code)||!line||!Number.isFinite(latitude+longitude+seen)||now-seen>=busTimesMaxPositionAge||seen>now+10000||
       distanceMeters(lat,lng,latitude,longitude)>20000)return [];
    const ref=Number.isSafeInteger(v.trip_id)&&/^\d{8}$/.test(day)?busTimesRef(v.trip_id,day):null;
    return [{operator:busTimesOperators[code],vehicleId:'fb-'+code+'-'+v.id,tripId:ref||'fb-vehicle-'+code+'-'+v.id,
     serviceId:'fb-'+code+'-'+line,serviceNumber:line,latitude,longitude,heading:v.heading,
     lastSeenAtTelemetrySource:seen,telemetryMaxAgeMs:busTimesMaxPositionAge,finalStopName:v.destination,delaySeconds:v.delay,
     nextStopReference:v.progress?.next_stop,previousStopOnRoute:v.progress?.prev_stop,
     ...(ref?{kmlUrl:'/api/journey/'+ref+'.kml'}:{})}];
   });
  }));
  return {services:feeds.flatMap(feed=>feed.status==='fulfilled'?feed.value:[])};
 }
 // Quantise the stop map and future board request so nearby clients can share
 // the upstream cache. Only query departure boards nearest the requested point.
 const centreLat=Number(lat.toFixed(2)),centreLng=Number(lng.toFixed(2));
 const radius=maxWalk===670?670:maxWalk/1.25;
 const dy=(radius+600)/111195,dx=(radius+600)/(111195*Math.cos(lat*Math.PI/180));
 const box=new URLSearchParams({xmin:(centreLng-dx).toFixed(3),ymin:(centreLat-dy).toFixed(3),
  xmax:(centreLng+dx).toFixed(3),ymax:(centreLat+dy).toFixed(3)});
 const [catalogs,data]=await Promise.all([
  Promise.allSettled(codes.map(code=>busTimesJson('/api/services/?operator='+code,3600,signal))),
  busTimesJson('/stops.json?'+box,900,signal)
 ]);
 const lines=new Map();
 for(let i=0;i<codes.length;i++){
  const catalog=catalogs[i];
  if(catalog.status==='fulfilled')lines.set(codes[i],new Set((catalog.value.results||[]).map(s=>s.line_name)));
 }
 const nearby=(data.features||[]).flatMap(f=>{
  const props=f.properties||{},id=props.url?.match(/^\/stops\/([A-Za-z0-9-]{4,30})$/)?.[1];
  const [lng2,lat2]=f.geometry?.coordinates||[],distance=distanceMeters(lat,lng,lat2,lng2);
  if(!id||!Number.isFinite(distance)||distance>radius)return [];
  const operators=codes.filter(code=>props.services?.some(line=>lines.get(code)?.has(line)));
  if(!operators.length)return [];
  return [{distance,id,operators,lines:operators.flatMap(code=>props.services.filter(line=>lines.get(code).has(line)).map(line=>code+':'+line)),stop:{StopLabel:id,Name:props.name,BusTimesLines:props.services,Geocode:{Latitude:lat2,Longitude:lng2},
   WalkLeg:{LegPath:{TotalDistance:Math.round(distance*1.25)}}}}];
 }).sort((a,b)=>a.distance-b.distance);
 const when=at?'?when='+encodeURIComponent(new Date(Math.floor(at/300000)*300000).toISOString()):'';
 const limit=maxWalk===670?5:8;
 // Reserve a slot for each operator so dense local stops cannot crowd out
 // a coach terminal. Query each stop once even if several operators call.
 const selected=new Set(codes.map(code=>nearby.find(s=>s.operators.includes(code))).filter(Boolean));
 if(at&&maxWalk!==670){
  for(const stop of nearby.slice(0,2))selected.add(stop);
  const covered=new Set([...selected].flatMap(stop=>stop.lines));
  while(selected.size<limit){
   let best,score=0;
   for(const stop of nearby){
    if(selected.has(stop))continue;
    const additional=stop.lines.filter(line=>!covered.has(line)).length;
    const weight=additional/(1+stop.distance/670);
    if(weight>score){score=weight;best=stop;}
   }
   if(!best)break;
   selected.add(best);
   for(const line of best.lines)covered.add(line);
  }
 }
 for(const stop of nearby){if(selected.size>=limit)break;selected.add(stop);}
 const boards=await Promise.allSettled([...selected].map(async ({id})=>{
  const board=await busTimesJson('/stops/'+id+'/times.json'+when+(at?'&limit=35':''),at?180:25,signal);
  return (board.times||[]).flatMap(t=>{
   const scheduled=Date.parse(t.aimed_departure_time??t.aimed_arrival_time),expected=Date.parse(t.expected_departure_time??t.expected_arrival_time);
   const arrival=Date.parse(t.aimed_arrival_time),departure=Date.parse(t.aimed_departure_time);
   const line=t.service?.line_name,operator=t.service?.operators?.find(o=>codes.includes(o.id))?.id;
   if(!Number.isSafeInteger(t.trip_id)||!line||!operator||!Number.isFinite(scheduled)||
      Math.max(scheduled,expected||0)<(at??now)-60000||scheduled>(at??now)+8*3600000)return [];
   // The provider supplies the operating date when available. The UTC stamp
   // alone cannot distinguish a late-night continuation from a new trip.
   const day=typeof t.date==='string'&&/^\d{4}-\d{2}-\d{2}$/.test(t.date)?t.date.replaceAll('-',''):highlandLocalDay(scheduled);
   const ref=busTimesRef(t.trip_id,day);
   return [{StopLabel:id,
    ...(Number.isFinite(departure)?{ScheduledDepartureTime:iso(departure)}:{}),
    ...(Number.isFinite(arrival)?{ScheduledArrivalTime:{...iso(arrival),...(!Number.isFinite(departure)?{StopActivity:'setDownOnly'}:{})}}:{}),
    ...(Number.isFinite(expected)&&Number.isFinite(departure)?{EstimatedDepartureTime:iso(expected)}:{}),
    ...(Number.isFinite(Date.parse(t.expected_arrival_time))?{EstimatedArrivalTime:iso(Date.parse(t.expected_arrival_time))}:{}),
    Trip:{TripId:ref,Operator:busTimesOperators[operator],Service:{ServiceId:'fb-'+operator+'-'+line,ServiceNumber:line},
     DestinationBoard:t.destination?.name??'',kmlUrl:'/api/journey/'+ref+'.kml'}}];
  });
 }));
 return {Stops:{Stop:nearby.map(x=>x.stop)},Events:{Event:boards.flatMap(v=>v.status==='fulfilled'?v.value:[])}};
}
function busTimesClock(value){
 const m=String(value??'').match(/^(?:(\d) )?(\d{1,2}):(\d{2})(?::\d{2})?$/);
 return m?+m[2]*3600 + +m[3]*60 + +(m[1]||0)*86400:null;
}
async function busTimesTrip(origin,id,signal){
 const key=new Request(origin+'/internal-cache/bus-times-trip-v1/'+id);
 const cached=await caches.default.match(key);
 if(cached)return cached.json();
 const trip=await busTimesJson('/api/trips/'+id+'/',900,signal);
 if(Object.hasOwn(busTimesOperators,trip.operator?.noc))
  await caches.default.put(key,Response.json(trip,{headers:{'Cache-Control':'public,max-age=900'}})).catch(()=>{});
 return trip;
}
async function busTimesPlanningCalls(req,url,env){
 if(req.method!=='GET')return new Response('Method not allowed',{status:405});
 if(!env.DESKTOP_LIMITER)return new Response('Planning lookup unavailable',{status:503});
 const {success}=await env.DESKTOP_LIMITER.limit({key:'planning-calls:'+(req.headers.get('CF-Connecting-IP')||'unknown')});
 if(!success)return new Response('Too many requests',{status:429});
 const refsParam=url.searchParams.get('trips')||'',pointsParam=url.searchParams.get('points')||'';
 if(refsParam.length>360||pointsParam.length>320)return Response.json({error:'Invalid planning lookup'},{status:400});
 const body={refs:refsParam.split(','),points:pointsParam.split(';').map(pair=>{
  const [lat,lng]=pair.split(',').map(Number);
  return {lat,lng};
 })};
 if(!body||!Array.isArray(body.refs)||body.refs.length>12||!Array.isArray(body.points)||body.points.length>12)
  return Response.json({error:'Invalid planning lookup'},{status:400});
 const refs=[...new Set(body.refs)];
 const matches=refs.map(ref=>typeof ref==='string'&&ref.match(/^fb-(\d{1,12})-(\d{8})$/));
 if(matches.some(m=>!m)||body.points.some(p=>!Number.isFinite(p?.lat)||!Number.isFinite(p?.lng)||p.lat<49||p.lat>61||p.lng< -9||p.lng>2))
  return Response.json({error:'Invalid planning lookup'},{status:400});
 const boards=body.points.map(()=>({Stops:{Stop:[]},Events:{Event:[]}}));
 const signal=AbortSignal.timeout(4300);
 const dayLimit=Date.now()+30*86400000;
 const read=async ([ref,id,day])=>{
  const midnight=emberTime(day,0);
  if(!Number.isFinite(midnight)||midnight<Date.now()-2*86400000||midnight>dayLimit)return;
  const trip=await busTimesTrip(url.origin,id,signal);
  const code=trip.operator?.noc,line=trip.service?.line_name;
  if(!Object.hasOwn(busTimesOperators,code)||!line)return;
  let previous=busTimesClock(trip.start)??0;
  const calls=(trip.times||[]).slice(0,200);
  for(const call of calls){
   const stop=call.stop,[lng,lat]=stop?.location||[];
   if(!Number.isFinite(lat+lng)||typeof stop?.atco_code!=='string')continue;
   let arrival=busTimesClock(call.aimed_arrival_time),departure=busTimesClock(call.aimed_departure_time);
   if(arrival!==null&&arrival<previous-43200)arrival+=86400;
   if(departure!==null&&departure<(arrival??previous)-43200)departure+=86400;
   previous=departure??arrival??previous;
   const canBoard=call.pick_up!==false&&departure!==null;
   const canAlight=call.set_down!==false&&(arrival!==null||departure!==null);
   if(!canBoard&&!canAlight)continue;
   const activity=canBoard?(canAlight?'pickUpAndSetDown':'pickUpOnly'):'setDownOnly';
   const event={StopLabel:stop.atco_code,
    ...(canBoard?{ScheduledDepartureTime:{...iso(midnight+departure*1000),StopActivity:activity}}:{}),
    ...(canAlight?{ScheduledArrivalTime:{...iso(midnight+(arrival??departure)*1000),StopActivity:activity}}:{}),
    Trip:{TripId:ref,Operator:busTimesOperators[code],Service:{ServiceId:'fb-'+code+'-'+line,ServiceNumber:line},
     DestinationBoard:trip.headsign??'',kmlUrl:'/api/journey/'+ref+'.kml'}};
   for(const [i,p] of body.points.entries()){
    const distance=distanceMeters(p.lat,p.lng,lat,lng)*1.25;
    if(distance>2000)continue;
    const board=boards[i];
    if(!board.Stops.Stop.some(s=>s.StopLabel===stop.atco_code))
     board.Stops.Stop.push({StopLabel:stop.atco_code,Name:stop.name,Geocode:{Latitude:lat,Longitude:lng},
      WalkLeg:{LegPath:{TotalDistance:Math.round(distance)}}});
    board.Events.Event.push(event);
   }
  }
 };
 for(let i=0;i<matches.length&&!signal.aborted;i+=3){
  const results=await Promise.allSettled(matches.slice(i,i+3).map(read));
  if(results.some(result=>result.status==='rejected'&&result.reason?.message==='Bus Times response 429'))break;
 }
 return Response.json({boards},{headers:{'Cache-Control':'no-store'}});
}

async function busTimesJourney(origin,path){
 const match=path.match(/^\/api\/journey\/fb-(\d{1,12})-(\d{8})(?:\.kml)?$/);
 if(!match)return new Response('Invalid trip',{status:400});
 const [,id,day]=match;
 const t=await busTimesTrip(origin,id,AbortSignal.timeout(4500));
 if(!Object.hasOwn(busTimesOperators,t.operator?.noc))return new Response('Journey unavailable',{status:404});
 const points=(t.times||[]).slice(0,200);
 const coordinate=p=>Array.isArray(p)&&Number.isFinite(p[0]+p[1])&&p[1]>=49&&p[1]<=61&&p[0]>=-9&&p[0]<=2;
 const start=busTimesClock(t.start);
 let previous=start??0;
 const calls=points.flatMap(s=>{
  const p=s.stop?.location;
  let time=busTimesClock(s.aimed_departure_time??s.aimed_arrival_time);
  if(!coordinate(p)||time===null)return [];
  if(time<previous-12*3600)time+=86400;
  previous=time;
  return ['<Placemark><name>'+escapeXml(s.stop.name||'Stop')+'</name><description>'+emberTime(day,time)+
   '</description><Point><coordinates>'+p.join(',')+'</coordinates></Point></Placemark>'];
 }).join('');
 const tracks=points.slice(1).map(s=>s.track);
 const shape=tracks.length&&tracks.every(track=>Array.isArray(track)&&track.length>=2&&track.every(coordinate))
  ? '<Placemark><LineString><coordinates>'+tracks.flat().map(p=>p.join(',')).join(' ')+'</coordinates></LineString></Placemark>':'';
 return new Response('<kml><Document>'+shape+calls+'</Document></kml>',{headers:{'Content-Type':'application/vnd.google-earth.kml+xml','Cache-Control':'public,max-age=180'}});
}

// Short links store only a bounded itinerary, never device/GO state. The Rust
// sharedJourney contract still validates and derives every displayed journey.
async function sharedLink(req,url,env){
 const reply=(data,status=200)=>Response.json(data,{status,headers:{'Cache-Control':'no-store','X-Content-Type-Options':'nosniff'}});
 const match=url.pathname.match(/^\/api\/shared-journeys(?:\/([0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}))?$/);
 if(!match)return reply({error:'Invalid journey link'},400);
 if(!['GET','POST'].includes(req.method)||req.method==='GET'&&!match[1]||req.method==='POST'&&match[1])return reply({error:'Method not allowed'},405);
 if(!env.SHARED_JOURNEYS)return reply({error:'Journey sharing is temporarily unavailable'},503);
 try{
  const now=Date.now();
  if(req.method==='GET'){
   const row=await env.SHARED_JOURNEYS.prepare('SELECT payload FROM shared_journeys WHERE id = ?1 AND expires > ?2').bind(match[1],now).first();
   return row?reply(JSON.parse(row.payload)):reply({error:'This journey link has expired or does not exist'},404);
  }
  if(req.headers.get('Origin')!==url.origin)return reply({error:'Invalid origin'},403);
  if(!env.DESKTOP_LIMITER)return reply({error:'Journey sharing is temporarily unavailable'},503);
  const {success}=await env.DESKTOP_LIMITER.limit({key:'share:'+ (req.headers.get('CF-Connecting-IP')||'unknown')});
  if(!success)return reply({error:'Please wait before sharing again'},429);
  if(!req.headers.get('Content-Type')?.startsWith('application/json'))return reply({error:'JSON required'},415);
  const reader=req.body?.getReader();if(!reader)return reply({error:'Missing itinerary'},400);
  const chunks=[];let size=0;
  while(true){const {done,value}=await reader.read();if(done)break;size+=value.byteLength;if(size>40000){await reader.cancel();return reply({error:'Journey too large'},413)}chunks.push(value)}
  const bytes=new Uint8Array(size);let offset=0;for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.length}
  let input;try{input=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(bytes))}catch{return reply({error:'Invalid itinerary'},400)}
  if(input?.v!==1||!Array.isArray(input.steps)||!input.steps.length||input.steps.length>25)return reply({error:'Invalid itinerary'},400);
  const point=p=>p&&Number.isFinite(p.lat)&&Number.isFinite(p.lng)&&p.lat>=49&&p.lat<=61&&p.lng>=-9&&p.lng<=2?{lat:p.lat,lng:p.lng,title:typeof p.title==='string'?p.title.slice(0,160):'Stop'}:null;
  const steps=[];let last=0;
  for(const step of input.steps){
   if(!step||!['walk','board','ride'].includes(step.mode)||!Number.isSafeInteger(step.at)||step.at<1577836800000||step.at>4102444800000||step.at<last||(last&&step.at-last>86400000)||!point(step.point))return reply({error:'Invalid itinerary'},400);
   const duration=step.duration??0;if(!Number.isSafeInteger(duration)||duration<0||duration>86400000)return reply({error:'Invalid itinerary'},400);
   last=step.at;
   const out={mode:step.mode,at:step.at,duration,point:point(step.point)};
   for(const key of ['title','action','line','operator','tripId','serviceId','destination','detail'])if(typeof step[key]==='string')out[key]=step[key].slice(0,key==='detail'?240:160);
   for(const key of ['walkOrigin','boardingPoint','arrivalPoint'])if(step[key]!=null){out[key]=point(step[key]);if(!out[key])return reply({error:'Invalid itinerary'},400)}
   if(step.routeRef!=null){if(typeof step.routeRef!=='string'||!/^[-_~.a-zA-Z0-9]{1,512}\.kml$/.test(step.routeRef)||step.routeRef.includes('..'))return reply({error:'Invalid route reference'},400);out.routeRef=step.routeRef}
   if(Number.isSafeInteger(step.arrivalAt)&&step.arrivalAt>=step.at&&step.arrivalAt-step.at<=86400000)out.arrivalAt=step.arrivalAt;
   steps.push(out);
  }
  if(last-steps[0].at>172800000)return reply({error:'Invalid itinerary'},400);
  const id=crypto.randomUUID(),expires=now+90*86400000;
  await env.SHARED_JOURNEYS.batch([
   env.SHARED_JOURNEYS.prepare('DELETE FROM shared_journeys WHERE id IN (SELECT id FROM shared_journeys WHERE expires <= ?1 LIMIT 100)').bind(now),
   env.SHARED_JOURNEYS.prepare('INSERT INTO shared_journeys (id, payload, expires) VALUES (?1, ?2, ?3)').bind(id,JSON.stringify({v:1,steps}),expires)
  ]);
  return reply({id,expires},201);
 }catch{return reply({error:'Journey sharing is temporarily unavailable'},503)}
}

export default {
 async fetch(req,env,ctx){
  const url=new URL(req.url), path=url.pathname;
  if(path.startsWith('/api/shared-journeys'))return sharedLink(req,url,env);
  if(path.startsWith('/api/desktop/'))return desktop(req,url,env);
  if(path==='/api/planning-calls')return busTimesPlanningCalls(req,url,env);
  if(req.method!=='GET')return new Response(null,{status:405});
  if(path==='/api/version')return Response.json({version},{headers:{'Cache-Control':'no-store'}});
  if(path==='/api/maps-sdk'){
   if(!env.GAPI)return new Response(null,{status:503});
   const sdk=new URL('https://maps.googleapis.com/maps/api/js');
   sdk.search=new URLSearchParams({key:env.GAPI,v:'quarterly',loading:'async',callback:'busmapReady',region:'GB',language:'en',auth_referrer_policy:'origin'});
   return new Response(null,{status:302,headers:{Location:sdk.href,'Cache-Control':'no-store','Referrer-Policy':'strict-origin-when-cross-origin'}});
  }
  if(Object.hasOwn(assets,path)){
   const [type,body,etag]=assets[path];
   const headers={'Content-Type':type,'Cache-Control':'no-cache','X-Content-Type-Options':'nosniff',...(etag?{ETag:etag}:{})};
   if(etag&&req.headers.get('If-None-Match')===etag)return new Response(null,{status:304,headers});
   const binary=()=>Uint8Array.from(atob(body),c=>c.charCodeAt(0));
   const payload=type==="application/wasm"?new Blob([binary()]).stream().pipeThrough(new DecompressionStream("gzip")):type==="image/png"||type==="image/x-icon"?binary():body;
   return new Response(payload,{headers});
  }
  if(path.startsWith('/api/journey/sc-'))return stagecoachJourney(path.split('/').pop()).catch(()=>new Response('Route unavailable',{status:502}));
  if(path.startsWith('/api/journey/fb-'))return busTimesJourney(url.origin,path).catch(()=>new Response('Route unavailable',{status:502}));
  if(path.startsWith('/api/journey/cl-'))return citylinkJourney(url.origin,path).catch(()=>new Response('Route unavailable',{status:502}));
  if(path.startsWith('/api/journey/hc-'))return highlandJourney(path.split('/').pop().replace(/\.kml$/,'')).catch(error=>{console.warn('Highland journey',error.message);return new Response('Route unavailable',{status:502})});
  if(/^\/api\/journey\/ember-[A-Za-z0-9_-]+-\d{8}$/.test(path))return emberJourney(path.split('/').pop());
  if(/^\/api\/journey\/[a-f0-9-]{36}$/.test(path)){
   const r=await fetch("https://tis-kml-stagecoach.s3.amazonaws.com/kml/"+path.split("/").pop()+".kml",{redirect:"manual",cf:{cacheTtl:3600}});
   return new Response(r.body,{status:r.status,headers:{"Content-Type":"text/plain;charset=utf-8","Cache-Control":"public,max-age=900","X-Content-Type-Options":"nosniff"}});
  }
  if(path==='/api/postcode'){
   const postal=(url.searchParams.get('q')||'').replaceAll(' ','').toUpperCase();
   if(!/^[A-Z]{1,2}[0-9][A-Z0-9]?[0-9][A-Z]{2}$/.test(postal))return Response.json(null,{status:400});
   const result=await fetch('https://api.postcodes.io/postcodes/'+postal,{signal:AbortSignal.timeout(6000)});
   if(!result.ok)return Response.json(null,{status:result.status});
   const {result:{postcode,latitude,longitude}}=await result.json();
   return Response.json({title:postcode,lat:latitude,lng:longitude});
  }
  if(!['/api/stops','/api/buses'].includes(path))return new Response('Missing',{status:404});
  const lat=Number(url.searchParams.get('lat')),lng=Number(url.searchParams.get('lng'));
  if(!url.searchParams.has('lng')||!(lat>=49&&lat<=61&&lng>=-9&&lng<=2))return new Response('Invalid location',{status:400});
  const stops=path==='/api/stops';
  const go=!stops&&url.searchParams.get('go')==='1';
  const at=stops&&url.searchParams.has('at')?Number(url.searchParams.get('at')):null;
  if(at!==null&&(!Number.isSafeInteger(at)||at<Date.now()-6*3600000||at>Date.now()+29*86400000))return Response.json({error:'Outside planning window'},{status:400});
  const maxWalk=stops&&url.searchParams.get('walk')==='2000'?2000:670;
  if(url.searchParams.has('walk')&&(!stops||at===null||!['670','2000'].includes(url.searchParams.get('walk'))))return Response.json({error:'Invalid walking range'},{status:400});
  const key=new Request(url.origin+path+'?lat='+lat.toFixed(at?5:3)+'&lng='+lng.toFixed(at?5:3)+(at?'&at='+at:'')+(go?'&go=1':'')+(maxWalk!==670?'&walk='+maxWalk:''));
  const cached=await caches.default.match(key);
  // Vehicle responses may be cached briefly at the edge, but the browser must poll the gateway.
  const clientResponse=r=>stops?r:new Response(r.body,{status:r.status,headers:{'Content-Type':'application/json','Cache-Control':'no-store'}});
  if(cached)return clientResponse(cached);
  const query={
   NearbyPlaces:{Place:[{Geocode:{Grid:{value:'WGS84'},Longitude:lng,Latitude:lat}}]},
   Restrictions:{SingleEventPerTrip:false},Walking:{MaxWalkDistance:maxWalk},
   Departure:{TargetDepartureTime:{value:new Date(at??(Date.now()-45*60000)).toISOString()},EarliestDepartureLeeway:'PT0M',LatestDepartureLeeway:'PT480M'},
   ResponseCharacteristics:{MaxLaterEvents:{value:300},StopCoordinates:true,GenerateKML:!at},RequestId:'bus-stop-query-stagecoach'
  };
  const ember=emberRealtime().catch(()=>null).then(live=>stops?emberStops(lat,lng,at,live,maxWalk):emberBuses(lat,lng,live)).catch(error=>{console.warn('Ember feed',error.message);return null});
  const highland=Promise.all([
   highlandServices(lat,lng,at,stops,maxWalk).catch(error=>{console.warn('Highland Council timetable',error.message);return null}),
   citylinkServices(url.origin,lat,lng,at,stops,maxWalk).catch(error=>{console.warn("Citylink tracker",error.message);return null}),
   busTimesServices(lat,lng,at,stops,maxWalk,go).catch(error=>{console.warn('Bus Times feed',error.message);return null})
  ]).then(results=>{
   const feeds=results.filter(Boolean);
   if(!feeds.length)return null;
   if(!stops)return {services:feeds.flatMap(f=>f.services)};
   const unique=new Map(feeds.flatMap(f=>f.Stops.Stop).map(s=>[s.StopLabel,s]));
   return {Stops:{Stop:[...unique.values()]},Events:{Event:feeds.flatMap(f=>f.Events.Event)}};
  });
  const stagecoachLocations=stops?stagecoachStops(lat,lng,maxWalk).catch(error=>{console.warn('Stagecoach stop index',error.message);return null}):Promise.resolve(null);
  try{
   const response=await fetch(stops?'https://api.stagecoachbus.com/tis/v3/stop-event-query':
    'https://api.stagecoach-technology.net/vehicle-tracking/v1/vehicles?client_version=UKBUS_APP&descriptive_fields=1&lat='+lat+'&lng='+lng+'&radius=20000',
    {signal:AbortSignal.timeout(10000),redirect:'manual',...(stops?{method:'POST',headers:{accept:'application/json','content-type':'application/json','x-sc-apikey':env.SC_KEY,'x-sc-securitymethod':'API',Referer:'https://www.stagecoachbus.com/'},body:JSON.stringify(query)}:{})});
   if(!response.ok)throw Error(response.status);
   const data=await response.json();
   const [extra,council,locations]=await Promise.all([ember,highland,stagecoachLocations]);
   if(extra){
    if(stops){
     const existing=data.Stops?.Stop||[],known=new Set(existing.map(s=>s.StopLabel));
     data.Stops={Stop:[...existing,...extra.Stops.Stop.filter(s=>!known.has(s.StopLabel))]};
     data.Events={Event:[...(data.Events?.Event||[]),...extra.Events.Event]};
     if(data.ResponseMessages)delete data.ResponseMessages;
    }else data.services=[...(data.services||[]),...extra.services];
   }
   if(council){
    if(stops){
     const existing=data.Stops?.Stop||[],known=new Set(existing.map(s=>s.StopLabel));
     data.Stops={Stop:[...existing,...council.Stops.Stop.filter(s=>!known.has(s.StopLabel))]};
     data.Events={Event:[...(data.Events?.Event||[]),...council.Events.Event]};
     if(data.ResponseMessages)delete data.ResponseMessages;
    }else data.services=[...(data.services||[]),...council.services];
   }
   if(locations){
    const existing=data.Stops?.Stop||[],known=new Set(existing.map(s=>s.StopLabel));
    data.Stops={Stop:[...existing,...locations.Stops.Stop.filter(s=>!known.has(s.StopLabel))]};
    if(data.ResponseMessages)delete data.ResponseMessages;
   }
   const result=Response.json(data,{headers:{'Cache-Control':'public, max-age='+(at?300:stops?25:go?3:10)}});
   ctx.waitUntil(caches.default.put(key,result.clone()));
   return clientResponse(result);
  }catch(e){
   const [extra,council,locations]=await Promise.all([ember,highland,stagecoachLocations]);
   const noStore={'Cache-Control':'no-store'};
   if(extra&&council){
    return Response.json(stops?{...extra,Stops:{Stop:[...(extra.Stops?.Stop||[]),...council.Stops.Stop,...(locations?.Stops?.Stop||[])]},Events:{Event:[...(extra.Events?.Event||[]),...council.Events.Event]}}:{services:[...(extra.services||[]),...council.services]},{headers:noStore});
   }
   if(council)return Response.json(stops?{...council,Stops:{Stop:[...council.Stops.Stop,...(locations?.Stops?.Stop||[])]}}:council,{headers:noStore});
   if(extra)return Response.json(stops?{...extra,Stops:{Stop:[...(extra.Stops?.Stop||[]),...(locations?.Stops?.Stop||[])]}}:extra,{headers:noStore});
   console.warn(path,e.message);return Response.json({error:'Feed unavailable',status:Number(e.message)||null},{status:502});
  }
 }
}
