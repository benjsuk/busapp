// Map zoom is independent of document zoom. Claim mixed map/control
// gestures when the map provider cannot handle them itself.
function mapGestures(map){
 const host=map.getContainer();
 const touches=new Map();
 let last,gesture,blockUntil=0;
 const where=t=>({x:t.clientX,y:t.clientY});
 const distance=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);
 const mid=(a,b)=>({x:(a.x+b.x)/2,y:(a.y+b.y)/2});
 const enabled=()=>!host.inert&&!document.body.classList.contains('fullscreen');
 function begin(type,anchor){
  const box=host.getBoundingClientRect();
  const point=[anchor.x-box.left,anchor.y-box.top];
  gesture={type,start:anchor,zoom:map.getZoom(),point,dragged:false};
  last=null;
  document.dispatchEvent(new Event('mapgesture'));
 }
 function adjust(value){
  const z=Math.min(19,Math.max(5,value));
  if(gesture.value===z)return;
  gesture.value=z;map.zoomAround(gesture.point,z);
 }
 function suppress(e){if(e.cancelable)e.preventDefault();e.stopPropagation()}
 function start(e){
  if(!enabled())return;
  const time=performance.now();
  for(const t of e.changedTouches){
   const target=t.target||e.target;
   const canvas=host.contains(target);
   const ui=!!target.closest?.('button,input,a,.leaflet-marker-icon,.gm-control-active,.map-pin');
   const p=where(t);
   touches.set(t.identifier,{...p,canvas,ui,time});
   if(e.touches.length===1&&canvas&&!ui&&last&&time-last.time<330&&distance(p,last)<34){
    begin('double',p);suppress(e);
   }
  }
  if(e.touches.length===2){
   const [a,b]=[...e.touches].map(t=>touches.get(t.identifier));
   last=null;
   if(a&&b&&(a.canvas||b.canvas)&&(!a.canvas||!b.canvas||a.ui||b.ui)){
    begin('mixed',mid(a,b));gesture.span=Math.max(15,distance(a,b));suppress(e);
   }else gesture=null;
  }
 }
 function move(e){
  if(!gesture||!enabled())return;
  suppress(e);
  if(gesture.type==='mixed'&&e.touches.length===2){
   const [a,b]=[...e.touches].map(where);
   adjust(gesture.zoom+Math.log2(Math.max(1,distance(a,b))/gesture.span));
  }else if(gesture.type==='double'&&e.touches.length===1){
   const dy=e.touches[0].clientY-gesture.start.y;
   if(Math.abs(dy)>6)gesture.dragged=true;
   if(gesture.dragged)adjust(gesture.zoom+dy/105);
  }
 }
 function end(e){
  if(gesture){
   if(gesture.type==='double'&&e.type==='touchend'&&!gesture.dragged)adjust(gesture.zoom+1);
   if(e.type==='touchend'&&e.cancelable)e.preventDefault();
   blockUntil=performance.now()+360;
   if(!e.touches.length||e.type==='touchcancel')gesture=null;
   else gesture.type='ending';
   last=null;
  }else if(!e.touches.length&&e.type==='touchend'&&touches.size===1){
   const t=e.changedTouches[0],p=touches.get(t.identifier);
   last=p?.canvas&&!p.ui&&performance.now()-p.time<260&&distance(where(t),p)<12?{...p,time:performance.now()}:null;
  }
  for(const t of e.changedTouches)touches.delete(t.identifier);
  if(!e.touches.length)touches.clear();
 }
 for(const [event,fn] of Object.entries({touchstart:start,touchmove:move,touchend:end,touchcancel:end}))
  document.addEventListener(event,fn,{capture:true,passive:false});
 document.addEventListener('click',e=>{if(e.detail&&performance.now()<blockUntil)suppress(e)},true);
}

// Safari can begin an HTML drag or text selection on a long press even on a
// button or its icon. Keep the native editing menu for genuine text fields.
function appInteractions(){
 const editing=target=>!!target.closest?.('input:not([type=checkbox]):not([type=radio]),textarea,[contenteditable=true]');
 const app=target=>!!target.closest?.('#panel,#tabs,#page,.goCard,#pick,#toast,#map,dialog');
 // iOS Safari may ignore user-scalable=no for native gesture events.
 for(const type of ['gesturestart','gesturechange','gestureend']){
  document.addEventListener(type,event=>{if(event.cancelable)event.preventDefault()},{passive:false,capture:true});
 }
 document.addEventListener('touchmove',event=>{
  if(event.touches.length>1 && event.cancelable && !event.target.closest?.('#map'))event.preventDefault();
 },{passive:false});
 for(const type of ['dragstart','selectstart','contextmenu']){
  document.addEventListener(type,event=>{
   if(app(event.target)&&!editing(event.target))event.preventDefault();
  },{capture:true});
 }
}
appInteractions();
