import {assets} from './assets.mjs';
export default {
 async fetch(req,env,ctx){
  const url=new URL(req.url), path=url.pathname;
  if(req.method!=='GET')return new Response(null,{status:405});
  if(path==='/api/maps-sdk'){
   if(!env.GAPI)return new Response(null,{status:503});
   const sdk=new URL('https://maps.googleapis.com/maps/api/js');
   sdk.search=new URLSearchParams({key:env.GAPI,v:'quarterly',loading:'async',callback:'busmapReady',region:'GB',language:'en',auth_referrer_policy:'origin'});
   return new Response(null,{status:302,headers:{Location:sdk.href,'Cache-Control':'no-store','Referrer-Policy':'strict-origin-when-cross-origin'}});
  }
  if(Object.hasOwn(assets,path)){
   const [type,body]=assets[path];
   const binary=()=>Uint8Array.from(atob(body),c=>c.charCodeAt(0));
   const payload=type==="application/wasm"?new Blob([binary()]).stream().pipeThrough(new DecompressionStream("gzip")):type==="image/png"?binary():body;
   return new Response(payload,{headers:{'Content-Type':type,'Cache-Control':'no-cache','X-Content-Type-Options':'nosniff'}});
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
  const key=new Request(url.origin+path+'?lat='+lat.toFixed(3)+'&lng='+lng.toFixed(3)+(at?'&at='+at:''));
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
