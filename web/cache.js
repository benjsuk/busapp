// Coordinates can survive a reload. Departure boards and vehicle data stay in memory.
class MapCache {
 constructor(store,limit=3000){
  this.store=store;this.limit=limit;
  this.stops=new Map();this.buses=new Map();
  try{
   const saved=JSON.parse(store.getItem('stops-v1')||'[]');
   for(const [id,title,lat,lng] of saved.slice(-limit)){
    if(typeof id==='string'&&typeof title==='string'&&Number.isFinite(lat)&&Number.isFinite(lng))
     this.stops.set(id,{id,title,lat,lng,line:'',rows:[],departures:[],cached:true});
   }
  }catch{}
 }
 merge(k,pins,now,protectedIds=[],bearing=()=>null){
  const entries=this[k],bus=k==='buses';
  let coordinatesChanged=false;
  for(const p of entries.values()){
   if(bus){const t=Number(p.trip?.lastSeenAtTelemetrySource||p.trip?.updateTime);p.stale=!t||now-t>=30000;}
   else p.cached=true;
  }
  for(const p of pins){
   const old=entries.get(p.id);
   if(bus){
    const t=Number(p.trip.lastSeenAtTelemetrySource||p.trip.updateTime);
    const prev=old?.trip;
    if(t&&prev&&t<Number(prev.lastSeenAtTelemetrySource||prev.updateTime)){
     const stamp=Number(prev.lastSeenAtTelemetrySource||prev.updateTime);
     old.stale=!!stamp&&now-stamp>=30000;
     old.fetched=now;
     entries.delete(p.id);entries.set(p.id,old);
     continue;
    }
    const moving=prev&&prev.tripId===p.trip.tripId&&(old.lat!==p.lat||old.lng!==p.lng||prev.latitude!==p.trip.latitude||prev.longitude!==p.trip.longitude)?bearing(prev,p.trip):null;
    p.bearing=moving??p.bearing??old?.bearing;
    p.stale=!!t&&now-t>=30000;
   }else{
    p.cached=false;
    coordinatesChanged ||= !old||old.lat!==p.lat||old.lng!==p.lng||old.title!==p.title;
   }
   p.fetched=now;
   entries.delete(p.id);entries.set(p.id,p);
  }
  const cap=bus?750:this.limit;
  for(const [id,p] of entries){
   if(protectedIds.includes(id))continue;
   if(entries.size>cap||bus&&now-p.fetched>1800000){entries.delete(id);coordinatesChanged=true}
  }
  if(!bus){
   // Keep full departure data for the most recently queried boards only.
   let excess=entries.size-180;
   for(const [id,p] of entries){
    if(excess--<=0)break;
    if(!protectedIds.includes(id)&&p.cached){p.rows=[];p.departures=[]}
   }
   if(coordinatesChanged)try{
    this.store.setItem('stops-v1',JSON.stringify([...entries.values()].map(p=>[p.id,p.title,p.lat,p.lng])));
   }catch{}
  }
  return [...entries.values()];
 }
}
