// One sheet for stop boards and vehicle timelines. Gestures stay on the
// heading so that scrolling the timetable never changes its size.
function setupSheet(){
 const $=s=>document.querySelector(s);
 const detail=$('#detail'),grip=$('#grip'),rows=$('#rows'),panel=$('#panel');
 let expanded=false,drag,ignoreClick=false,returnTarget,motion,frame=0;
 const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches;
 const background=()=>[$('#map'),$('#tabs'),$('#panel header'),$('#filters'),$('#status')];
 function settle(delta){
  motion?.cancel();
  detail.style.transform='';
  if(!reduced()&&Math.abs(delta)>1)motion=detail.animate([{transform:'translateY('+delta+'px)'},{transform:'translateY(0)'}],{duration:280,easing:'cubic-bezier(.22,.78,.2,1)'});
 }
 function size(full,animate=true,before=detail.getBoundingClientRect()){
  if(full===expanded)return;
  motion?.cancel();detail.style.transform='';
  const scroll=rows.scrollTop;
  expanded=full;
  document.body.classList.toggle('fullscreen',full);
  for(const node of background())node.inert=full;
  detail.setAttribute('role',full?'dialog':'region');
  if(full)detail.setAttribute('aria-modal','true');else detail.removeAttribute('aria-modal');
  grip.setAttribute('aria-expanded',String(full));
  grip.setAttribute('aria-label',uiText(full?'Collapse details':'Expand details to full screen'));
  grip.title=grip.ariaLabel;
  if(animate){
   detail.scrollTop=0;
   rows.scrollTop=scroll;
   grip.focus({preventScroll:true});
   const delta=before.top-detail.getBoundingClientRect().top;
   settle(delta);
  }
 }
 grip.onclick=e=>{if(!ignoreClick||!e.detail)size(!expanded)};
 grip.onkeydown=e=>{
  if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();size(e.key==='ArrowUp')}
 };
 document.addEventListener('mapgesture',()=>{drag=null;ignoreClick=true;settle(0)});
 for(const node of [grip,$('#detail h2')]){
  node.addEventListener('pointerdown',e=>{
   if(!e.isPrimary||e.button!==0)return;
   motion?.cancel();detail.style.transform='';
   detail.classList.add('dragging');
   ignoreClick=false;drag={x:e.clientX,y:e.clientY,id:e.pointerId,at:performance.now(),offset:0};
   if(node.hasPointerCapture?.(e.pointerId)||e.isTrusted)node.setPointerCapture(e.pointerId);
  });
  node.addEventListener('pointermove',e=>{
   if(!drag||e.pointerId!==drag.id||reduced())return;
   const dy=e.clientY-drag.y,dx=e.clientX-drag.x;
   if(Math.abs(dy)<Math.abs(dx)||Math.abs(dy)<5)return;
   drag.offset=expanded?Math.max(-8,dy):Math.max(-Math.min(220,innerHeight*.26),dy*.22);
   if(frame)return;
   frame=requestAnimationFrame(()=>{frame=0;if(drag)detail.style.transform='translate3d(0,'+drag.offset+'px,0)'});
  });
  node.addEventListener('pointerup',e=>{
   if(!drag||e.pointerId!==drag.id)return;
   const dy=e.clientY-drag.y,dx=e.clientX-drag.x;
   const elapsed=performance.now()-drag.at,offset=drag.offset,before=detail.getBoundingClientRect();drag=null;
   if(frame)cancelAnimationFrame(frame),frame=0;
   detail.classList.remove('dragging');
   ignoreClick=Math.hypot(dx,dy)>9;
   const threshold=elapsed<220?26:54,target=dy<0;
   if(Math.abs(dy)>threshold&&Math.abs(dy)>Math.abs(dx)&&target!==expanded)size(target,true,before);
   else settle(offset);
  });
  node.addEventListener('pointercancel',()=>{const offset=drag?.offset||0;drag=null;if(frame)cancelAnimationFrame(frame),frame=0;detail.classList.remove('dragging');settle(offset)});
 }
 document.addEventListener('keydown',e=>{
  if(detail.hidden||panel.hidden)return;
  if(e.key==='Escape'){
   e.preventDefault();if(expanded)size(false);else $('#close').click();
  }
  if(expanded&&e.key==='Tab'){
   const stops=[...detail.querySelectorAll('button,[tabindex="0"]')].filter(n=>n.getClientRects().length&&!n.disabled);
   const first=stops[0],last=stops.at(-1);
   if(e.shiftKey&&document.activeElement===first){e.preventDefault();last.focus()}
   else if(!e.shiftKey&&document.activeElement===last){e.preventDefault();first.focus()}
  }
 });
 return {
  open(){
   if(!detail.contains(document.activeElement))returnTarget=document.activeElement;
   requestAnimationFrame(()=>{if(!detail.hidden)grip.focus({preventScroll:true})});
  },
  close(){
   motion?.cancel();detail.style.transform='';drag=null;size(false,false);
   const target=returnTarget;returnTarget=null;
   if(!target)return;
   requestAnimationFrame(()=>{
    if(!detail.hidden||panel.hidden)return;
    (target!==document.body&&target.isConnected&&target.getClientRects().length?target:$('#nearby')).focus({preventScroll:true});
   });
  },
  collapse(){size(false)}
 };
}

