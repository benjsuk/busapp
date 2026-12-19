// One sheet for stop boards and vehicle timelines. Gestures stay on the
// heading so that scrolling the timetable never changes its size.
function setupSheet(){
 const $=s=>document.querySelector(s);
 const detail=$('#detail'),grip=$('#grip'),rows=$('#rows'),panel=$('#panel');
 let expanded=false,drag,ignoreClick=false,returnTarget;
 const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches;
 const background=()=>[$('#map'),$('#tabs'),$('#panel header'),$('#filters'),$('#status')];
 function size(full,animate=true){
  if(full===expanded)return;
  const before=detail.getBoundingClientRect();
  const scroll=rows.scrollTop;
  expanded=full;
  document.body.classList.toggle('fullscreen',full);
  for(const node of background())node.inert=full;
  detail.setAttribute('role',full?'dialog':'region');
  if(full)detail.setAttribute('aria-modal','true');else detail.removeAttribute('aria-modal');
  grip.setAttribute('aria-expanded',String(full));
  grip.setAttribute('aria-label',full?'Collapse details':'Expand details to full screen');
  grip.title=grip.ariaLabel;
  if(animate){
   detail.scrollTop=0;
   rows.scrollTop=scroll;
   grip.focus({preventScroll:true});
   const delta=before.top-detail.getBoundingClientRect().top;
   if(!reduced()&&Math.abs(delta)>4)detail.animate([{transform:'translateY('+delta+'px)'},{transform:'translateY(0)'}],{duration:230,easing:'cubic-bezier(.2,.85,.3,1)'});
  }
 }
 grip.onclick=e=>{if(!ignoreClick||!e.detail)size(!expanded)};
 grip.onkeydown=e=>{
  if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();size(e.key==='ArrowUp')}
 };
 document.addEventListener('mapgesture',()=>{drag=null;ignoreClick=true});
 for(const node of [grip,$('#detail h2')]){
  node.addEventListener('pointerdown',e=>{
   if(!e.isPrimary||e.button!==0)return;
   ignoreClick=false;drag={x:e.clientX,y:e.clientY,id:e.pointerId};
   if(node.hasPointerCapture?.(e.pointerId)||e.isTrusted)node.setPointerCapture(e.pointerId);
  });
  node.addEventListener('pointerup',e=>{
   if(!drag||e.pointerId!==drag.id)return;
   const dy=e.clientY-drag.y,dx=e.clientX-drag.x;
   drag=null;
   ignoreClick=Math.hypot(dx,dy)>9;
   if(Math.abs(dy)>32&&Math.abs(dy)>Math.abs(dx))size(dy<0);
  });
  node.addEventListener('pointercancel',()=>{drag=null});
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
   size(false,false);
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
