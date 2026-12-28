// Lightweight coordinates for the Google adapter, so Leaflet is only loaded for fallback.
function mapCoordinate(value,longitude){
 const lat=typeof value==='number'?value:Array.isArray(value)?value[0]:value.lat;
 const lng=typeof value==='number'?longitude:Array.isArray(value)?value[1]:value.lng;
 return {lat,lng,equals(other){const p=mapCoordinate(other);return Math.max(Math.abs(p.lat-lat),Math.abs(p.lng-lng))<=1e-9},
  distanceTo(other){const p=mapCoordinate(other),r=Math.PI/180;
   const a=Math.sin((p.lat-lat)*r/2)**2+Math.cos(lat*r)*Math.cos(p.lat*r)*Math.sin((p.lng-lng)*r/2)**2;
   return 12742000*Math.asin(Math.sqrt(Math.min(1,a)));
  }};
}
async function loadLeaflet(){
 if(window.L)return;
 for(const base of ['https://cdn.jsdelivr.net/npm/leaflet@1.9.4/dist/','https://unpkg.com/leaflet@1.9.4/dist/']){
  try{
   await new Promise((resolve,reject)=>{
    const script=document.createElement('script'),timer=setTimeout(()=>{script.remove();reject(Error('Map library timeout'))},7000);
    script.src=base+'leaflet.js';script.async=true;
    script.onload=()=>{clearTimeout(timer);resolve()};script.onerror=()=>{clearTimeout(timer);script.remove();reject(Error('Map library unavailable'))};
    document.head.append(script);
   });
   if(window.L){const css=document.createElement('link');css.rel='stylesheet';css.href=base+'leaflet.css';document.head.append(css);return}
  }catch{}
 }
 throw Error('Fallback map unavailable');
}
// Use the Maps JavaScript API directly. Never fetch or cache Google's map tiles.
async function createWebMap(){
 const host=document.getElementById('map');
 const start=[57.479,-4.224];
 const point=([lat,lng])=>({lat,lng});
 const fallback=async()=>{
  await loadLeaflet();
  const node=host.cloneNode(false);
  node.removeAttribute('style');node.dataset.provider='osm';host.replaceWith(node);
  const map=L.map(node,{zoomControl:false,minZoom:5,maxZoom:19}).setView(start,16);
  L.control.zoom({position:'bottomright'}).addTo(map);
  L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png',{
   maxZoom:19,maxNativeZoom:17,tileSize:512,zoomOffset:-1,
   attribution:'© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors'
  }).addTo(map);
  map.setStyle=()=>{};
  map.visibleBounds=(padding=.3)=>map.getBounds().pad(padding);
  map.zoomAround=(p,z)=>map.setZoomAround(p,Math.round(z),{animate:false});return {map,api:L};
 };
 let timer;
 try{
  if(sessionStorage.getItem('map-retry')==='osm'){
   sessionStorage.removeItem('map-retry');return fallback();
  }
  const native=await new Promise((resolve,reject)=>{
   timer=setTimeout(()=>reject(Error('Map timeout')),30000);
   window.gm_authFailure=()=>reject(Error('Google Maps authorisation failed'));
   window.busmapReady=()=>{
    try{
     const g=google.maps;
     const map=new g.Map(host,{
      center:point(start),zoom:17,minZoom:5,maxZoom:19,disableDefaultUI:true,
      zoomControl:window.innerWidth>600,gestureHandling:'greedy',isFractionalZoomEnabled:true,clickableIcons:false,
      keyboardShortcuts:true,tilt:0,backgroundColor:'#eef1f3',
      styles:[
       {featureType:'poi',elementType:'labels',stylers:[{visibility:'off'}]},
       {featureType:'transit',elementType:'labels',stylers:[{visibility:'off'}]}
      ]
     });
     g.event.addListenerOnce(map,'idle',()=>resolve(map));
    }catch(e){reject(e)}
   };
   const script=document.createElement('script');
   script.async=true;script.onerror=()=>reject(Error('Map SDK unavailable'));
   script.src='/api/maps-sdk';document.head.append(script);
  });
  host.dataset.provider='google';
  window.gm_authFailure=()=>{sessionStorage.setItem('map-retry','osm');location.reload()};
  return googleLayers(native,host);
 }catch{return fallback()}
 finally{clearTimeout(timer)}
}

