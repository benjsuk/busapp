if('serviceWorker' in navigator)navigator.serviceWorker.register('/sw.js');
try{
 document.querySelector('#app').innerHTML=await (await fetch('/panel.html')).text();
 const {instance:{exports:w}}=await WebAssembly.instantiateStreaming(fetch('/bus.wasm'));
 const routes=new Map();let timetable;
 await mountMap(async(kind,lat,lng)=>{
  const journey=kind==='journey';
  let data;
  if(journey){
   if(!routes.has(lng)){
    if(routes.size>=12)routes.delete(routes.keys().next().value);
    const request=fetch('/api/journey/'+lng).then(r=>{
     if(!r.ok)throw Error();
     return r.text();
    }).catch(e=>{routes.delete(lng);throw e});
    routes.set(lng,request);
   }
   data={trip:lat,xml:await routes.get(lng),timetable};
  }else{
   const response=await fetch('/api/'+kind+'?lat='+lat.toFixed(4)+'&lng='+lng.toFixed(4),{cache:'no-store',signal:AbortSignal.timeout(12000)});
   if(!response.ok)throw Error();
   data=await response.json();
  }
  if(kind==='stops')timetable=data;
  return process(kind,data);
 },(from,to)=>process('bearing',{from,to}).bearing,process);
 function process(kind,data){
  const bytes=new TextEncoder().encode(JSON.stringify({kind,data}));
  const ptr=w.input(bytes.length);
  new Uint8Array(w.memory.buffer,ptr,bytes.length).set(bytes);
  const len=w.process();
  return JSON.parse(new TextDecoder().decode(new Uint8Array(w.memory.buffer,w.output(),len)));
 }

}catch(error){document.body.dataset.failure=error.name+" "+(error.stack?.match(/\w+\.js:\d+:\d+/g)||[]).join(",");document.querySelector('#app').textContent='Busmap could not start. Check your connection and reload.'}
