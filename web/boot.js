if('serviceWorker' in navigator)navigator.serviceWorker.register('/sw.js');
try{
 const wasm=WebAssembly.instantiateStreaming(fetch('/bus.wasm'));
 document.querySelector('#app').innerHTML=await (await fetch('/panel.html')).text();
 const {instance:{exports:w}}=await wasm;
 const routes=new Map(),computed=new WeakMap(),encoder=new TextEncoder(),decoder=new TextDecoder();let timetable;
 configureColours(line=>process("serviceColour",line),process("routePalette",null),line=>process("serviceForeground",line));
 await mountMap(async(kind,lat,lng)=>{
  const journey=kind==='journey';
  let data;
  if(journey){
   const scheduled=lng.startsWith('sc-')||lng.startsWith('hc-'),now=Date.now();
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
   if(!response.ok)throw Error();
   data=await response.json();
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

}catch(error){document.body.dataset.failure=error.name+" "+(error.stack?.match(/\w+\.js:\d+:\d+/g)||[]).join(",");document.querySelector('#app').textContent='Busmap could not start. Check your connection and reload.'}
