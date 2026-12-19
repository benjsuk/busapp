if('serviceWorker' in navigator)navigator.serviceWorker.register('/sw.js');
try{
 const wasm=WebAssembly.instantiateStreaming(fetch('/bus.wasm'));
 document.querySelector('#app').innerHTML=await (await fetch('/panel.html')).text();
 const {instance:{exports:w}}=await wasm;
 const routes=new Map(),computed=new WeakMap(),encoder=new TextEncoder(),decoder=new TextDecoder();let timetable;
 await mountMap(async(kind,lat,lng)=>{
  const journey=kind==='journey';
  let data;
  if(journey){
   if(!routes.has(lng)){
    if(routes.size>=12)routes.delete(routes.keys().next().value);
    const request=fetch('/api/journey/'+lng,{signal:AbortSignal.timeout(12000)}).then(r=>{
     if(!r.ok)throw Error();
     return r.text();
    }).catch(e=>{routes.delete(lng);throw e});
    routes.set(lng,request);
   }
   const xml=await routes.get(lng);
   const memo=computed.get(lat);
   if(memo&&memo.key===lng&&memo.timetable===timetable)return structuredClone(memo.result);
   const result=process('journey',{trip:lat,xml,timetable});
   computed.set(lat,{key:lng,timetable,result});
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