function googleLayers(native,host){
 const g=google.maps;
 const point=([lat,lng])=>({lat,lng});
 const baseStyles=native.get?.('styles');
 const callbacks=new Map();
 function emit(name){for(const fn of callbacks.get(name)||[])fn()}
 let moving=false;
 function begin(){if(!moving){moving=true;emit('movestart')}}
 native.addListener('dragstart',()=>{begin();emit('dragstart')});
 native.addListener('zoom_changed',()=>{begin();emit('zoomstart')});
 native.addListener('center_changed',begin);
 native.addListener('idle',()=>{if(moving){moving=false;emit('moveend')}});
 native.addListener('click',()=>emit('click'));
 const group=()=>{
  const layers=new Set();
  return {
   addTo(){return this},
   addLayer(item){layers.add(item);item.setMap(native)},
   removeLayer(item){layers.delete(item);item.setMap(null)},
   clearLayers(){for(const item of layers)item.setMap(null);layers.clear()}
  };
 };
 const map={
  ...group(),getZoom:()=>native.getZoom(),
  zoomAround([x,y],zoom){
   const projection=native.getProjection();
   if(!projection)return;
   const centre=projection.fromLatLngToPoint(native.getCenter());
   const delta=2**(-native.getZoom())-2**(-zoom);
   const target=new g.Point(centre.x+(x-host.clientWidth/2)*delta,centre.y+(y-host.clientHeight/2)*delta);
   native.moveCamera({zoom,center:projection.fromPointToLatLng(target)});
  },
  visibleBounds(padding=.3){
   const bounds=native.getBounds?.();if(!bounds)return null;
   const sw=bounds.getSouthWest().toJSON(),ne=bounds.getNorthEast().toJSON();
   const dy=(ne.lat-sw.lat)*padding,dx=(ne.lng-sw.lng)*padding;
   return {contains:([lat,lng])=>lat>=sw.lat-dy&&lat<=ne.lat+dy&&lng>=sw.lng-dx&&lng<=ne.lng+dx};
  },
  setStyle(type,dark=false){
   native.setMapTypeId(type==='satellite'?'hybrid':'roadmap');
   const detail=type==='detailed'?[]:baseStyles||[];
   const night=[
    {elementType:'geometry',stylers:[{color:'#202d38'}]},
    {elementType:'labels.text.fill',stylers:[{color:'#c1ccd6'}]},
    {elementType:'labels.text.stroke',stylers:[{color:'#17212b'}]},
    {featureType:'road',elementType:'geometry',stylers:[{color:'#465a6b'}]},
    {featureType:'landscape.man_made',elementType:'geometry',stylers:[{color:'#293943'}]},
    {featureType:'poi.park',elementType:'geometry',stylers:[{color:'#233c37'}]},
    {featureType:'water',elementType:'geometry',stylers:[{color:'#102435'}]}
   ];
   native.setOptions({styles:dark&&type!=='satellite'?[...night,...detail]:detail});
  },getContainer:()=>host,getCenter:()=>native.getCenter().toJSON(),
  panTo(p,options){if(options?.animate===false)native.setCenter(point(p));else native.panTo(point(p))},
  setView(p,zoom){native.setZoom(zoom);native.setCenter(point(p))},
  on(names,fn){for(const name of names.split(' ')){
   if(!callbacks.has(name))callbacks.set(name,[]);
   callbacks.get(name).push(fn);
  }}
 };
 class Pin extends g.OverlayView{
  constructor(p,options){
   super();this.pos=p;
   const el=this.node=document.createElement('button');
   el.type='button';el.title=options.title||'';
   const icon=options.icon;
   el.className='map-pin '+(icon?.className||'route-dot');
   if(icon){
    el.style.width=icon.iconSize[0]+'px';el.style.height=icon.iconSize[1]+'px';
    el.append(icon.html);el.setAttribute('aria-label',el.title);
   }else{
    el.tabIndex=-1;el.style.background=options.fillColor;
    this.setRadius(options.radius||4);this.setStyle(options);
    if(options.interactive===false)el.style.pointerEvents='none';
   }
   if(options.interactive!==false)g.OverlayView.preventMapHitsFrom(el);
  }
  addTo(layer){layer.addLayer(this);return this}
  onAdd(){this.getPanes().overlayMouseTarget.append(this.node)}
  draw(){
   const pixel=this.getProjection()?.fromLatLngToDivPixel(new g.LatLng(point(this.pos)));
   if(pixel)this.node.style.transform='translate3d('+pixel.x+'px,'+pixel.y+'px,0) translate(-50%,-50%) scale(var(--go-scale,1))';
  }
  onRemove(){this.node.remove()}
  remove(){this.setMap(null)}
  getElement(){return this.node}
  getLatLng(){return mapCoordinate(this.pos)}
  setLatLng(p){this.pos=p;if(this.getMap())this.draw();return this}
  setZIndexOffset(z){this.node.style.zIndex=z+10;return this}
  setRadius(r){this.node.style.width=this.node.style.height=2*r+2+'px';return this}
  setStyle(o){this.node.style.borderColor=o.color;return this}
  getTooltip(){return this.node.title}
  bindTooltip(t){this.node.title=t.textContent}
  setTooltipContent(t){this.bindTooltip(t)}
  on(name,fn){this.node.addEventListener(name,fn)}
 }
 function polyline(points,options){
  const line=new g.Polyline({path:points.map(point),strokeColor:options.color,strokeWeight:options.weight,strokeOpacity:options.opacity,clickable:false});
  return {
   addTo(layer){layer.addLayer(line);return this},
   setStyle(o){
    line.setOptions({strokeColor:o.color,strokeOpacity:o.dashArray?0:options.opacity,
     icons:o.dashArray?[{icon:{path:'M 0,-1 0,1',strokeOpacity:1,scale:3},repeat:'13px'}]:[]});
    return this;
   },
   setLatLngs(pts){line.setPath(pts.map(point));return this}
  };
 }
 return {map,api:{latLng:mapCoordinate,layerGroup:group,polyline,divIcon:o=>o,marker:(p,o)=>new Pin(p,o),circleMarker:(p,o)=>new Pin(p,o)}};
}
