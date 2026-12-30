window.mountMap = async (load,bearing,process) => {
 const $=s=>document.querySelector(s);
 const {map,api:L}=await createWebMap();
 mapGestures(map);
 const group=L.layerGroup().addTo(map);
 let storage;try{storage=window.localStorage}catch{}
 const cache=new MapCache(storage),markers=new Map(),motion=new WeakMap();
 const reducedMotion=matchMedia('(prefers-reduced-motion: reduce)');
 function moveMarker(marker,p,bus){
  const target=motion.get(marker),from=marker.getLatLng();
  if(target?.lat===p.lat&&target?.lng===p.lng)return;
  if(target?.frame)cancelAnimationFrame(target.frame);
  const next={lat:p.lat,lng:p.lng,frame:0};motion.set(marker,next);
  if(from.lat===p.lat&&from.lng===p.lng)return;
  const metres=L.latLng(from.lat,from.lng).distanceTo([p.lat,p.lng]);
  if(!bus||p.stale||document.hidden||reducedMotion.matches||metres>600){marker.setLatLng([p.lat,p.lng]);return}
  const start=performance.now();
  function frame(now){
   if(motion.get(marker)!==next||!marker.getElement()?.isConnected)return;
   const t=Math.min(1,(now-start)/380),e=t*(2-t);
   marker.setLatLng([from.lat+(p.lat-from.lat)*e,from.lng+(p.lng-from.lng)*e]);
   if(t<1)next.frame=requestAnimationFrame(frame);else next.frame=0;
  }
  next.frame=requestAnimationFrame(frame);
 }
 function direction(m,angle){
  const node=m?.getElement();if(!node)return;
  let pointer=node.querySelector('.pointer');
  if(!Number.isFinite(angle)){pointer?.remove();return}
  if(!pointer){pointer=document.createElement('i');pointer.className='pointer';node.append(pointer)}
  const theta=angle*Math.PI/180;
  // Google can return the marker element before attaching it to the map.
  // Anchor in full-size marker coordinates and let CSS scale both together.
  const width=parseFloat(node.style.getPropertyValue('--marker-width'))||parseFloat(node.style.width)||48;
  const edge=Math.min(width/2/Math.abs(Math.sin(theta)),31/2/Math.abs(Math.cos(theta)));
  if(pointer.dataset.angle===String(angle)&&pointer.style.getPropertyValue('--edge')===edge+'px'&&pointer.style.color===node.style.backgroundColor)return;
  pointer.dataset.angle=String(angle);
  pointer.style.setProperty('--edge',edge+'px');
  pointer.style.transform='rotate('+angle+'deg)';
  pointer.style.color=node.style.backgroundColor;
 }
 async function refreshBoard(stop){
  try{
   const data=await load('stops',stop.lat,stop.lng);
   const updated=data.pins.find(p=>p.id===stop.id);
   if(selected!==stop.id||!updated)return;
   Object.assign(stop,updated,{cached:false,fetched:Date.now()});render();
  }catch{}
 }
 const kinds=['stops','buses'],models={},seq={stops:0,buses:0},pending={},inFlight={};
 for(const [id,name] of [['buses','bus'],['stops','stop']])$('#'+id).prepend(icon(name));
 $('#locate').replaceChildren(icon('location'));$('#close').replaceChildren(icon('close'));
 const back=document.createElement('button');back.id='back';back.append(icon('back'));back.setAttribute('aria-label',uiText('Back to departures'));$('#grip').after(back);
 const sheet=setupSheet();
 $('#nearby').prepend(icon('list'));
 let lastLocation;
 let request=0,selected,timeout,locationDot,origin,departure,focus=true;
 models.stops={pins:[...cache.stops.values()],message:'Loading stops'};
 const route=L.layerGroup().addTo(map),patterns=new Map();
 const itineraryLayer=L.layerGroup().addTo(map),itineraryColours=[];let itineraryRequest,itineraryServices=null;
 const itineraryStatus=document.createElement("div");itineraryStatus.className="itineraryMap";itineraryStatus.hidden=true;
 const itineraryText=document.createElement("span"),itineraryClose=document.createElement("button");itineraryClose.textContent=uiText("Close");itineraryClose.type="button";
 itineraryStatus.append(itineraryText,itineraryClose);$("#panel").append(itineraryStatus);
 function clearItinerary(){itineraryRequest?.abort();itineraryRequest=null;itineraryServices=null;itineraryColours.length=0;itineraryLayer.clearLayers();itineraryStatus.hidden=true;}
 itineraryClose.onclick=()=>{clearItinerary();render()};
 let revision=0,routeId,liveAgeTimer;
 function age(p){
  const stamp=Number(p.trip?.lastSeenAtTelemetrySource||p.trip?.updateTime);
  if(!Number.isFinite(stamp)||stamp<=0)return '';
  return ' · '+Math.max(0,Math.floor((Date.now()-stamp)/1000))+'s ago';
 }
 const element=(tag,cls,txt)=>{const el=document.createElement(tag);el.className=cls;el.textContent=uiText(txt);return el};
 const badge=(line,operator)=>{const el=element('span','badge',line);el.classList.toggle('council',operator==='Highland Council');styleServiceBadge(el,line,operator);return el};
 function match(d){
  return models.buses?.pins.find(p=>!p.stale&&d.tripId&&d.serviceId&&p.trip.tripId===d.tripId&&p.trip.serviceId===d.serviceId);
 }
 function selectPin(id){
  clearItinerary();selected=id;origin=null;departure=null;focus=true;render();
  const stop=cache.stops.get(id);
  if(stop?.cached)refreshBoard(stop);
 }
 function selectMapTarget(id,event){
  appActions.dismissCluster();
  const items=[];
  for(const [key,marker] of markers){
   const node=marker.getElement();if(!node?.isConnected)continue;
   const r=node.getBoundingClientRect();
   if(!r.width||!r.height)continue;
   items.push({id:key,x:r.x+r.width/2,y:r.y+r.height/2,w:r.width,h:r.height,shape:node.classList.contains('stop')?'circle':'rect'});
  }
  // Expanded invisible touch areas make tapping easier. If they intersect,
  // choose the closest visible artwork, then check only visible overlaps.
  if(matchMedia('(pointer: coarse)').matches&&Number.isFinite(event?.clientX)){
   const distance=p=>{
    const dx=Math.abs(event.clientX-p.x),dy=Math.abs(event.clientY-p.y);
    return p.shape==='circle'?Math.max(0,Math.hypot(dx,dy)-p.w/2):Math.hypot(Math.max(0,dx-p.w/2),Math.max(0,dy-p.h/2));
   };
   const current=items.find(p=>p.id===id);
   if(current&&distance(current)>0){
    const nearest=items.filter(p=>distance(p)<=10).sort((a,b)=>distance(a)-distance(b)||Math.hypot(event.clientX-a.x,event.clientY-a.y)-Math.hypot(event.clientX-b.x,event.clientY-b.y))[0];
    if(nearest)id=nearest.id;
   }
  }
  const ids=process('screenCluster',{selected:id,items});
  const pins=ids.map(key=>cache.stops.get(key)||cache.buses.get(key)).filter(Boolean);
  if(pins.length>1)appActions.cluster(pins,p=>selectPin(p.id));else selectPin(id);
 }
 function selectDeparture(d,p){
  clearItinerary();departure=d;origin=p;focus=true;
  $('#filters input').value='';$('#buses').setAttribute('aria-pressed',true);
  const bus=match(d);selected=bus?.id;
  render();
  if(bus)map.panTo([bus.lat,bus.lng],{animate:false});
 }
 back.onclick=()=>{
  const p=origin;selected=p.id;departure=null;origin=null;focus=true;
  map.panTo([p.lat,p.lng],{animate:false});render();
 };
 // Keep the row being read anchored even when earlier departures expire.
 function reconcile(parent,fresh){
  const viewport=$('#rows'),y=viewport.getBoundingClientRect().top;
  const old=new Map();
  for(const node of [...parent.children]){
   const key=node.dataset.key;
   if(old.has(key))node.remove();else old.set(key,node);
  }
  const anchor=[...old.values()].find(n=>n.getBoundingClientRect().bottom>y);
  const before=anchor?.getBoundingClientRect().top;
  if(!parent.childElementCount)parent.textContent='';
  for(const [i,row] of [...fresh.children].entries()){
   const key=row.dataset.key||'aux-'+i;
   row.dataset.key=key;
   const current=old.get(key);
   const keep=current?.outerHTML===row.outerHTML;
   const node=keep?current:row;
   if(keep)node.onclick=row.onclick;
   const refocus=current===document.activeElement;
   if(current&&!keep)current.replaceWith(row);
   if(parent.children[i]!==node)parent.insertBefore(node,parent.children[i]||null);
   if(refocus&&!keep)node.focus({preventScroll:true});
   old.delete(key);
  }
  for(const n of old.values())n.remove();
  if(!focus&&anchor&&viewport.scrollTop>0){
   const moved=[...parent.children].find(n=>n.dataset.key===anchor.dataset.key);
   if(moved)viewport.scrollTop+=moved.getBoundingClientRect().top-before;
  }
 }
 let strokes=[],dots=[],geometry='',lastSplit=-1,lastStyle='';
 function resetPath(){
  route.clearLayers();strokes=[];dots=[];geometry='';lastSplit=-1;lastStyle='';
 }
 function trace(line,split,ink,dashed){
  const shape=JSON.stringify(line);
  if(!strokes.length){
   strokes=['#98a6b5',routePalette.outline,ink].map((color,i)=>L.polyline([],{color,weight:i===1?8:5,opacity:.92,interactive:false}).addTo(route));
  }
  const style=ink+'/'+dashed;
  if(shape===geometry&&lastSplit===split&&style===lastStyle)return;
  geometry=shape;lastSplit=split;lastStyle=style;
  strokes[0].setLatLngs(split?line.slice(0,split+1):[]);
  strokes[1].setLatLngs(ink===routePalette.local?line.slice(split):[]);
  strokes[2].setStyle({color:ink,dashArray:dashed?'6 7':null}).setLatLngs(line.slice(split));
 }
 function board(p,board){
  if(p.cached){
   board.append(element('small','summary',p.departures?.length?'Saved times · checking for updates':'Checking departures…'));
   if(!p.departures?.length)return;
  }
  const vehicles=(models.buses?.pins||[]).filter(b=>!b.stale).map(b=>b.trip);
  const {departures}=process('board',{id:p.id,departures:p.departures,vehicles,now:Date.now()});
  if(!departures.length){board.append(element('small','summary','No upcoming departures'));return}
  for(const d of departures){
   const live=match(d),row=element('button','departure','');
   const body=element('span','destination',d.destination||'Bus service');
   const status=element('small',live&&!live.stale?'tracked':'',live?busLocationLabel(live):'Scheduled');
   if(d.status){status.textContent=uiText(d.status+' · scheduled '+d.time.split(' ')[0]);status.className='overdue'}
   if(d.operator==='Ember')status.textContent='Ember · '+status.textContent;
   status.prepend(icon(live?'bus':'route'));body.append(status);
   row.append(badge(d.line||'–',d.operator),body,element('strong',d.status?'overdue':d.time.includes('scheduled')?'scheduled':'confirmed',d.status?(d.status==='At stop'?'Here':d.status==='Due'?'Due':'Late'):d.time.split(' ')[0]),icon('arrow'));
   row.dataset.key=[d.serviceId,d.tripId,d.scheduled].join('/');
   row.onclick=()=>selectDeparture(d,p);
   board.append(row);
  }
 }
 async function draw(p,version){
  const info=element('section','timeline','');
  const planned=!!p.planned;
  const key=p.trip?.kmlUrl?.match(/([a-f0-9-]{36}|ember-[A-Za-z0-9_-]+-\d{8}|sc-[A-Za-z0-9_~.-]+|hc-[a-f0-9]{12}-\d{8}-\d{1,6}|cl-\d{1,10}-\d{13}|fb-\d{1,12}-\d{8})[.]kml/)?.[1];
  let j;
  if(key)try{j=await load('journey',p.trip,key)}catch{}
  if(planned&&!j?.line?.length&&p.trip?.fallbackKml){
   const fallback=p.trip.fallbackKml.match(/([a-f0-9-]{36})[.]kml/)?.[1];
   if(fallback)try{j=await load('journey',p.trip,fallback)}catch{}
  }
  // A stop selection carries an exact timetable reference independently of
  // vehicle telemetry. Keep that route usable when the live KML is absent.
  if((!j?.rows?.length||!j?.line?.length)&&departure?.routeRef){
   const fallback=departure.routeRef.match(/(sc-[A-Za-z0-9_~.-]+|hc-[a-f0-9]{12}-\d{8}-\d{1,6}|cl-\d{1,10}-\d{13}|fb-\d{1,12}-\d{8}|ember-[A-Za-z0-9_-]+-\d{8})[.]kml/)?.[1];
   if(fallback&&fallback!==key)try{j=await load('journey',p.trip||{},fallback)}catch{}
  }
  if(version!==revision)return;
  if(!planned&&Array.isArray(j?.snapped)){p.lat=j.snapped[0];p.lng=j.snapped[1];const m=markers.get(p.id);if(m){const move=motion.get(m);if(move?.frame)cancelAnimationFrame(move.frame);motion.delete(m);m.setLatLng(j.snapped);}}
  if(!planned&&Number.isFinite(j?.bearing)){p.routeBearing=j.bearing;direction(markers.get(p.id),j.bearing)}
  const atOrigin=r=>origin?L.latLng(origin.lat,origin.lng).distanceTo(r.point):Infinity;
  if(planned){
   j=process('scheduledJourney',{calls:departure.calls,origin:[origin.lat,origin.lng],route:j,scheduled:departure.scheduled});
   info.textContent=uiText(j.summary);
  }
  const timeline=$('#rows .timeline');
  if(!timeline)return;
  if(!j?.rows?.length){
   timeline.classList.remove('loading');
   if(!timeline.childElementCount)timeline.textContent=uiText('Full route unavailable');
   return;
  }
  if(info.textContent){const summary=element('small','summary',info.textContent);summary.dataset.key="route-summary";info.replaceChildren(summary)}
  if(!planned&&j.delaySummary&&p.rows?.[0]!==j.delaySummary){p.rows??=[];p.rows[0]=j.delaySummary;}
  p.guideRoute=j;
  const line=j.line;
  let split=0,best=Infinity,target=j.next??0,nearest=70;
  const operator=p.trip?.operator||departure?.operator,ink=routeInk(p.line,operator);
  if(!planned&&Number.isInteger(j.progress))split=j.progress;
  else if(!planned){
   const pos=L.latLng(p.lat,p.lng);
   line.forEach((point,i)=>{const d=pos.distanceTo(point);if(d<best){best=d;split=i}});
  }
  j.rows.forEach((r,i)=>{const d=atOrigin(r);if(d<nearest){nearest=d;target=i}});
  trace(line,split,ink,false);
  while(dots.length>j.rows.length)route.removeLayer(dots.pop());
  let focusRow;
  j.rows.forEach((r,i)=>{
   const past=!planned&&i<j.next,here=i===target;
   const dot=dots[i]??=L.circleMarker(r.point,{fillColor:'#fff',fillOpacity:1,weight:2}).addTo(route);
   if(!dot.getLatLng().equals(r.point))dot.setLatLng(r.point);
   dot.setRadius(here?7:4).setStyle({color:past?'#798795':ink});
   const tip=element('span','',r.name+' · '+r.time);
   if(dot.getTooltip())dot.setTooltipContent(tip);else dot.bindTooltip(tip);
   const item=element('button','call '+(past?'past ':'')+(here?'next':''),'');
   item.dataset.key="call-"+i;
   item.style.setProperty('--ink',ink);item.style.setProperty('--ink-text',personalPalette[operatorBrand(operator)]?'var(--ui-text,#172c42)':ink===routePalette.local?routePalette.outline:ink);
   const tag=here&&nearest<70?'Selected stop':i===j.next?'Next stop':i===j.due?'Due here now':past?'Passed':'';
   const text=element('span','',r.name);
   if(tag)text.prepend(element('small','',tag));
   const rawTime=r.time,compact=!rawTime.includes(' interpolated')&&!rawTime.includes(' scheduled')&&!rawTime.includes('est.');
   let time=rawTime.replace(' interpolated','').replace(' scheduled','').replace(' · delay unknown','');
   if(here&&nearest<70&&departure&&(!time||time.startsWith('~')))time=departure.time.split(' ')[0]+(time.includes(' · ')?time.slice(time.indexOf(' · ')):'');
   const parts=time.split(' · ');
   const clockText=compact?(parts[0]||''):(parts[1]?.replace('est. ','~')||parts[0]||''),statusText=compact?parts[1]:parts[2];
   const clock=element('span','when',clockText);
   if(clockText.startsWith('~'))clock.setAttribute('aria-label',uiText('Estimated arrival '+clockText.slice(1)));
   if(statusText)clock.append(element('small','',statusText));
   item.append(text,clock);item.title=r.time;
   item.onclick=()=>{sheet.collapse();map.panTo(r.point)};info.append(item);
   if(here)focusRow=item;
  });
  const rows=$('#rows');
  timeline.classList.remove('loading');
  reconcile(timeline,info);
  focusRow=timeline.querySelector('.next');
  if(focus&&focusRow){
   rows.scrollTop+=focusRow.getBoundingClientRect().top-rows.getBoundingClientRect().top-46;
   focus=false;
  }
 }
 let goBusId=null, goFocus=null, goManualUntil=0, goFollowTimer=0, goLines=[], goWalkLines=[], goWalkFitted=false;
 function fitLines(lines){
  const pts=lines.flat();
  if(!pts.length)return;
  const lats=pts.map(p=>p[0]),lngs=pts.map(p=>p[1]);
  const span=Math.max(.001,Math.max(...lats)-Math.min(...lats),(Math.max(...lngs)-Math.min(...lngs))*.62);
  const size=Math.min(map.getContainer().clientWidth,map.getContainer().clientHeight);
  const zoom=Math.max(5,Math.min(17,Math.floor(Math.log2(360/span)+Math.log2(size/256)-2)));
  map.setView([(Math.min(...lats)+Math.max(...lats))/2,(Math.min(...lngs)+Math.max(...lngs))/2],zoom);
 }
 function snapPoint(lat,lng,lines){
  const cos=Math.cos(lat*Math.PI/180);
  let best=null,bestError=Infinity;
  for(const line of lines){
   for(let i=0;i<line.length-1;i++){
    const [a0,a1]=line[i],[b0,b1]=line[i+1];
    const x=(b1-a1)*cos*111195,y=(b0-a0)*111195,length=Math.hypot(x,y);
    if(length<0.1)continue;
    const px=(lng-a1)*cos*111195,py=(lat-a0)*111195;
    const f=Math.max(0,Math.min(1,(px*x+py*y)/(length*length)));
    const error=Math.hypot(px-f*x,py-f*y);
    if(error<bestError){bestError=error;best=[a0+f*(b0-a0),a1+f*(b1-a1)];}
   }
  }
  return bestError<50?best:null;
 }
 document.addEventListener('sharedvehicles',({detail:pins})=>{
  if(!document.body.classList.contains('shared-active'))return;
  models.buses={message:'Tracking the shared journey',pins:cache.merge('buses',pins,Date.now(),[],bearing)};render();
 });
 let sharedDot,sharedPoint;
 document.addEventListener('sharedposition',({detail:p})=>{
  if(!p){sharedDot?.remove();sharedDot=null;sharedPoint=null;if(!document.body.classList.contains('shared-active'))kinds.forEach(update);return}
  if(sharedPoint?.label===p.label&&sharedPoint.point[0]===p.point[0]&&sharedPoint.point[1]===p.point[1])return;
  sharedPoint=p;
  if(!sharedDot){sharedDot=L.circleMarker(p.point,{radius:10,color:'#fff',weight:3,fillColor:'#1456ac',fillOpacity:1,dashArray:'3 2'}).addTo(map);sharedDot.bindTooltip(p.label)}
  else{sharedDot.setLatLng(p.point);sharedDot.setTooltipContent(p.label)}
 });
 let followedBus=null;
 document.addEventListener('followbus',e=>{followedBus=e.detail});
 document.addEventListener('gofocus',e=>{
  const p=e.detail, id=p?.id??null;
  if(p?.pin){
   const old=cache.buses.get(id),pin=p.pin;
   if(!old||old.lat!==pin.lat||old.lng!==pin.lng||old.trip?.lastSeenAtTelemetrySource!==pin.trip?.lastSeenAtTelemetrySource){
    const pins=cache.merge('buses',[pin],Date.now(),[selected,id],bearing);
    models.buses={message:models.buses?.message||'Tracking your bus',pins};
    render();
   }
  }
  if(id!==goBusId){
   goBusId=id;goFocus=null;goWalkFitted=false;
   render();
  }
  if(!p){goManualUntil=0;return}
  if(p.riding!==true&&p.waiting!==true){
   goManualUntil=0;goFocus=null;clearTimeout(goFollowTimer);
   if(!goWalkFitted&&goWalkLines.length){fitLines(goWalkLines);goWalkFitted=true;}
   return;
  }
  if(Number.isFinite(p.lat)&&Number.isFinite(p.lng)){
   const snapped=p.riding&&goLines.length?snapPoint(p.lat,p.lng,goLines):null;
   const pos=snapped||[p.lat,p.lng];
   const first=!goFocus;
   const moved=first||L.latLng(goFocus[0],goFocus[1]).distanceTo(pos)>8;
   if(moved)goFocus=pos;
   if(Date.now()>goManualUntil){
    if(first)map.setView(pos,15);
    else if(moved)map.panTo(pos,{animate:true,duration:.45});
   }
  }
 });
 document.addEventListener('goposition',e=>{
  const p=e.detail;if(!Number.isFinite(p?.lat)||!Number.isFinite(p?.lng))return;
  lastLocation={lat:p.lat,lng:p.lng};
  if(locationDot)locationDot.setLatLng([p.lat,p.lng]);
  else locationDot=L.circleMarker([p.lat,p.lng],{radius:7,color:'white',fillColor:'#2785ff',fillOpacity:1,interactive:false}).addTo(map);
 });
 map.on('dragstart zoomstart',()=>{goManualUntil=Date.now()+6000;clearTimeout(goFollowTimer);});
 map.on('dragend zoomend',()=>{clearTimeout(goFollowTimer);goFollowTimer=setTimeout(()=>{if(!goFocus)return;goManualUntil=0;map.panTo(goFocus,{animate:true,duration:.6});},1500);});

 function render(){
  clearTimeout(liveAgeTimer);
  revision++;const visible=new Set(),bounds=map.visibleBounds?.();
  const search=$('#filters input').value.trim().toLowerCase();
  const centre=map.getCenter(),stopLimit=new Set((models.stops?.pins||[])
   .filter(p=>(!bounds||bounds.contains([p.lat,p.lng]))&&(!search||[p.title,...p.rows].join(' ').toLowerCase().includes(search)))
   .sort((a,b)=>Number(b.id===selected)-Number(a.id===selected)||L.latLng(centre.lat,centre.lng).distanceTo([a.lat,a.lng])-L.latLng(centre.lat,centre.lng).distanceTo([b.lat,b.lng])||a.id.localeCompare(b.id)).slice(0,140).map(p=>p.id));
  const status=kinds.map(k=>uiText(models[k]?.message||'Loading '+k)).join('  ·  ');
  if($('#status').textContent!==status)$('#status').textContent=status;
  $('#status').dataset.state=kinds.some(k=>!models[k])?'loading':kinds.some(k=>models[k]?.message?.includes('unavailable'))?'offline':'live';
  if(departure)selected=match(departure)?.id;
  const routeFocused=!!departure||!!itineraryRequest||cache.buses.has(selected);
  const mapHost=map.getContainer(),zoom=map.getZoom();
  const scale=Math.max(.62,Math.min(1,1-(14-zoom)*.075));
  const zoomScale=String(Math.round(scale*100)/100);
  if(mapHost.style.getPropertyValue('--map-bus-scale')!==zoomScale)mapHost.style.setProperty('--map-bus-scale',zoomScale);
  const mobile=mapHost.clientWidth<=600,busLimit=mobile?50:80;
  const busBounds=map.visibleBounds?.(0);
  const pinned=p=>p.id===goBusId||p.id===selected||p.id===followedBus;
  const matchesSearch=p=>!search||[p.line,p.title,...p.rows].join(' ').toLowerCase().includes(search);
  const showingBuses=$('#buses').getAttribute('aria-pressed')!=='false';
  const goFocused=document.body.classList.contains('go-active')&&goBusId;
  const buses=(models.buses?.pins||[]).filter(p=>{
   if(goFocused&&p.id!==goBusId)return false;
   if(p.id===goBusId)return true;
   if(itineraryServices&&!itineraryServices.some(service=>
    service.line===String(p.line||'').toLowerCase()&&
    (!service.operator||service.operator===String(p.trip?.operator||'').toLowerCase())&&
    (!service.tripId||service.tripId===p.trip?.tripId&&
     (!service.serviceId||service.serviceId===p.trip?.serviceId)&&
     Number(p.trip?.lastSeenAtTelemetrySource)>=service.after&&Number(p.trip?.lastSeenAtTelemetrySource)<=service.before)))return false;
   if(pinned(p))return true;
   return showingBuses&&(!p.stale||preferences.stale)&&(!busBounds||busBounds.contains([p.lat,p.lng]))&&matchesSearch(p);
  });
  if(buses.length>busLimit){
   const lngScale=Math.cos(centre.lat*Math.PI/180);
   const distance=p=>(p.lat-centre.lat)**2+((p.lng-centre.lng)*lngScale)**2;
   buses.sort((a,b)=>Number(pinned(b))-Number(pinned(a))||Number(!!a.stale)-Number(!!b.stale)||
    distance(a)-distance(b)||a.id.localeCompare(b.id));
   buses.length=busLimit;
  }
  let active;
  for(const k of kinds){
   const bus=k==='buses',enabled=$('#'+k).getAttribute('aria-pressed')!=='false';
   for(const p of bus?buses:models[k]?.pins||[]){
    const chosen=p.id===selected,guiding=bus&&p.id===goBusId;
    if(!bus&&(routeFocused||!stopLimit.has(p.id)||!chosen&&(!enabled||!matchesSearch(p))))continue;
    if(chosen)active=p;
    visible.add(p.id);
    const snapPos=(bus&&p.id===goBusId&&goLines.length)?snapPoint(p.lat,p.lng,goLines):null;
    const q=snapPos?{...p,lat:snapPos[0],lng:snapPos[1]}:p;
    let m=markers.get(p.id);
    if(!m){
     const el=document.createElement('span');
     if(bus){el.textContent=p.line||'Bus';el.prepend(icon('bus'))}
     const marker=L.divIcon({html:el,className:bus?'bus':'stop',iconSize:bus?[Math.max(48,27+p.line.length*9),31]:[19,19]});
     m=L.marker([q.lat,q.lng],{icon:marker,title:p.line+' '+p.title}).addTo(group);
     const id=p.id;
     m.on('click',e=>{
      selectMapTarget(id,e);
     });
     markers.set(id,m);
    }
    moveMarker(m,q,bus);if(followedBus===p.id)map.panTo([p.lat,p.lng],{animate:false});
    const node=m.getElement();
    node.classList.toggle('go-bus', guiding);
    node.classList.toggle('map-bus-small',bus&&zoomScale!=='1'&&!pinned(p));
    if(bus&&!node.style.getPropertyValue('--marker-width'))node.style.setProperty('--marker-width',Math.max(48,27+p.line.length*9)+'px');
    const signature=JSON.stringify([p.id===goBusId,chosen,p.line,p.title,p.stale,p.estimated,p.trip?.positionEstimateSource,p.trip?.operator,bus&&!pinned(p)?zoomScale:null,p.routeBearing??p.bearing]);
    if(node.dataset.signature===signature)continue;
    node.dataset.signature=signature;
    m.setZIndexOffset(p.id===goBusId?9000:chosen?5000:bus?500:0);
    node.classList.toggle('chosen',chosen);
    node.classList.toggle('estimated',!!p.estimated);
    node.tabIndex=-1;
    node.setAttribute('aria-label',uiText((bus?'Bus '+p.line+' to ':'Stop ')+p.title+(bus?', '+busLocationLabel(p):'')));
    if(!node.hasAttribute('aria-pressed')||node.ariaPressed!==String(chosen))node.setAttribute('aria-pressed',String(chosen));
    if(bus){
     if(p.stale){node.style.background=routePalette.stale;node.style.color='#fff';}
     else styleServiceBadge(node,p.line,p.trip?.operator);
     node.classList.toggle('stale',!!p.stale);
     node.title=(p.trip?.operator?p.trip.operator+' ':'')+p.line+' '+p.title+' · '+busLocationLabel(p);
     direction(m,p.routeBearing??p.bearing);
    }
   }
  }
  for(const [id,m] of markers)if(!visible.has(id)){const move=motion.get(m);if(move?.frame)cancelAnimationFrame(move.frame);motion.delete(m);group.removeLayer(m);markers.delete(id)}
  if(departure&&!active){
   const dest=(departure.destination||"").toLowerCase();
   const pattern=dest&&[...patterns.entries()].find(([k])=>k.startsWith(departure.serviceId+"|")&&k.split("|")[1].toLowerCase().includes(dest))?.[1];
   const trip=departure.tripId?.startsWith('ember-')?{kmlUrl:departure.tripId+'.kml'}:departure.routeRef?{kmlUrl:departure.routeRef,fallbackKml:pattern?.kmlUrl}:pattern;
   active={planned:true,trip:{...trip,tripId:departure.tripId,serviceId:departure.serviceId,operator:departure.operator,scheduledDepartureAt:departure.scheduled},lat:origin.lat,lng:origin.lng,line:departure.line,title:departure.destination};
  }
  const detail=$('#detail'),rows=$('#rows');
  if(!active&&!detail.hidden)sheet.close();
  detail.hidden=!active;back.hidden=!origin;
  $('#panel').classList.toggle('open',!!active);
  const nextRoute=departure?'departure-'+departure.serviceId+'-'+departure.tripId:active?.id;
  const changed=routeId!==nextRoute;
  if(changed){
   resetPath();routeId=nextRoute;focus=true;
   rows.replaceChildren();rows.scrollTop=0;
  }
  if(!active)return;
  if(changed){appActions(active);sheet.open()}
  rows.ariaLabel=uiText(active.line?'Journey stops':'Departures');
  const h=$('#detail h2'),heading=element('div','','');
  if(active.line){
   heading.append(badge(active.line,active.trip?.operator||departure?.operator),element('span','heading',active.title));
   const summary=element('small','summary',active.planned?departure.time:busLocationLabel(active));
   if(!active.planned&&busLocationLabel(active)==='Live'&&age(active))summary.append(element('span','livePositionAge',age(active)));
   summary.prepend(icon('clock'));heading.lastElementChild.append(summary);
   if(changed)rows.append(element('section','timeline loading','Loading journey…'));
   const version=revision;
   draw(active,version).catch(error=>{
    console.warn('Journey preview unavailable',error);
    if(version!==revision)return;
    const timeline=$('#rows .timeline');
    if(timeline?.classList.contains('loading')){
     timeline.classList.remove('loading');
     timeline.textContent=uiText('Journey unavailable · checking again shortly');
    }
   });
  }else{
   heading.append(icon('stop'),element('span','heading',active.title));
   const list=document.createElement('div');
   board(active,list);
   reconcile(rows,list);focus=false;
  }
  if(h.innerHTML!==heading.innerHTML)h.replaceChildren(...heading.childNodes);
  const liveAge=h.querySelector('.livePositionAge');
  if(liveAge){
   const tick=()=>{
    if(!liveAge.isConnected)return;
    if(!document.hidden)liveAge.textContent=uiText(age(active));
    liveAgeTimer=setTimeout(tick,1000);
   };
   liveAgeTimer=setTimeout(tick,1000);
  }
 }
 async function update(k){
  if(document.hidden||document.body.classList.contains('shared-active'))return;
  if(k==='buses'&&document.body.classList.contains('go-active')&&!new URLSearchParams(location.search).has('demo'))return;
  if(inFlight[k]){pending[k]=true;return}
  inFlight[k]=true;pending[k]=false;
  const {lat,lng}=map.getCenter(),n=++seq[k];
  try{
   let result;
   try{result=await load(k,lat,lng)}catch{result={pins:[],message:k+' unavailable'}}
   if(seq[k]!==n)return;
   const pins=cache.merge(k,result.pins,Date.now(),[selected,origin?.id],bearing);
   models[k]={message:result.message,pins};
   if(k==='buses')for(const p of result.pins)if(p.trip?.kmlUrl){const pattern={kmlUrl:p.trip.kmlUrl};patterns.set(p.trip.serviceId+"|"+p.trip.finalStopName,pattern);}
   render();
  }finally{
   inFlight[k]=false;
   if(pending[k]&&!document.hidden)update(k);
  }
 }
 async function showJourney(segments,follow){
  clearItinerary();
  itineraryServices=segments.filter(s=>s.mode==='bus').map(s=>({line:String(s.line||'').toLowerCase(),operator:String(s.operator||'').toLowerCase(),tripId:s.sharedId?s.tripId:null,serviceId:s.serviceId,after:s.after,before:s.before}));
  if(follow){goLines=[];goWalkLines=[];goWalkFitted=false;}
  const controller=new AbortController();itineraryRequest=controller;
  itineraryStatus.hidden=false;itineraryText.textContent=uiText('Loading journey…');render();
  if(!follow){
   const endpoints=segments.flatMap(s=>[[s.from.lat,s.from.lng],[s.to.lat,s.to.lng]]);
   if(endpoints.length){
    const lats=endpoints.map(p=>p[0]),lngs=endpoints.map(p=>p[1]);
    const span=Math.max(.001,Math.max(...lats)-Math.min(...lats),(Math.max(...lngs)-Math.min(...lngs))*.62);
    const size=Math.min(map.getContainer().clientWidth,map.getContainer().clientHeight);
    const zoom=Math.max(5,Math.min(17,Math.floor(Math.log2(360/span)+Math.log2(size/256)-2)));
    map.setView([(Math.min(...lats)+Math.max(...lats))/2,(Math.min(...lngs)+Math.max(...lngs))/2],zoom);
   }
  }
  let missing=0,lastWalk=0;const stopDots=new Set();
  for(const segment of segments){
   if(controller.signal.aborted)return;
   try{
    let preview,sharedXml;
    if(segment.mode==='walk'){
     const wait=Math.max(0,1000-(Date.now()-lastWalk));if(wait)await new Promise(r=>setTimeout(r,wait));
     if(controller.signal.aborted)return;
     lastWalk=Date.now();
     const r=await fetch(segment.url,{signal:controller.signal});if(!r.ok)throw Error();
     preview=process('segmentPreview',{segment,data:await r.json()});
    }else{
     if(!segment.key)throw Error();
     if(new URLSearchParams(location.search).has('demo')&&segment.key==='00000000-0000-4000-8000-000000000001'){const route=await load('journey',{},segment.key);preview={line:route.line,stops:route.rows.map(r=>({name:r.name,point:r.point}))}}else{const r=await fetch('/api/journey/'+segment.key,{signal:controller.signal,cache:'no-store'});if(!r.ok)throw Error();
     sharedXml=await r.text();preview=process('segmentPreview',{segment,xml:sharedXml});}
    }
    if(controller.signal.aborted)return;
    if(preview.line.length<2)throw Error();
    if(segment.sharedId&&!controller.signal.aborted)document.dispatchEvent(new CustomEvent('sharedgeometry',{detail:{id:segment.sharedId,stepIndex:segment.stepIndex,line:preview.line,xml:sharedXml}}));
    if(follow&&segment.mode==='bus')goLines.push(preview.line);
    if(follow&&segment.mode==='walk')goWalkLines.push(preview.line);
    const walking=segment.mode==='walk',ink=walking?routePalette.walk:routeInk(segment.line,segment.operator);
    const approach=preview.approach?.length>1?L.polyline(preview.approach,{color:ink,weight:4,opacity:.38,dashArray:'4 9',interactive:false}).addTo(itineraryLayer):null;
    const outline=walking?null:L.polyline(ink===routePalette.local?preview.line:[],{color:routePalette.outline,weight:9,opacity:.95,interactive:false}).addTo(itineraryLayer);
    const line=L.polyline(preview.line,{color:ink,weight:walking?4:6,dashArray:walking?'5 6':null,opacity:.95,interactive:false}).addTo(itineraryLayer);
    const dots=[];
    if(!walking)itineraryColours.push({segment,line,outline,approach,dots,points:preview.line});
    for(const stop of preview.stops){
     const key=stop.point.map(v=>v.toFixed(5)).join(',');if(stopDots.has(key))continue;stopDots.add(key);
     const dot=L.circleMarker(stop.point,{radius:5,color:ink,fillColor:'#fff',fillOpacity:1,weight:2}).addTo(itineraryLayer);
     dot.bindTooltip(element('span','',stop.name));dots.push(dot);
    }
   }catch{missing++}
  }
  if(follow&&segments[0]?.mode==='walk'&&goWalkLines.length&&!goWalkFitted&&!goFocus){fitLines(goWalkLines);goWalkFitted=true;}
  if(controller.signal.aborted)return;
  itineraryText.textContent=uiText(missing?'Journey · Some route segments unavailable · ':'Journey · ');
  if(segments.some(s=>s.mode==='walk')){
   const credit=document.createElement('a');credit.href='https://www.openstreetmap.org/';credit.target='_blank';credit.rel='noreferrer';credit.textContent=uiText('Walking: OSRM / OSM');itineraryText.append(credit);
  }
 }
 applyPersonalPalette();
 const appActions=setupApp({map,cache,process,storage,searchLocation:()=>lastLocation||map.getCenter(),nearby:()=>{
  const c=map.getCenter(),pos=L.latLng(c.lat,c.lng);
  return [...cache.stops.values(),...cache.buses.values()].filter(p=>!p.line||preferences.stale||!p.stale)
   .map(p=>({...p,distance:Math.round(pos.distanceTo([p.lat,p.lng]))})).filter(p=>p.distance<=20000).sort((a,b)=>a.distance-b.distance);
 },openPin:p=>{
   clearItinerary();selected=p.id;origin=null;departure=null;focus=true;map.panTo([p.lat,p.lng]);render();
   const stop=cache.stops.get(p.id);
   if(stop?.cached)refreshBoard(stop);
 },stopSelection:()=>{clearItinerary();$('#close').click()},cancelLocate,apply:()=>render(),showJourney});
 document.addEventListener('busmap-route-palette',()=>{
  applyPersonalPalette();
  for(const {segment,line,outline,approach,dots,points} of itineraryColours){
   const color=routeInk(segment.line,segment.operator);
   outline.setLatLngs(color===routePalette.local?points:[]);
   line.setStyle({color});
   approach?.setStyle({color,dashArray:'4 9'});
   for(const dot of dots)dot.setStyle({color});
  }
  render();
 });
 setupNativeMapOverlap();
 if(new URLSearchParams(location.search).has('demo')){const note=element('small','demoNotice','DEMO · Simulated bus and timings');$('#panel').prepend(note);setInterval(()=>update('buses'),3000)}
 render();
 setInterval(()=>{
  const now=Date.now();let changed=false;
  for(const p of cache.buses.values()){
   if(!p.stale&&busPositionIsStale(p.trip,now,p.fetched)){p.stale=true;changed=true}
  }
  if(changed)render();
 },10000);
 map.on('dragstart',()=>{followedBus=null});
 map.on('movestart',()=>{for(const k of kinds)seq[k]++});
 map.on('moveend',()=>{render();clearTimeout(timeout);timeout=setTimeout(()=>kinds.forEach(update),350)});
 map.on('click',()=>{appActions.dismissCluster();$('#close').click()});
 $('#close').onclick=()=>{selected=null;origin=null;departure=null;render()};
 $('#filters input').oninput=render;
 for(const k of kinds){
  $('#'+k).onclick=e=>{const b=e.currentTarget;b.setAttribute('aria-pressed',b.getAttribute('aria-pressed')==='false');render()};
  update(k);
  const poll=()=>setTimeout(()=>{update(k);poll();},k==='buses'?(document.body.classList.contains('go-active')?5000:15000):30000);
  poll();
 }
 const refreshVisible=()=>{if(!document.hidden)kinds.forEach(update)};
 document.addEventListener('visibilitychange',refreshVisible);
 window.addEventListener('focus',refreshVisible);
 window.addEventListener('online',refreshVisible);
 // A delayed permission prompt must never override a user-initiated pan or selection.
 request=0;
 function locate(automatic){
  const id=++request;
  const button=$('#locate');
  function done(){if(request===id)button.removeAttribute('aria-busy')}
  function unavailable(){
   done();
   if(!automatic&&id===request)$('#status').textContent=uiText('Location unavailable · Drag the map to your area');
  }
  if(!navigator.geolocation)return unavailable();
  button.setAttribute('aria-busy','true');
  navigator.geolocation.getCurrentPosition(({coords})=>{
   if(id!==request)return;
   done();
   const {latitude:lat,longitude:lng}=coords;
   if(lat<49||lat>61||lng< -9||lng>2)return unavailable();
   lastLocation={lat,lng};
   locationDot?.remove();
   locationDot=L.circleMarker([lat,lng],{radius:7,color:'white',fillColor:'#2785ff',fillOpacity:1,interactive:false}).addTo(map);
   if(!automatic||!selected&&!departure)map.setView([lat,lng],document.getElementById('map').dataset.provider==='google'?17:16,{animate:!automatic});
  },unavailable,{maximumAge:60000,timeout:10000,enableHighAccuracy:false});
 }
 function cancelLocate(){request++;$('#locate').removeAttribute('aria-busy')}
 map.on('dragstart zoomstart',cancelLocate);
 map.getContainer().addEventListener('pointerdown',cancelLocate,{passive:true});
 $('#locate').onclick=()=>locate(false);
 if(preferences.auto&&!location.hash.startsWith('#journey='))locate(true);
};
