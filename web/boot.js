if(window.busmapNativeEdgeToEdge)document.documentElement.dataset.nativeEdgeToEdge='1';
// Demo is opt-in and never enters provider feeds or persisted vehicle caches.
const demoMode=new URLSearchParams(location.search).has('demo');
const demoKey='00000000-0000-4000-8000-000000000001';
const demoTrack=[[57.47911,-4.22268],[57.47922,-4.22424],[57.47883,-4.22528],[57.47813,-4.22575],[57.4773,-4.22529],[57.47658,-4.22458]];
const demoStarted=Date.now()-25000;
function demoState(){const now=Date.now(),elapsed=(now-demoStarted)%180000,index=Math.min(4,Math.floor(elapsed/36000)),fraction=elapsed/36000-index,a=demoTrack[index],b=demoTrack[index+1],start=now-elapsed;
 const calls=demoTrack.map((point,i)=>({name:['Falcon Square · Demo','Academy Street · Demo','Queensgate · Demo','Church Street · Demo','High Street · Demo','Inverness Castle · Demo'][i],point,scheduled:start+i*36000}));
 return {now,start,calls,lat:a[0]+(b[0]-a[0])*fraction,lng:a[1]+(b[1]-a[1])*fraction,index};}
function demoVehicle(){const d=demoState();return {vehicleId:'demo',tripId:'demo-running',serviceId:'demo',serviceNumber:'DEMO',operator:'Demo simulation',latitude:d.lat,longitude:d.lng,lastSeenAtTelemetrySource:d.now,finalStopName:'Inverness Castle · Demo',nextStopName:d.calls[d.index+1].name,aimedNextStopArrivalTime:d.calls[d.index+1].scheduled,aimedOriginStopDepartureTime:d.start,aimedFinalStopArrivalTime:d.start+180000,kmlUrl:demoKey+'.kml',demo:true,demoCalls:d.calls};}
function demoXml(){const d=demoState();return '<kml><Document><Placemark><LineString><coordinates>'+demoTrack.map(p=>p[1]+','+p[0]).join(' ')+'</coordinates></LineString></Placemark>'+d.calls.map(c=>'<Placemark><name>'+c.name+'</name><description>'+c.scheduled+'</description><Point><coordinates>'+c.point[1]+','+c.point[0]+'</coordinates></Point></Placemark>').join('')+'</Document></kml>';}
if('serviceWorker' in navigator)navigator.serviceWorker.register('/sw.js');
try{
 const wasm=WebAssembly.instantiateStreaming(fetch('/bus.wasm'));
 document.querySelector('#app').innerHTML=await (await fetch('/panel.html')).text();
 if(window.busmapNativeLanguage==='gd'&&window.webkit?.messageHandlers?.busmapTabs){
  try{
   const {translate}=await import('/gaelic.js');
   window.busmapTranslate=translate;
   document.documentElement.lang='gd';
   for(const node of document.querySelectorAll('#app button,.skip')){
    if(node.childElementCount===0)node.textContent=translate(node.textContent);
   }
   for(const node of document.querySelectorAll('#app [aria-label],#app [title],#app [placeholder]')){
    for(const attr of ['aria-label','title','placeholder'])if(node.hasAttribute(attr))node.setAttribute(attr,translate(node.getAttribute(attr)));
   }
   const status=document.querySelector('#status');
   status.textContent=translate(status.textContent);
  }catch(error){console.warn('Gàidhlig resources unavailable',error)}
 }
 const {instance:{exports:w}}=await wasm;
 const routes=new Map(),computed=new WeakMap(),encoder=new TextEncoder(),decoder=new TextDecoder();let timetable;
 configureColours(line=>process("serviceColour",line),process("routePalette",null),line=>process("serviceForeground",line));
 await mountMap(async(kind,lat,lng)=>{
  const journey=kind==='journey';
  let data;
  if(journey&&demoMode&&lng===demoKey)return process('journey',{trip:demoVehicle(),xml:demoXml()});
  if(journey){
   const scheduled=lng.startsWith('sc-')||lng.startsWith('hc-')||lng.startsWith('cl-')||lng.startsWith('fb-'),now=Date.now();
   let cached=routes.get(lng);
   if(!cached||cached.expires<=now){
    routes.delete(lng);
    if(routes.size>=12)routes.delete(routes.keys().next().value);
    const request=fetch('/api/journey/'+lng,{signal:AbortSignal.timeout(12000),cache:scheduled?'no-store':'default'}).then(r=>{
     if(!r.ok)throw Error();
     return r.text();
    }).catch(e=>{routes.delete(lng);throw e});
    cached={request,expires:scheduled?now+90000:Infinity};routes.set(lng,cached);
   }
   const xml=await cached.request;
   const memo=computed.get(lat);
   if(memo&&memo.key===lng&&memo.xml===xml&&memo.timetable===timetable)return structuredClone(memo.result);
   const result=process('journey',{trip:lat,xml,timetable});
   if(scheduled&&!result.line?.length)routes.delete(lng);
   computed.set(lat,{key:lng,xml,timetable,result});
   return structuredClone(result);
  }else{
   const response=await fetch('/api/'+kind+'?lat='+lat.toFixed(4)+'&lng='+lng.toFixed(4),{cache:'no-store',signal:AbortSignal.timeout(12000)});
   if(!response.ok&&!demoMode)throw Error();
   data=response.ok?await response.json():{};
   if(demoMode&&kind==='buses')data.services=[...(data.services||[]),demoVehicle()];
  }
  if(kind==='stops')timetable=data;
  return process(kind,data);
 },(from,to)=>process('bearing',{from,to}).bearing,process);
 function process(kind,data){
  const bytes=encoder.encode(JSON.stringify({kind,data}));
  const ptr=w.input(bytes.length);
  new Uint8Array(w.memory.buffer,ptr,bytes.length).set(bytes);
  const len=w.process();
  return JSON.parse(decoder.decode(new Uint8Array(w.memory.buffer,w.output(),len)));
 }

}catch(error){document.body.dataset.failure=error.name+" "+(error.stack?.match(/\w+\.js:\d+:\d+/g)||[]).join(",");document.querySelector('#app').textContent=uiText('Busmap could not start. Check your connection and reload.')}