// Full-viewport iOS shells measure the sheet, including its safe-area padding.
// Settle resize animations before resizing the map so following stays smooth.
function setupNativeMapOverlap(){
 const root=document.documentElement;
 if(!root.hasAttribute('data-native-edge-to-edge'))return;
 let timer;
 const mobile=matchMedia('(max-width:600px)');
 function sync(growOnly=false){
  const body=document.body;
  let card;
  if(mobile.matches&&!body.classList.contains('sidebar-open')&&!body.classList.contains('picking')&&!body.classList.contains('fullscreen')){
   card=body.classList.contains('go-active')?document.querySelector('.goCard:not(.sharedCard)'):body.classList.contains('shared-active')?document.querySelector('.sharedCard'):null;
  }
  const bounds=card&&!card.hidden&&card.getClientRects().length?card.getBoundingClientRect():null;
  if(!bounds||bounds.height<=0){root.removeAttribute('data-map-sheet');root.style.removeProperty('--map-sheet-bottom');return}
  const bottom=Math.max(0,Math.round(innerHeight-bounds.top-24))+'px';
  if(growOnly&&root.dataset.mapSheet==='1'&&parseFloat(root.style.getPropertyValue('--map-sheet-bottom'))<parseFloat(bottom))return;
  if(root.style.getPropertyValue('--map-sheet-bottom')!==bottom)root.style.setProperty('--map-sheet-bottom',bottom);
  if(root.dataset.mapSheet!=='1')root.dataset.mapSheet='1';
 }
 const schedule=()=>{sync(true);clearTimeout(timer);timer=setTimeout(sync,100)};
 document.addEventListener('mapsheetlayout',e=>{
  if(root.dataset.mapSheet!=='1'||!mobile.matches||!Number.isFinite(e.detail?.top))return;
  const bottom=Math.max(0,Math.round(innerHeight-e.detail.top-24));
  // Grow immediately for collapse, so the revealed area is already painted.
  // Expansion keeps the larger map until the sheet has finished covering it.
  if(bottom<parseFloat(root.style.getPropertyValue('--map-sheet-bottom')))root.style.setProperty('--map-sheet-bottom',bottom+'px');
  schedule();
 });
 const sizes=new ResizeObserver(schedule);
 const observe=node=>{if(node.nodeType===1&&node.matches('.goCard'))sizes.observe(node)};
 document.querySelectorAll('.goCard').forEach(observe);
 new MutationObserver(records=>{for(const record of records){record.addedNodes.forEach(observe);record.removedNodes.forEach(node=>{if(node.nodeType===1&&node.matches('.goCard'))sizes.unobserve(node)})}schedule()}).observe(document.body,{attributes:true,attributeFilter:['class'],childList:true});
 for(const event of ['animationend','transitionend'])document.addEventListener(event,e=>{if(e.target.matches?.('.goCard'))schedule()});
 window.addEventListener('resize',schedule,{passive:true});mobile.addEventListener('change',schedule);schedule();
}
