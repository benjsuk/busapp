import {assets} from './assets.mjs';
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
export default {
 async fetch(req,env,ctx){
  const url=new URL(req.url), path=url.pathname;
  if(path.startsWith('/api/desktop/'))return desktop(req,url,env);
  if(req.method!=='GET')return new Response(null,{status:405});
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
   const payload=type==="application/wasm"?new Blob([binary()]).stream().pipeThrough(new DecompressionStream("gzip")):type==="image/png"?binary():body;
   return new Response(payload,{headers});
  }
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
  const at=stops&&url.searchParams.has('at')?Number(url.searchParams.get('at')):null;
  if(at!==null&&(!Number.isSafeInteger(at)||at<Date.now()-6*3600000||at>Date.now()+29*86400000))return Response.json({error:'Outside planning window'},{status:400});
  const key=new Request(url.origin+path+'?lat='+lat.toFixed(at?5:3)+'&lng='+lng.toFixed(at?5:3)+(at?'&at='+at:''));
  const cached=await caches.default.match(key);
  // Vehicle responses may be cached briefly at the edge, but the browser must poll the gateway.
  const clientResponse=r=>stops?r:new Response(r.body,{status:r.status,headers:{'Content-Type':'application/json','Cache-Control':'no-store'}});
  if(cached)return clientResponse(cached);
  const query={
   NearbyPlaces:{Place:[{Geocode:{Grid:{value:'WGS84'},Longitude:lng,Latitude:lat}}]},
   Restrictions:{SingleEventPerTrip:false},Walking:{MaxWalkDistance:670},
   Departure:{TargetDepartureTime:{value:new Date(at??(Date.now()-45*60000)).toISOString()},EarliestDepartureLeeway:'PT0M',LatestDepartureLeeway:'PT480M'},
   ResponseCharacteristics:{MaxLaterEvents:{value:300},StopCoordinates:true,GenerateKML:!at},RequestId:'bus-stop-query-stagecoach'
  };
  try{
   const response=await fetch(stops?'https://api.stagecoachbus.com/tis/v3/stop-event-query':
    'https://api.stagecoach-technology.net/vehicle-tracking/v1/vehicles?client_version=UKBUS_APP&descriptive_fields=1&lat='+lat+'&lng='+lng+'&radius=20000',
    {signal:AbortSignal.timeout(10000),redirect:'manual',...(stops?{method:'POST',headers:{accept:'application/json','content-type':'application/json','x-sc-apikey':env.SC_KEY,'x-sc-securitymethod':'API',Referer:'https://www.stagecoachbus.com/'},body:JSON.stringify(query)}:{})});
   if(!response.ok)throw Error(response.status);
   const data=await response.json();
   const result=Response.json(data,{headers:{'Cache-Control':'public, max-age='+(at?300:stops?25:10)}});
   ctx.waitUntil(caches.default.put(key,result.clone()));
   return clientResponse(result);
  }catch(e){console.warn(path,e.message);return Response.json({error:'Feed unavailable',status:Number(e.message)||null},{status:502})}
 }
}
