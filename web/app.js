function uiText(text){return window.busmapTranslate?.(text)??text;}
function busLocationLabel(pin){
 return !pin||pin.stale||pin.estimated||(pin.trip||pin).positionEstimate===true?'Estimate · No Live Location':'Live';
}
const preferences={auto:true,stale:true,direct:false,style:'simple',accent:'ocean',appearance:'system'};
function setupApp({map,cache,process,storage,searchLocation,nearby,openPin,stopSelection,cancelLocate,apply,showJourney}){
 const $=s=>document.querySelector(s),page=$('#page'),tabs=$('#tabs');
 const el=(tag,cls='',text='')=>{const n=document.createElement(tag);n.className=cls;n.textContent=uiText(text);return n};
 const setText=(node,value)=>{const text=String(uiText(value));if(node.textContent!==text)node.textContent=text};
 const btn=(label,fn,symbol,cls='')=>{
  const b=el('button',cls,label);b.type='button';b.onclick=fn;
  if(symbol)b.prepend(icon(symbol));return b;
 };
 const get=(k,def)=>{try{return JSON.parse(storage.getItem('busmap-'+k))??def}catch{return def}};
 const put=(k,v)=>{try{storage.setItem('busmap-'+k,JSON.stringify(v))}catch{toast('Storage unavailable on this device')}};
 let toastTimer;
 function toast(text){const n=$('#toast');n.textContent=uiText(text);n.hidden=false;clearTimeout(toastTimer);toastTimer=setTimeout(()=>n.hidden=true,3400)}
 Object.assign(preferences,get('settings',{}));
 const places=get('places',[]),journeys=get('journeys',[]);
 let planInfo=null,lastWalkRequest=0;
 let sharedWatcher=null,sharedTimer,serverVersionRequest,pendingSharedLink=false;
 let presets=[],tab='Map',from=null,to=null,when='',arriveBy=false,run=0,shown=[],expanded=-1,sort='arrival',planArgs=null;
 let plannerWorker=null,plannerSequence=0,planCalculation=0;
 const plannerRequests=new Map();
 const londonDate=new Intl.DateTimeFormat(document.documentElement.lang==='gd'?'gd-GB':'en-GB',{timeZone:'Europe/London',month:'numeric',day:'numeric'});
 function updateSeasonalSnow(){
  const parts=Object.fromEntries(londonDate.formatToParts(new Date()).map(part=>[part.type,part.value]));
  const month=Number(parts.month),day=Number(parts.day);
  document.body.classList.toggle('winter-snow',(month===12&&day>=15||month===1&&day<=3)&&tab==='Map');
 }
 document.addEventListener('visibilitychange',updateSeasonalSnow);
 try{
  plannerWorker=new Worker('/planner-worker.js');
  plannerWorker.onmessage=({data})=>{
   const request=plannerRequests.get(data.id);if(!request)return;
   plannerRequests.delete(data.id);
   if(data.error)request.reject(Error(data.error));else request.resolve(data.result);
  };
  plannerWorker.onerror=event=>{
   event.preventDefault();plannerWorker?.terminate();plannerWorker=null;
   for(const request of plannerRequests.values())request.reject(Error('Journey worker unavailable'));
   plannerRequests.clear();
  };
 }catch{}
 function calculatePlan(data){
  if(!plannerWorker)return Promise.resolve(process('plan',data));
  const id=++plannerSequence;
  return new Promise((resolve,reject)=>{plannerRequests.set(id,{resolve,reject});plannerWorker.postMessage({id,plan:data})});
 }
 const id=p=>p.lat.toFixed(5)+','+p.lng.toFixed(5);
 const clean=p=>({lat:p.lat,lng:p.lng,title:p.title});
 const current=()=>new Promise((resolve,reject)=>{
  if(!navigator.geolocation)return reject();
  navigator.geolocation.getCurrentPosition(({coords:c})=>resolve({title:'Current location',lat:c.latitude,lng:c.longitude}),reject,{timeout:9000,maximumAge:30000});
 });
 const systemDark=matchMedia('(prefers-color-scheme: dark)');
 const nativeTabs=window.webkit?.messageHandlers?.busmapTabs;
 function updateAppearance(){
  const dark=preferences.appearance==='dark'||preferences.appearance==='system'&&systemDark.matches;
  document.documentElement.dataset.theme=dark?'dark':'light';
  if(nativeTabs)nativeTabs.postMessage({kind:'appearance',value:preferences.appearance,accent:getComputedStyle(document.body).getPropertyValue('--accent').trim()});
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content',dark?'#101923':'#f3f6fa');
  map.setStyle(preferences.style,dark);
 }
 systemDark.addEventListener('change',updateAppearance);
 function style(){
  document.body.dataset.accent=preferences.accent;
  updateAppearance();
 }
 // Mark the native iOS shell so CSS can avoid shadow clipping at the viewport edge.
 if(window.webkit?.messageHandlers?.busmapGO||/iPad|iPhone|iPod/.test(navigator.userAgent))document.body.dataset.ios='1';
 style();
 fetch('/places.json').then(r=>r.json()).then(v=>presets=v).catch(()=>{});
 function centre(){return {...map.getCenter(),title:'Map centre'}}
 function move(p){
  show('Map');cancelLocate();map.setView([p.lat,p.lng],17);toast(p.title);
 }
 const compactLayout=matchMedia('(max-width: 600px)');
 function syncLayout(){
  const sidebar=!page.hidden;
  const modal=compactLayout.matches&&sidebar;
  document.body.classList.toggle('sidebar-open',sidebar);
  $('#map').inert=modal||document.body.classList.contains('fullscreen');
  $('#panel').hidden=modal;
 }
 compactLayout.addEventListener('change',syncLayout);
 function show(name){
  if(sharedWatcher&&name!=='Map')stopShared();
  tab=name;run++;if(!document.body.classList.contains('go-active'))stopSelection();if(name!=='Map')cancelLocate();
  document.body.classList.remove('picking');$('#pick').hidden=true;
  page.hidden=name==='Map';updateSeasonalSnow();syncLayout();
  for(const b of tabs.children)b.setAttribute('aria-current',b.dataset.tab===name?'page':'false');
  if(name==='Plan')plan();else if(name==='Saved')saved();else if(name==='Settings')settings();
 }
 for(const [name,symbol] of [['Map','map'],['Plan','route'],['Saved','heart'],['Settings','settings']]){
  const button=btn(name,()=>show(name),symbol);button.dataset.tab=name;tabs.append(button);
 }
 tabs.firstChild.setAttribute('aria-current','page');
 if(nativeTabs){
  let previousTabState='';
  const publishTabState=()=>{
   const replacement=compactLayout.matches;
   const visible=replacement&&getComputedStyle(tabs).display!=='none'
    &&!document.querySelector('dialog[open]')&&!document.body.classList.contains('fullscreen');
   const state=JSON.stringify([tab,visible]);
   document.documentElement.toggleAttribute('data-native-tabs',replacement);
   if(state===previousTabState)return;
   previousTabState=state;
   nativeTabs.postMessage({kind:'state',tab,visible});
  };
  window.addEventListener('busmap-native-tab',event=>{
   const name=event.detail?.tab;
   if(name==='Map'||(['Plan','Saved','Settings'].includes(name)&&tab!==name))show(name);
  });
  const observer=new MutationObserver(publishTabState);
  observer.observe(tabs,{subtree:true,attributes:true,attributeFilter:['aria-current']});
  observer.observe(document.body,{attributes:true,attributeFilter:['class']});
  const dialogs=new MutationObserver(publishTabState);
  dialogs.observe(document.body,{subtree:true,attributes:true,attributeFilter:['open']});
  compactLayout.addEventListener('change',publishTabState);
  publishTabState();
 }
 updateSeasonalSnow();
 function header(title,back){
  const previous=$('#pageTitle')?.textContent,scroll=page.scrollTop;
  const top=el('header','pagehead');
  if(back){const b=btn('',back,'back','round');b.ariaLabel=uiText('Go back');top.append(b)}
  const heading=el('h1','',title);heading.id='pageTitle';heading.tabIndex=-1;
  top.append(heading);page.replaceChildren(top);
  if(previous===title){requestAnimationFrame(()=>{if(heading.isConnected)page.scrollTop=scroll})}else{page.scrollTop=0;heading.focus({preventScroll:true})}
  return top;
 }
 $('#nearby').onclick=()=>{
  show('Nearby');header('Nearby',()=>{show('Map');$('#nearby').focus()});
  const field=el('input','placeSearch');field.type='search';field.placeholder=uiText('Search services and stops');field.ariaLabel=field.placeholder;
  const list=el('div','nearbyList');page.append(field,list);
  function update(){
   list.replaceChildren();
   const pins=nearby();
   for(const bus of [true,false]){
    const entries=pins.filter(p=>!!p.line===bus&&[p.line,p.title].join(' ').toLowerCase().includes(field.value.toLowerCase())).slice(0,40);
    if(!entries.length)continue;
    list.append(el('h2','',bus?'Buses':'Stops'));
    const box=el('div','options');
    for(const p of entries){
     const label=el('span','', (bus?p.line+' · ':'')+p.title);
     label.append(el('small','summary',(p.distance<1000?p.distance+' m':(p.distance/1000).toFixed(1)+' km')+' from map centre'+(p.line?' · '+busLocationLabel(p):'')));
     const row=btn('',()=>{show('Map');openPin(p)},bus?'bus':'stop','option');
     row.append(label);box.append(row);
    }
    list.append(box);
   }
   if(!list.children.length)list.append(el('p','hint','No matches. Check your map filters or try a different area.'));
  }
  field.oninput=update;update();
 };
 function section(text){page.append(el('h2','',text))}
 function pick(done,back){
  page.hidden=true;syncLayout();$('#pick').hidden=false;document.body.classList.add('picking');
  const finish=()=>{page.hidden=false;syncLayout();$('#pick').hidden=true;document.body.classList.remove('picking')};
  $('#cancelPick').onclick=()=>{finish();back()};
  $('#confirmPick').onclick=()=>{finish();done(centre())};
 }
 function choose(title,done,back){
  const serial=++run;
  header(title,back);
  const field=el('input','placeSearch');field.placeholder=uiText('Address, postcode, stop or saved place');field.type='search';field.ariaLabel=uiText(title);
  const list=el('div','placeResults'),hints=el('div','options');
  const chooseLocation=btn('Use current location',async()=>{
   chooseLocation.disabled=true;
   try{const p=await current();if(serial===run)done(p)}catch{toast('Location unavailable. Choose a point on the map.')}
   finally{chooseLocation.disabled=false}
  },'location','option');
  hints.append(chooseLocation,btn('Choose on map',()=>pick(done,back),'map','option'));
  page.append(field,hints,list);
  let revision=0,timer,session,serverSession;
  field.maxLength=160;field.enterKeyHint='search';
  const results=()=>{
   clearTimeout(timer);
   const token=++revision,query=field.value.trim().toLowerCase();
   list.replaceChildren();
   const {lat,lng}=searchLocation(),lookup=process('lookup',{q:field.value});
   const active=()=>run===serial&&token===revision&&field.isConnected;
   if(lookup){
    const output=el('div','options'),status=el('p','hint','Searching…');
    status.setAttribute('role','status');output.append(status);list.append(output);
    timer=setTimeout(async()=>{
     if(!active())return;
     try{
      if(lookup.postcode){
       const r=await fetch('/api/'+lookup.path,{signal:AbortSignal.timeout(8000)});
       if(!r.ok)throw Error('Postcode unavailable');
       const p=await r.json();if(!active())return;
       output.replaceChildren(btn(p.title,()=>done(p),'pin','option'));return;
      }
      const origin={lat,lng};
      let predictions;
      try{
       if(!window.google?.maps?.importLibrary)throw Error('Google Maps unavailable');
       const {AutocompleteSuggestion,AutocompleteSessionToken}=await google.maps.importLibrary('places');
       if(!active())return;
       session ||= new AutocompleteSessionToken();
       const {suggestions}=await AutocompleteSuggestion.fetchAutocompleteSuggestions({
        input:lookup.query,sessionToken:session,origin,locationBias:{center:origin,radius:30000},
        includedRegionCodes:['gb'],language:'en-GB',region:'gb'
       });
       predictions=suggestions.map(s=>s.placePrediction).filter(Boolean).map(p=>({
        title:p.text.toString(),distance:p.distanceMeters,resolve:async()=>{
         const place=p.toPlace();session=null;
         await place.fetchFields({fields:['location','formattedAddress']});
         if(!place.location)throw Error('Missing coordinates');
         return {title:p.text.toString(),lat:place.location.lat(),lng:place.location.lng()};
        }
       }));
      }catch{
       if(!active())return;
       serverSession ||= crypto.randomUUID();
       const sessionToken=serverSession;
       const post=async(path,body)=>{
        const r=await fetch('/api/desktop/'+path,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(body),signal:AbortSignal.timeout(8000)});
        if(!r.ok)throw Error('Address search unavailable');
        return r.json();
       };
       const {suggestions=[]}=await post('places',{input:lookup.query,lat,lng,sessionToken});
       predictions=suggestions.map(s=>s.placePrediction).filter(Boolean).map(p=>({
        title:p.text.text,distance:p.distanceMeters,resolve:async()=>{
         serverSession=null;
         const result=await post('place',{id:p.placeId,sessionToken});
         if(!result.location)throw Error('Missing coordinates');
         return {title:p.text.text,lat:result.location.latitude,lng:result.location.longitude};
        }
       }));
      }
      if(!active())return;
      const ranked=process('rankPredictions',predictions.map((p,index)=>({index,distance:p.distance??null})));
      setText(status,ranked.length?'':'No matches. Try adding a town or postcode.');
      for(const {index} of ranked){
       const prediction=predictions[index];
       const choice=btn(prediction.title,async()=>{
        choice.disabled=true;
        try{
         const place=await prediction.resolve();
         if(active())done(place);
        }catch{if(active())status.textContent=uiText('Could not retrieve this address. Try again.')}
        finally{choice.disabled=false}
       },'pin','option');
       output.append(choice);
      }
      if(ranked.length)output.append(el('p','hint','Google Maps'));
     }catch{if(active())setText(status,lookup.postcode?'Postcode unavailable. Check it or choose on the map.':'Address search unavailable. Try a full postcode or choose on the map.')}
    },450);
   }else{session=null;serverSession=null}
   const searchRow=list.firstChild;
   const seen=new Set();
   for(const [section,items,symbol] of [['Saved places',places,'heart'],['Inverness & nearby',presets,'pin'],['Stops on your map',[...cache.stops.values()].reverse(),'stop']]){
    const entries=process('placeMatches',{q:query,items}).filter(p=>!seen.has(id(p))).slice(0,query?18:8);
    if(!entries.length)continue;
    const heading=el('h2','',section);
    const box=el('div','options');
    for(const p of entries){seen.add(id(p));box.append(btn(p.title,()=>done(clean(p)),symbol,'option'))}
    if(query&&section!=='Stops on your map'){list.insertBefore(heading,searchRow);list.insertBefore(box,searchRow)}else{list.append(heading,box)}
   }
   if(!list.children.length)list.append(el('p','hint','Try a full postcode or choose a point on the map.'));
  };
  field.oninput=results;field.onkeydown=e=>{if(e.key==='Enter')list.querySelector('button')?.click()};results();
 }
 function storePlace(p,back){
  header('Save a place',back);
  const name=el('input','placeSearch');name.placeholder=uiText('Name this place');name.maxLength=55;name.ariaLabel=uiText('Name this place');
  name.value=['Map centre','Current location'].includes(p.title)?'':p.title;
  const quick=el('div','chips');
  for(const v of ['Home','Work','School'])quick.append(btn(v,()=>name.value=v));
  const save=btn('Save place',()=>{
   if(!name.value.trim()){name.focus();return}
   const item={...clean(p),title:name.value.trim()};
   const i=places.findIndex(v=>id(v)===id(p));
   if(i>=0)places.splice(i,1);
   places.unshift(item);put('places',places);show('Saved');
  },'heart','primary');
  page.append(name,quick,el('p','hint',p.title+' · '+id(p)),save);
 }
 function saved(){
  header('Saved');
  page.append(btn('Add a place',()=>choose('Add a place',p=>storePlace(p,saved),saved),'plus','primary'));
  for(const [key,items,title] of [['places',places,'Places'],['journeys',journeys,'Journeys']]){
   section(title);
   const box=el('div','options');
   if(!items.length)box.append(el('p','hint',key==='places'?'Save home, work or a favourite stop to find it quickly.':'Save a journey in Plan to check its next departures here.'));
   items.forEach((p,i)=>{
    const row=el('div','savedRow');
    const open=btn(key==='places'?p.title:p.from.title+' → '+p.to.title,()=>{
     if(key==='places')move(p);
     else{from=p.from;to=p.to;when='';arriveBy=false;shown=[];show('Plan');search()}
    },key==='places'?'pin':'route','option');
    row.append(open);
    if(key==='places'){
     const go=btn('Plan',()=>{to=p;from=null;shown=[];show('Plan')},null,'minor');row.append(go);
    }
    const remove=btn('',()=>{items.splice(i,1);put(key,items);saved();toast('Removed from saved '+key)},'bin','round');remove.ariaLabel=uiText('Remove '+open.textContent);
    row.append(remove);box.append(row);
   });page.append(box);
  }
  page.append(el('p','hint','Stored only on this device.'));
 }
 function settings(){
  header('Settings');
  function options(title,key,values){
   section(title);
   const box=el('div','choices');
   for(const [value,label] of values){
    const b=btn(label,()=>{preferences[key]=value;put('settings',preferences);style();settings();page.querySelector('[data-value="'+value+'"]').focus()},null,'choice');
    b.dataset.value=value;b.setAttribute('aria-pressed',preferences[key]===value);box.append(b);
   }
   page.append(box);
  }
  options('Appearance','appearance',[['system','System'],['light','Light'],['dark','Dark']]);
  if($('#map').dataset.provider==='google')options('Map style','style',[['simple','Calm'],['detailed','Detailed'],['satellite','Satellite']]);
  else page.append(el('p','hint','OpenStreetMap is in use. More styles are available when Google Maps loads.'));
  options('Accent colour','accent',[['ocean','Ocean'],['plum','Plum'],['forest','Forest'],['trump','Trump'],['slate','Slate']]);
  section('Preferences');
  const box=el('div','options');
  for(const [key,text] of [['auto','Find my location on launch'],['stale','Show last known buses'],['direct','Direct journeys only']]){
   const line=el('label','toggle',text),input=el('input');input.type='checkbox';input.checked=preferences[key];input.setAttribute('role','switch');
   input.onchange=()=>{preferences[key]=input.checked;put('settings',preferences);apply();if(key==='direct')shown=[]};
   line.append(input);box.append(line);
  }
  page.append(box,el('p','hint','Grey markers show last known positions. Times use the UK local time zone.'));
  const supporter=window.webkit?.messageHandlers?.busmapSupporter;
  if(supporter){
   section('Supporter');
   const box=el('div','options');
   box.append(btn('Busmap Supporter',()=>supporter.postMessage({kind:'open'}),'heart','option'));
   page.append(box);
  }
  section('Versions');
  const native=window.busmapNativeApp;
  const appVersion=native?.version?native.version+' (build '+native.build+')':window.webkit?.messageHandlers?.busmapGO?'Available after an iOS app update':process('version',null)+' · web app';
  const versions=el('div','options'),appRow=el('p','versionRow'),serverRow=el('p','versionRow'),serverValue=el('strong','','Checking…');
  appRow.append(el('span','','App version'),el('strong','',appVersion));serverRow.append(el('span','','Server version'),serverValue);versions.append(appRow,serverRow);page.append(versions);
  serverVersionRequest??=fetch('/api/version',{cache:'no-store',signal:AbortSignal.timeout(5000)}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(data=>{if(!/^\d+\.\d+\.\d+$/.test(data.version))throw Error();return data.version}).finally(()=>serverVersionRequest=null);
  serverVersionRequest.then(version=>serverValue.textContent=version).catch(()=>serverValue.textContent='Unavailable · offline');
  const links=el('div','choices');
  for(const [label,path] of [['Support','support.html'],['Privacy policy','privacy.html']]){
   const link=el('a','choice',label);link.href='/'+path;link.target='_blank';link.rel='noopener';link.style.cssText='display:flex;align-items:center;justify-content:center;min-height:44px;text-decoration:none';links.append(link);
  }
  page.append(links,el('p','hint','By BenJS.uk · dev@benjs.uk · Data from BODS and Stagecoach'));
 }
 const dateValue=ms=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/London',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit'}).format(ms).replace(' ','T');
 function departurePicker(value,done,arrival=false){
  const initial=Date.now(),bounds=process('departureWindow',{now:initial});
  const min=dateValue(bounds.min).slice(0,10),max=dateValue(bounds.max).slice(0,10);
  const savedTime=value&&process('london',value);
  const starting=savedTime&&process('departureWindow',{now:initial,at:savedTime}).valid?value:dateValue(Math.ceil(initial/900000)*900000);
  let day=starting.slice(0,10),month=day.slice(0,7);
  const formatDay=new Intl.DateTimeFormat(document.documentElement.lang==='gd'?'gd-GB':'en-GB',{weekday:'long',day:'numeric',month:'long',year:'numeric',timeZone:'UTC'});
  const formatMonth=new Intl.DateTimeFormat(document.documentElement.lang==='gd'?'gd-GB':'en-GB',{month:'long',year:'numeric',timeZone:'UTC'});
  const dateKey=d=>d.toISOString().slice(0,10);
  const dateOnly=s=>new Date(s+'T00:00:00Z');
  const dialog=el('dialog','departureDialog'),title=el('h2','',arrival?'Arrival deadline':'Departure time');
  title.id='departure-title';dialog.setAttribute('aria-labelledby',title.id);
  const head=el('div','departureHead'),close=btn('',()=>dialog.close(),'close','round');
  close.ariaLabel=uiText(arrival?'Cancel arrival selection':'Cancel departure selection');head.append(title,close);dialog.append(head);
  const quick=el('div','departureQuick');
  const selectDay=key=>{day=key;month=day.slice(0,7);renderCalendar();validate()};
  const today=btn('Today',()=>selectDay(min),null,'minor');
  const tomorrowDate=dateOnly(min);tomorrowDate.setUTCDate(tomorrowDate.getUTCDate()+1);
  const tomorrow=btn('Tomorrow',()=>selectDay(dateKey(tomorrowDate)),null,'minor');
  quick.append(today,tomorrow);dialog.append(quick);
  const monthRow=el('div','calendarHeader'),monthLabel=el('strong','','');
  const moveMonth=delta=>{
   const d=dateOnly(month+'-01');d.setUTCMonth(d.getUTCMonth()+delta);month=dateKey(d).slice(0,7);renderCalendar();
  };
  const prev=btn('',()=>moveMonth(-1),'back','round'),next=btn('',()=>moveMonth(1),'arrow','round');
  prev.ariaLabel=uiText('Previous month');next.ariaLabel=uiText('Next month');monthLabel.setAttribute('aria-live','polite');
  monthRow.append(prev,monthLabel,next);dialog.append(monthRow);
  const grid=el('div','calendarGrid');grid.setAttribute('role','group');grid.setAttribute('aria-label',uiText(arrival?'Arrival date':'Departure date'));
  dialog.append(grid);
  const timeRow=el('div','departureTime');
  function timePart(label,initialValue,maximum){
   const group=el('div','timePart'),input=el('input','timeValue');
   input.type='text';input.inputMode='numeric';input.maxLength=2;input.value=initialValue;input.ariaLabel=label;
   const change=delta=>{
    const n=Number(input.value);
    input.value=String(((Number.isFinite(n)?n:0)+delta+maximum+1)%(maximum+1)).padStart(2,'0');validate();
   };
   const minus=btn('−',()=>change(-1),null,'timeAdjust'),plus=btn('+',()=>change(1),null,'timeAdjust');
   minus.ariaLabel='Decrease '+label.toLowerCase();plus.ariaLabel='Increase '+label.toLowerCase();
   input.oninput=()=>{input.value=input.value.replace(/\D/g,'');validate()};
   input.onblur=()=>{if(input.value)input.value=input.value.padStart(2,'0')};
   input.onkeydown=e=>{if(e.key==='ArrowUp'||e.key==='ArrowDown'){e.preventDefault();change(e.key==='ArrowUp'?1:-1)}};
   const controls=el('div','timeControls');controls.append(minus,input,plus);
   group.append(el('small','',label),controls);timeRow.append(group);return input;
  }
  const hour=timePart('Hour',starting.slice(11,13),23);
  const minute=timePart('Minute',starting.slice(14,16),59);
  dialog.append(el('p','departureLabel','Time · 24-hour UK time'),timeRow);
  const status=el('p','departureStatus');status.setAttribute('role','status');
  const confirm=btn(arrival?'Set arrival deadline':'Set departure time',()=>{const selected=validate();if(selected){dialog.close();done(selected)}},'check','primary');
  dialog.append(status,confirm);
  function validate(){
   const h=Number(hour.value),m=Number(minute.value);
   const selected=day+'T'+String(h).padStart(2,'0')+':'+String(m).padStart(2,'0');
   const at=hour.value&&minute.value&&h<=23&&m<=59?process('london',selected):null;
   const valid=at!=null&&process('departureWindow',{now:Date.now(),at}).valid;
   confirm.disabled=!valid;
   status.textContent=valid?formatDay.format(dateOnly(day))+' · '+selected.slice(11):'Choose a valid time within the next 28 days.';
   today.setAttribute('aria-pressed',String(day===min));tomorrow.setAttribute('aria-pressed',String(day===dateKey(tomorrowDate)));
   return valid?selected:null;
  }
  function renderCalendar(){
   const first=dateOnly(month+'-01'),offset=(first.getUTCDay()+6)%7;
   monthLabel.textContent=formatMonth.format(first);
   prev.disabled=month<=min.slice(0,7);next.disabled=month>=max.slice(0,7);
   grid.replaceChildren();
   for(const label of ['Mon','Tue','Wed','Thu','Fri','Sat','Sun'])grid.append(el('span','weekday',label));
   for(let i=0;i<offset;i++)grid.append(el('span',''));
   const count=new Date(Date.UTC(first.getUTCFullYear(),first.getUTCMonth()+1,0)).getUTCDate();
   for(let n=1;n<=count;n++){
    const key=month+'-'+String(n).padStart(2,'0');
    const cell=btn(String(n),()=>{selectDay(key);grid.querySelector('[data-day="'+key+'"]').focus({preventScroll:true})},null,'calendarDay');
    cell.dataset.day=key;cell.ariaLabel=formatDay.format(dateOnly(key));cell.disabled=key<min||key>max;cell.setAttribute('aria-pressed',String(key===day));
    if(key===min)cell.setAttribute('aria-current','date');
    grid.append(cell);
   }
  }
  renderCalendar();validate();
  dialog.addEventListener('close',()=>dialog.remove(),{once:true});
  page.append(dialog);dialog.showModal();
  grid.querySelector('[data-day="'+day+'"]')?.focus({preventScroll:true});
 }
 async function runPlan(){
  if(!planArgs)return null;
  sort=sort||'arrival';const ticket=++planCalculation;
  let answer;
  try{answer=await calculatePlan({...planArgs,sort})}
  catch{answer=process('plan',{...planArgs,sort})}
  if(ticket!==planCalculation)return null;
  planInfo=answer;shown=answer.routes;expanded=0;return answer;
 }
 function plan(){
  run++;
  const top=header('Plan a journey');
  const favourite=btn('',()=>{
   if(!from||!to){toast('Choose a start and destination first.');return}
   const i=journeys.findIndex(j=>id(j.from)===id(from)&&id(j.to)===id(to));
   if(i<0)journeys.unshift({from:clean(from),to:clean(to)});else journeys.splice(i,1);
   put('journeys',journeys);plan();toast(i<0?'Journey saved':'Journey removed');
  },'heart','round favourite');
  favourite.ariaLabel=uiText('Save journey');favourite.setAttribute('aria-pressed',!!(from&&to&&journeys.some(j=>id(j.from)===id(from)&&id(j.to)===id(to))));top.append(favourite);
  const pair=el('div','pair');
  for(const [key,p,label] of [['from',from,'From'],['to',to,'To']]){
   const b=btn('',()=>choose(label==='From'?'Start from':'Travel to',v=>{if(key==='from')from=v;else to=v;shown=[];plan()},plan),null,'endpoint');
   b.id=key;b.append(el('small','',label),el('span','',p?.title||(key==='from'?'Current location':'Where to?')));
   const row=el('div','endpointRow '+key+'Row');row.append(b);pair.append(row);
  }
  const swap=btn('',async()=>{
   if(!to&&!from)return;
   const ticket=++run;
   if(!from){
    try{const p=await current();if(ticket!==run)return;from=p}
    catch{toast('Choose your start point before swapping.');return}
   }
   [from,to]=[to,from];shown=[];plan()
  },'swap','round swap');swap.ariaLabel=uiText('Swap start and destination');pair.append(swap);
  page.append(pair);
  const modes=el('div','timingMode');modes.setAttribute('role','group');modes.setAttribute('aria-label',uiText('Journey time preference'));
  for(const [arrival,label] of [[false,'Leave after'],[true,'Arrive by']]){
   const mode=btn(label,()=>{if(arriveBy===arrival)return;arriveBy=arrival;if(arrival&&!when)when=dateValue(Math.ceil((Date.now()+3600000)/900000)*900000);shown=[];plan()},null,'modeChoice');
   mode.setAttribute('aria-pressed',String(arriveBy===arrival));modes.append(mode);
  }
  const timing=el('div','timing');
  if(!arriveBy){const now=btn('Leave now',()=>{when='';shown=[];plan()},'clock','minor');now.setAttribute('aria-pressed',!when);timing.append(now)}
  const later=btn(when?process('departureLabel',process('london',when)):(arriveBy?'Choose arrival time':'Leave later'),()=>departurePicker(when,selected=>{when=selected;shown=[];plan();$('#later').focus({preventScroll:true})},arriveBy),'clock','later');
  later.id='later';later.setAttribute('aria-pressed',String(!!when));later.setAttribute('aria-haspopup','dialog');
  timing.append(later);page.append(modes,timing);
  const submit=btn('Find journeys',search,'search','primary');submit.id='find';page.append(submit,el('div','results'));
  page.lastChild.id='results';page.lastChild.setAttribute('role','status');
  if(shown.length)results();
  if(!shown.length&&places.length){
   section('Saved destinations');const quick=el('div','options');for(const p of places.slice(0,4))quick.append(btn(p.title,()=>{to=p;plan()},'heart','option'));page.append(quick);
  }
  if(!shown.length&&!places.length&&presets.length){
   section('Popular in Inverness');const quick=el('div','options');
   for(const p of presets.slice(0,5))quick.append(btn(p.title,()=>{to=p;plan()},'pin','option'));page.append(quick);
  }
 }
 async function search(){
  if(!to){$('#to').click();return}
  const ticket=++run;
  const submit=$('#find'),result=$('#results');
  const at=when?process('london',when):Date.now();
  if(!at||!process('departureWindow',{now:Date.now(),at}).valid){toast('Choose a valid UK time in the next 28 days.');return}
  submit.disabled=true;result.textContent=uiText('Checking timetables…');
  try{
   if(!from||from.title==='Current location'){
    const p=await current().catch(()=>{throw Error('Choose a starting point or allow location access.')});
    if(ticket!==run)return;from=p;
   }
   if(to.title==='Current location'){
    const p=await current().catch(()=>{throw Error('Choose a destination or allow location access.')});
    if(ticket!==run)return;to=p;
   }
   if(id(from)===id(to))throw Error('Choose two different places.');
   const hubs=preferences.direct?[]:process('interchanges',{from,to});
   const query=async (p,wide=false)=>{
    const feedAt=arriveBy?Math.max(at-8*3600000,Date.now()-45*60000):at;
    const r=await fetch('/api/stops?lat='+p.lat.toFixed(5)+'&lng='+p.lng.toFixed(5)+'&at='+Math.floor(feedAt/60000)*60000+(wide?'&walk='+process('planningLimits',{}).maxWalkMetres:''));
    if(!r.ok)throw Error('Timetable unavailable. Try again shortly.');
    return r.json();
   };
   const route=process('walkRequest',{from,to});
   const walking=async()=>{
    if(!route)return null;
    const wait=Math.max(0,1000-(Date.now()-lastWalkRequest));
    if(wait)await new Promise(resolve=>setTimeout(resolve,wait));
    if(ticket!==run)return null;
    lastWalkRequest=Date.now();
    const r=await fetch(route,{signal:AbortSignal.timeout(8000),cache:'no-store'});
    if(!r.ok)throw Error('Walking route unavailable');
    return r.json();
   };
   const [a,b,c,w]=await Promise.allSettled([query(from,true),query(to,true),Promise.allSettled(hubs.map(p=>query(p))),walking()]);
   const busAvailable=a.status==='fulfilled'&&b.status==='fulfilled';
   const value=r=>r.status==='fulfilled'?r.value:null;
   if(ticket!==run)return;
   const fulfilledHubs=(value(c)||[]).flatMap((r,i)=>r.status==='fulfilled'?[[hubs[i],r.value]]:[]);
   const fromBoard=value(a),toBoard=value(b);
   if(busAvailable)await addPlanningCalls([from,to,...fulfilledHubs.map(([point])=>point)],
    [fromBoard,toBoard,...fulfilledHubs.map(([,board])=>board)]).catch(()=>{});
   if(ticket!==run)return;
   planArgs={from:fromBoard,to:toBoard,hubs:fulfilledHubs.map(([,board])=>board),direct:preferences.direct,at,now:Date.now(),arriveBy,walking:value(w),busAvailable};
   const answer=await runPlan();if(ticket!==run)return;
   if(!answer?.routes.length)throw Error(busAvailable?'No matching journeys found. Try a different departure time or nearby stop.':'Bus timetable and walking route unavailable. Try again shortly.');
   plan();requestAnimationFrame(()=>{
    const results=$('#results'),head=$('#page .pagehead');
    if(results&&head)page.scrollTo({top:results.offsetTop-head.offsetHeight,behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'auto':'smooth'});
   });
  }catch(e){if(ticket===run)setText(result,e.message)}
  finally{submit.disabled=false}
 }
 async function addPlanningCalls(places,boards){
  const lineKey=line=>String(line??'').toUpperCase().replace(/^(?:UK)?0*/,'');
  const targets=new Set(boards.slice(1).flatMap(board=>(board?.Stops?.Stop||[]).flatMap(stop=>(stop.BusTimesLines||[]).map(lineKey))));
  const arrivals=new Set((boards[1]?.Events?.Event||[]).map(event=>event.Trip?.TripId));
  const groups=new Map(),seen=new Set();
  for(const [index,board] of boards.entries()){
   if(index===1)continue;
   for(const event of board?.Events?.Event||[]){
    const ref=event.Trip?.TripId,service=event.Trip?.Service;
    if(!/^fb-\d{1,12}-\d{8}$/.test(ref||'')||!event.ScheduledDepartureTime||seen.has(ref)||arrivals.has(ref))continue;
    const line=lineKey(service?.ServiceNumber),operator=event.Trip.Operator;
    if(!targets.has(line)&&(targets.size||operator!=='FlixBus'))continue;
    seen.add(ref);
    const key=service?.ServiceId+'|'+event.Trip.DestinationBoard;
    if(!groups.has(key))groups.set(key,[]);
    groups.get(key).push({ref,time:Date.parse(event.ScheduledDepartureTime.value)});
   }
  }
  for(const group of groups.values())group.sort((a,b)=>a.time-b.time);
  const refs=[];
  for(let i=0;refs.length<12;i++){
   const round=[...groups.values()].flatMap(group=>group[i]?[group[i]]:[]).sort((a,b)=>a.time-b.time);
   if(!round.length)break;
   refs.push(...round.slice(0,12-refs.length).map(v=>v.ref));
  }
  if(!refs.length)return;
  const params=new URLSearchParams({trips:refs.join(','),points:places.map(p=>p.lat.toFixed(5)+','+p.lng.toFixed(5)).join(';')});
  const r=await fetch('/api/planning-calls?'+params,{signal:AbortSignal.timeout(5500)});
  if(!r.ok)return;
  const {boards:extra}=await r.json();
  for(const [index,data] of extra.entries()){
   const board=boards[index];
   if(!board)continue;
   const stops=new Map((board.Stops?.Stop||[]).map(s=>[s.StopLabel,s]));
   for(const stop of data.Stops.Stop)if(!stops.has(stop.StopLabel))stops.set(stop.StopLabel,stop);
   const events=board.Events?.Event||[];
   const lookup=new Map(events.map(e=>[e.StopLabel+'|'+e.Trip?.TripId,e]));
   for(const event of data.Events.Event){
    const old=lookup.get(event.StopLabel+'|'+event.Trip.TripId);
    if(old){
     const {ScheduledArrivalTime, ScheduledDepartureTime}=event;
     // Keep predictions from the live board while applying exact call permissions.
     if(ScheduledArrivalTime)old.ScheduledArrivalTime=ScheduledArrivalTime;
     if(ScheduledDepartureTime)old.ScheduledDepartureTime=ScheduledDepartureTime;
     else if(ScheduledArrivalTime?.StopActivity==='setDownOnly')delete old.ScheduledDepartureTime;
    }else events.push(event);
   }
   board.Stops={Stop:[...stops.values()]};
   board.Events={Event:events};
  }
 }
 function results(){
  const out=$('#results');out.replaceChildren(el('h2','',when?(arriveBy?'Arrive by · ':'Leave after · ')+process('departureLabel',process('london',when)):'Upcoming journeys'));
  const sortRow=el('div','sortRow');
  const sortLabel=el('label','','Sort by');sortLabel.htmlFor='sortSelect';
  const sortSelect=document.createElement('select');sortSelect.id='sortSelect';sortSelect.className='sortSelect';sortSelect.setAttribute('aria-label',uiText('Sort journeys'));
  for(const [key,label] of [['arrival',arriveBy?'Latest departure':'Soonest arrival'],['duration','Shortest journey'],['walking','Least walking'],['changes','Fewest changes']]){
   const opt=document.createElement('option');opt.value=key;opt.textContent=uiText(label);sortSelect.append(opt);
  }
  sortSelect.value=sort;
  sortSelect.addEventListener('change',async()=>{
   if(sortSelect.value===sort)return;
   sort=sortSelect.value;sortSelect.disabled=true;
   const answer=await runPlan();
   if(answer&&out.isConnected&&sortSelect.isConnected)results();
  });
  sortRow.append(sortLabel,sortSelect);
  out.append(sortRow);
  function selectResult(index){
   expanded=expanded===index?-1:index;
   for(const [j,card] of [...out.querySelectorAll('.itinerary')].entries()){
    const open=j===expanded,summary=card.querySelector('.tripSummary'),body=card.querySelector('.tripBody');
    summary.setAttribute('aria-expanded',String(open));body.inert=!open;body.setAttribute('aria-hidden',String(!open));card.classList.toggle('expanded',open);
   }
  }
  shown.forEach((r,i)=>{
   const card=el('article','itinerary'),b=btn('',()=>selectResult(i),null,'tripSummary');
   b.setAttribute('aria-expanded',String(i===expanded));b.setAttribute('aria-controls','trip-body-'+i);card.classList.toggle('expanded',i===expanded);
   const walk=r.mode==='walk';
   const title=el('span','');title.append(el('strong','',r.leave+' → '+r.finish),el('small','',r.duration+' min · '+(walk?(r.fastest?'Walk · Fastest':'Walk'):(r.legs.length>1?(r.legs.length-1)+' change'+(r.legs.length>2?'s':''):'Direct'))));
   b.append(title);
   if(walk){const badge=el('span','walkBadge');badge.append(icon('walk'));b.append(badge)}
   for(const l of r.legs){const badge=el('span','badge',l.line);badge.classList.toggle('council',l.operator==='Highland Council');styleServiceBadge(badge,l.line,l.operator);b.append(badge)}
   b.append(icon('arrow'));card.append(b);
   {
    const body=el('div','tripBody');body.id='trip-body-'+i;body.inert=i!==expanded;body.setAttribute('aria-hidden',String(i!==expanded));
    const trip=el('div','steps');
    trip.append(btn('Let’s go',()=>{const segments=process('mapSegments',{route:r,from,to,go:true});startGuide(process('guideSteps',{route:r,from,to}),segments)},'location','primary'));
    trip.append(btn('Share journey',()=>shareSteps(process('guideSteps',{route:r,from,to})),'share','minor'));
    trip.append(btn('Show journey on map',()=>{const segments=process('mapSegments',{route:r,from,to});show('Map');cancelLocate();showJourney(segments)},'map','primary'));
    const step=(sym,text,p)=>{
     const n=p?btn(text,()=>move(p),sym,'step'):el('div','step',text);
     if(!p)n.prepend(icon(sym));else n.append(icon('arrow'));trip.append(n);
    };
    if(walk)step('walk','Walk '+(r.distanceMetres<1000?Math.round(r.distanceMetres)+' m':(r.distanceMetres/1000).toFixed(1)+' km')+' · about '+r.duration+' min',to);
    if(r.walkIn)step('walk','Walk about '+r.walkIn+' min');
    r.legs.forEach((l,j)=>{
     if(j)step('clock',(r.changes?.[j-1]??r.change)+' min to change buses');
     step('bus',l.depart+' · '+l.from.title,l.from);
     trip.append(el('small','toward',(l.operator||'Bus')+' '+l.line+' towards '+l.destination+(l.operator==='Ember'?' · Check booking at ember.to':'')));
     step('stop',l.arrive+' · '+l.to.title,l.to);
    });
    if(r.walkOut)step('walk','Walk about '+r.walkOut+' min');
    body.append(trip);card.append(body);
   }
   out.append(card);
  });
  if(planInfo&&!planInfo.busAvailable)out.append(el('p','hint','Bus timetables unavailable. Walking can still be planned.'));
  if(planInfo&&!planInfo.walkingAvailable)out.append(el('p','hint','Walking route unavailable for this journey.'));
  out.append(el('p','hint','Scheduled UK times. Walking times are approximate. Some bus trips may be missing.'));
  if(shown.some(r=>r.mode==='walk')){
   const credit=el('p','hint','Walking routes · OSRM · © OpenStreetMap contributors. ');
   const fix=el('a','','Fix the map');fix.href='https://www.openstreetmap.org/';fix.target='_blank';fix.rel='noreferrer';credit.append(fix);out.append(credit);
  }
 }
 const actions=el('div','stopActions');$('#detail').append(actions);
 let guide,guideWatch,guideTimer,wakeLock,guidePosition,guideBuses=[],guideFetchAt=0,guideFetching=false,guideRefresh=null,guideFetchController=null,guideXml=new Map(),guideXmlLoading=new Set(),guideAutoSince=0,guideVoice=false,guideLastAlert='',guideRideIndex=-1,guideRideTotal=0;
 const nativeGO=window.webkit?.messageHandlers?.busmapGO;
 let restoringGuide=false,guideTracked=null;
 function sendNativeGO(kind,body={}){
  if(nativeGO)try{nativeGO.postMessage({kind,...body})}catch{}
 }
 let ignoreGuideClick=0,guideMotion,guideMinimized=false;
 const guideCard=el('section','goCard');guideCard.hidden=true;guideCard.setAttribute('aria-label',uiText('Active journey'));document.body.append(guideCard);
 const guidePill=btn('Resume GO',()=>setGuideMinimized(false),'route','goPill');
 guidePill.hidden=true;document.body.append(guidePill);
 function saveGuide(){
  try{storage?.setItem('active-guide',JSON.stringify({...guide,voice:guideVoice,minimized:guideMinimized}))}catch{}
 }
 function setGuideMinimized(minimized,{initial=false}={}){
  if(!guide||(!initial&&guideMinimized===minimized))return;
  guideMinimized=minimized;
  guideMotion?.cancel();
  guideCard.hidden=minimized;
  guidePill.hidden=!minimized;
  document.body.classList.toggle('go-active',!minimized);
  if(minimized){
   document.dispatchEvent(new CustomEvent('gofocus',{detail:null}));
   stopSelection();
   if(!initial)guidePill.focus({preventScroll:true});
  }else{
   stopSelection();
   if(!initial)show('Map');
   if(guide.steps[guide.index])showJourney(guide.segments,true);
   guideRefresh?.();
   if(!initial)guideCard.querySelector('.goGrab')?.focus({preventScroll:true});
  }
  if(guide.steps[guide.index])saveGuide();
 }
 function stopGuide(notify=true){guideMotion?.cancel();if(notify&&guide)sendNativeGO("end",{id:guide.id});document.body.classList.remove('go-active');document.dispatchEvent(new CustomEvent('gofocus',{detail:null}));stopSelection();document.dispatchEvent(new CustomEvent('followbus',{detail:null}));if(window.speechSynthesis)speechSynthesis.cancel();guide=null;guideRefresh=null;guideFetchController?.abort();guideFetchController=null;guideFetching=false;guideBuses=[];guideTracked=null;guidePosition=null;guideFetchAt=0;guideAutoSince=0;guideLastAlert='';guideRideIndex=-1;guideRideTotal=0;guideMinimized=false;guidePill.hidden=true;guideCard.hidden=true;guideCard.classList.remove('expanded');if(guideWatch!==undefined)navigator.geolocation?.clearWatch(guideWatch);guideWatch=undefined;clearInterval(guideTimer);wakeLock?.release();wakeLock=null;try{storage?.removeItem('active-guide')}catch{};if(notify&&pendingSharedLink){pendingSharedLink=false;setTimeout(openSharedLink,0)}}
 function setGuideExpanded(expanded){
  if(guideCard.classList.contains('expanded')===expanded)return;
  guideMotion?.cancel();const before=guideCard.getBoundingClientRect().height;
  guideCard.classList.toggle('expanded',expanded);
  const grab=guideCard.querySelector('.goGrab');if(grab){grab.setAttribute('aria-expanded',String(expanded));setText(grab,expanded?'Collapse journey':'Expand journey')}
  if(!expanded)guideCard.scrollTop=0;else guideRefresh?.();
  const bounds=guideCard.getBoundingClientRect(),after=bounds.height;
  document.dispatchEvent(new CustomEvent('mapsheetlayout',{detail:{top:bounds.top}}));
  if(Math.abs(after-before)>1&&!matchMedia('(prefers-reduced-motion: reduce)').matches)guideMotion=guideCard.animate([{height:before+'px'},{height:after+'px'}],{duration:260,easing:'cubic-bezier(.22,.78,.2,1)'});
 }
 let guideDrag=null,guideDragFrame=0;
 guideCard.addEventListener('pointerdown',e=>{
  if(!e.isPrimary||e.button!==0||guideCard.classList.contains('expanded')&&!e.target.closest('.goGrab,.goHeading'))return;
  guideMotion?.cancel();guideDrag={id:e.pointerId,x:e.clientX,y:e.clientY,moved:false};
 });
 guideCard.addEventListener('pointermove',e=>{
  if(guideDrag?.id!==e.pointerId)return;
  const dy=e.clientY-guideDrag.y,dx=e.clientX-guideDrag.x;
  if(Math.abs(dy)<=Math.abs(dx)||Math.abs(dy)<7)return;
  e.preventDefault();guideDrag.moved=true;guideCard.setPointerCapture(e.pointerId);guideCard.classList.add('dragging');
  if(guideDragFrame||matchMedia('(prefers-reduced-motion: reduce)').matches)return;
  guideDragFrame=requestAnimationFrame(()=>{guideDragFrame=0;if(guideDrag)guideCard.style.transform='translate3d(0,'+(Math.max(-120,Math.min(120,dy))*.45)+'px,0)'});
 });
 function finishGuideDrag(e){
  if(guideDrag?.id!==e.pointerId)return;
  const dy=e.clientY-guideDrag.y,dx=e.clientX-guideDrag.x,moved=guideDrag.moved;guideDrag=null;
  cancelAnimationFrame(guideDragFrame);guideDragFrame=0;guideCard.classList.remove('dragging');guideCard.style.transform='';
  if(moved)ignoreGuideClick=performance.now()+350;
  if(e.type==='pointerup'&&Math.abs(dy)>32&&Math.abs(dy)>Math.abs(dx))setGuideExpanded(dy<0);
 }
 guideCard.addEventListener('pointerup',finishGuideDrag);guideCard.addEventListener('pointercancel',finishGuideDrag);
 // In the expanded sheet, hand a downward swipe back to the sheet when the
 // scroll view is already at its top edge. Otherwise iOS keeps the gesture
 // and rubber-bands instead of letting the card collapse.
 let guideTopSwipe=null;
 guideCard.addEventListener('touchstart',e=>{
  if(!guideCard.classList.contains('expanded')||e.touches.length!==1||guideCard.scrollTop>1)return;
  const touch=e.touches[0];guideTopSwipe={x:touch.clientX,y:touch.clientY,pull:false,dy:0,dx:0};
 },{passive:true});
 guideCard.addEventListener('touchmove',e=>{
  if(!guideTopSwipe||e.touches.length!==1)return;
  const touch=e.touches[0],dy=touch.clientY-guideTopSwipe.y,dx=touch.clientX-guideTopSwipe.x;guideTopSwipe.dy=dy;guideTopSwipe.dx=dx;
  if(Math.abs(dy)<8||Math.abs(dy)<Math.abs(dx))return;
  if(dy>0&&guideCard.scrollTop<=1){guideTopSwipe.pull=true;if(e.cancelable)e.preventDefault();}
  else if(dy<0||guideCard.scrollTop>1)guideTopSwipe=null;
 },{passive:false});
 guideCard.addEventListener('touchend',e=>{
  if(!guideTopSwipe)return;
  const {dy,dx,pull}=guideTopSwipe;guideTopSwipe=null;
  if(pull&&dy>48&&dy>Math.abs(dx)){ignoreGuideClick=performance.now()+350;setGuideExpanded(false);}
 },{passive:true});
 guideCard.addEventListener('touchcancel',()=>{guideTopSwipe=null},{passive:true});
 guideCard.addEventListener('click',e=>{if(e.detail&&performance.now()<ignoreGuideClick){e.preventDefault();e.stopImmediatePropagation()}},true);
 function drawGuide(){
  if(!guide)return;const step=guide.steps[guide.index];guideCard.replaceChildren();
  if(step?.line){const [background,foreground]=serviceBadgePalette(step.line,step.operator);guideCard.style.setProperty('--ink',background);guideCard.style.setProperty('--inkText',foreground);}else{guideCard.style.removeProperty('--ink');guideCard.style.removeProperty('--inkText');}
  const grab=btn(guideCard.classList.contains('expanded')?'Collapse journey':'Expand journey',()=>{if(performance.now()>ignoreGuideClick)setGuideExpanded(!guideCard.classList.contains('expanded'))},'','goGrab');
  grab.setAttribute('aria-expanded',String(guideCard.classList.contains('expanded')));
  guideCard.append(grab);
  setText(guidePill.lastChild,step?'Resume GO':'Journey complete');
  if(!step){sendNativeGO('end',{id:guide.id});try{storage?.removeItem('active-guide')}catch{};const done=el('div','goDone'),badge=el('span','goDoneBadge');badge.append(icon('check'));done.append(badge,el('strong','goDoneTitle','You made it!'),el('p','goDoneText','That’s the whole journey. See you next time.'));guideCard.append(done,btn('Finish journey',()=>stopGuide(),'check','goFinish'));return}
  const end=btn('',()=>{if(confirm(uiText('End this active journey?')))stopGuide()},'close','round');end.setAttribute('aria-label',uiText('End journey'));
  const top=el('div','goTop'),tools=el('div','goTop');const share=btn('',()=>shareSteps(guide.steps),'share','round');share.ariaLabel=uiText('Share journey');const minimize=btn('',()=>setGuideMinimized(true),'minus','round');minimize.ariaLabel=uiText('Minimise GO');minimize.title=uiText('Minimise GO');tools.append(share,minimize,end);top.append(el('small','goKicker','Step '+(guide.index+1)+' of '+guide.steps.length+(step.line?' · Line '+step.line:'')),tools);guideCard.append(top);
  const title=el('strong','goTitle',step.title);title.setAttribute('aria-live','polite');const heading=el('div','goHeading');heading.append(title,el('p','goDetail',step.detail));guideCard.append(heading);
  if(step.tripId){
   const vehicle=btn('',()=>{if(!guideTracked)return;show('Map');map.panTo([guideTracked.lat,guideTracked.lng]);},null,'goVehicle');
   vehicle.append(el('span','badge',step.line||'Bus'),el('span','goVehicleStatus','Finding your bus…'),icon('location'));
   guideCard.append(vehicle);
  }
  const hint=el('p','goHint',guide.hint||'Tracking your journey…');guideCard.append(hint);
  const progress=el('div','goProgress'),bar=el('i','');bar.style.width=Math.max(0,Math.round(guide.index/guide.steps.length*100))+'%';progress.append(bar);guideCard.append(progress);
  const stats=el('div','goStats');for(const [key,label] of [['etaMinutes',step.mode==='ride'?'Arriving':'Bus arrives'],['stopsLeft','Stops left'],['delayMinutes','Delay'],['currentStop','Now at'],['nextStop','Next']]){const box=el('div','');box.append(el('small','',label),el('strong','goStat-'+key,'—'));stats.append(box)}guideCard.append(stats);
  const onward=el('div','goNext');
  const nextBoards=guide.steps.slice(guide.index+1).filter(s=>s.mode==='board').slice(0,2);
  if(nextBoards.length)onward.append(el('small','','Next in your journey'),...nextBoards.map(s=>el('strong','',s.title+' · '+s.point.title)));
  guideCard.append(onward);
  const timeline=el('ol','goTimeline');guide.steps.forEach((s,i)=>{const item=el('li',i===guide.index?'current':i<guide.index?'done':'');item.dataset.guideStep=i;item.append(el('strong','',s.title),el('small','',s.detail||s.point?.title||''));if(s.mode==='ride'){const stops=el('ol','goStops');stops.ariaLabel='Stops on '+(s.line||'this bus');stops.append(el('li','hint','Loading stops…'));item.append(stops)}item.setAttribute('aria-current',i===guide.index?'step':'false');timeline.append(item)});guideCard.append(timeline);
  const actions=el('div','goActions');if(guide.index)actions.append(btn('Back',()=>{guide.index--;guide.hint='';drawGuide()},'back'));
  actions.append(btn(step.action,()=>{guide.index++;guide.hint='';drawGuide()},'check','primary'),btn('Map',()=>{show('Map');const p=step.point;if(p?.lat&&p?.lng)map.panTo([p.lat,p.lng])},'map'));guideCard.insertBefore(actions,onward);
  saveGuide();
  sendNativeGO('sync',{id:guide.id,steps:guide.steps,index:guide.index,voice:guideVoice,restore:restoringGuide});
  restoringGuide=false;
 }
 window.addEventListener('busmap-native-go',event=>{
  const state=event.detail;
  if(!guide||state?.id!==guide.id||!Number.isInteger(state.index)||state.index<=guide.index||state.index>guide.steps.length)return;
  guide.index=state.index;guide.hint='';guideAutoSince=0;drawGuide();
 });
 document.addEventListener('visibilitychange',()=>{if(!document.hidden){sendNativeGO('ready',{empty:!guide&&!sharedWatcher});guideFetchAt=0;guideRefresh?.();}});
 const guideRouteFailures=new Map(),guideTimelineModels=new Map();
 function requestGuideRoute(step){
  const ref=step.routeRef;
  if(!ref||guideXml.has(ref)||guideXmlLoading.has(ref)||guideXmlLoading.size>=2||Date.now()-(guideRouteFailures.get(ref)||0)<30000||new URLSearchParams(location.search).has('demo'))return;
  const key=ref.split('/').pop().replace(/\.kml$/,'');
  if(!/^(?:[a-f0-9-]{36}|sc-[A-Za-z0-9_~.-]+|hc-[a-f0-9-]+|cl-\d{1,10}-\d{13}|fb-\d{1,12}-\d{8}|ember-[A-Za-z0-9_-]+)$/.test(key))return;
  guideXmlLoading.add(ref);
  fetch('/api/journey/'+key,{signal:AbortSignal.timeout(12000)}).then(r=>{if(!r.ok)throw Error();return r.text()}).then(xml=>{
   if(guideXml.size>=24){const oldest=guideXml.keys().next().value;guideXml.delete(oldest);guideTimelineModels.delete(oldest)}
   guideXml.set(ref,xml);guideRouteFailures.delete(ref);
  }).catch(()=>{if(guideRouteFailures.size>=24)guideRouteFailures.delete(guideRouteFailures.keys().next().value);guideRouteFailures.set(ref,Date.now())}).finally(()=>{guideXmlLoading.delete(ref);guideRefresh?.()});
 }
 function refreshGuideTimeline(buses){
  if(document.hidden||guideMinimized||!guideCard.classList.contains('expanded'))return;
  const routes={};
  for(const step of guide.steps){
   if(step.mode!=='ride')continue;
   requestGuideRoute(step);
   const xml=guideXml.get(step.routeRef);if(!xml)continue;
   const vehicle=process('guideBus',{step,buses}),candidate=vehicle?.trip||vehicle||{},time=Number(candidate.lastSeenAtTelemetrySource);
   const trip=Number.isFinite(time)&&Date.now()-time<90000&&Date.now()>=time-10000&&Math.abs(Number(step.at)-Date.now())<12*3600000?candidate:{},stamp=trip.lastSeenAtTelemetrySource||0;
   let memo=guideTimelineModels.get(step.routeRef);
   if(!memo||memo.xml!==xml||memo.stamp!==stamp){memo={xml,stamp,route:process('journey',{trip,xml})};guideTimelineModels.set(step.routeRef,memo)}
   routes[step.routeRef]=memo.route;
  }
  const result=process('guideTimeline',{steps:guide.steps,index:guide.index,routes,buses});
  for(const [index,step] of guide.steps.entries()){
   if(step.mode!=='ride')continue;
   const list=guideCard.querySelector('[data-guide-step="'+index+'"] .goStops');if(!list)continue;
   const stops=result.rides.find(r=>r.step===index)?.stops;
   if(!stops?.length){delete list.dataset.stops;const message=uiText(guideXmlLoading.has(step.routeRef)?'Loading stops…':'Stop list unavailable');if(list.textContent!==message)list.replaceChildren(el('li','hint',message));continue}
   const key=stops.map(s=>s.key+':'+s.name).join('|');
   if(list.dataset.stops!==key){list.dataset.stops=key;list.replaceChildren(...stops.map(stop=>{const item=el('li');item.append(el('strong','',stop.name),el('small'));return item}))}
   stops.forEach((stop,i)=>{const item=list.children[i];item.classList.toggle('done',stop.passed);item.classList.toggle('current',stop.current);const current=stop.current?'step':'false';if(item.getAttribute('aria-current')!==current)item.setAttribute('aria-current',current);setText(item.querySelector('small'),stop.time||'Time unavailable')});
  }
 }
 function startGuide(steps,segments,index=0,id=null,voice=false,minimized=false){pendingSharedLink=false;if(location.hash.startsWith('#journey='))history.replaceState(null,'',location.pathname+location.search);stopShared();stopGuide(!id);if(id)guideVoice=voice;restoringGuide=!!id;guide={id:id||crypto.randomUUID(),steps,index,hint:'',segments};show('Map');cancelLocate();setGuideMinimized(minimized,{initial:true});drawGuide();

  navigator.wakeLock?.request('screen').then(lock=>wakeLock=lock).catch(()=>{});
  const refresh=()=>{if(!guide)return;const step=guide.steps[guide.index];if(!step)return;
   const buses=[...guideBuses,...cache.buses.values()];
   const tracked=process('guideBus',{step,buses});
   guideTracked=tracked;
   const vehicle=guideCard.querySelector('.goVehicle');
   if(vehicle){
    vehicle.disabled=!tracked;
    const stamp=Number((tracked?.trip||tracked)?.lastSeenAtTelemetrySource),age=Number.isFinite(stamp)?Math.max(0,Math.floor((Date.now()-stamp)/1000)):null;
    const live=tracked&&!busPositionIsStale(tracked.trip||tracked,Date.now());
    const text=busLocationLabel(live?tracked:null)+(live&&age!==null?(age<5?' · as of just now':' · as of '+age+'s ago'):'');
    const label=vehicle.querySelector('.goVehicleStatus');setText(label,text);
    const badge=vehicle.querySelector('.badge');styleServiceBadge(badge,step.line,step.operator);
   }
   requestGuideRoute(step);
   if(step.tripId&&!guideFetching&&Date.now()-guideFetchAt>=3000&&!new URLSearchParams(location.search).has('demo')){
    const matched=tracked,trip=matched?.trip||matched,point=trip?{lat:Number(trip.latitude),lng:Number(trip.longitude)}:step.boardingPoint||step.point;
    if(Number.isFinite(point?.lat)&&Number.isFinite(point?.lng)){
     guideFetching=true;guideFetchAt=Date.now();const active=guide;const controller=new AbortController();guideFetchController=controller;const timeout=setTimeout(()=>controller.abort(),10000);
     fetch('/api/buses?lat='+point.lat+'&lng='+point.lng+'&go=1',{cache:'no-store',signal:controller.signal}).then(r=>{if(!r.ok)throw Error();return r.json()}).then(data=>{if(guide===active){guideBuses=process('buses',data).pins;sendNativeGO('telemetry',{id:active.id,buses:guideBuses.map(p=>p.trip||p)});refresh();}}).catch(()=>{}).finally(()=>{clearTimeout(timeout);if(guideFetchController===controller){guideFetchController=null;guideFetching=false;}});
    }
   }
   if(step.mode==='board'||step.mode==='walk'){
    const departures=[...cache.stops.values()].filter(p=>Math.hypot(p.lat-step.point.lat,(p.lng-step.point.lng)*.54)<.0007).flatMap(p=>p.departures||[]).filter(d=>d.line===step.line&&d.tripId!==step.tripId&&(d.expected||d.scheduled)>Date.now()&&(!step.destination||d.destination===step.destination)).sort((a,b)=>(a.expected||a.scheduled)-(b.expected||b.scheduled)).slice(0,3);
    const onward=guideCard.querySelector('.goNext');if(onward&&departures.length){const text='Later departures · '+departures.map(d=>Math.max(0,Math.ceil(((d.expected||d.scheduled)-Date.now())/60000))+' min').join(' · ');setText(onward,text);}
   }
   if(guideRideIndex!==guide.index){guideRideIndex=guide.index;guideRideTotal=0;}
   const status=process('guideStatus',{step,steps:guide.steps,index:guide.index,rideTotal:guideRideTotal,buses,xml:guideXml.get(step.routeRef),position:guidePosition,now:Date.now()});guide.hint=status.hint;
   if(!guideMinimized&&tracked){const trip=tracked.trip||tracked;document.dispatchEvent(new CustomEvent('gofocus',{detail:{id:tracked.id,lat:Number(trip.latitude),lng:Number(trip.longitude),riding:step.mode==='ride',waiting:status.waitingAtStop===true,pin:tracked}}));}else if(!guideMinimized)document.dispatchEvent(new CustomEvent('gofocus',{detail:null}));
   const hint=guideCard.querySelector('.goHint');if(hint)setText(hint,status.hint);
   const title=guideCard.querySelector('.goTitle');if(title)setText(title,status.headline||step.title);
   const detail=guideCard.querySelector('.goDetail');if(detail){const text=status.connectionRisk?'Connection at risk · check your next bus':typeof status.destinationArrival==='string'?'Arriving around '+status.destinationArrival:step.detail;setText(detail,text);}
   for(const key of ['currentStop','nextStop','stopsLeft','etaMinutes','delayMinutes']){const node=guideCard.querySelector('.goStat-'+key);if(node){let value=status[key]??'—';if(key==='etaMinutes'&&value!=='—'){value+=' min';setText(node.parentElement.querySelector('small'),(step.mode==='ride'?'Arriving':'Bus arrives')+(status.etaSource==='Scheduled'?' · scheduled':''));}if(key==='delayMinutes'){value=value==='—'?'Unknown':value===0?'On time':Math.abs(value)+' min '+(value>0?'late':'early');node.parentElement.classList.toggle('is-late',status.delayMinutes>0);node.parentElement.classList.toggle('is-early',status.delayMinutes<0);}setText(node,value);}}
   refreshGuideTimeline(buses);
   guideRideTotal=status.rideTotal??guideRideTotal;
   const progressBar=guideCard.querySelector('.goProgress i');
   if(progressBar&&Number.isFinite(status.journeyProgress)){
    const width=Math.round(status.journeyProgress*100)+'%';
    if(progressBar.style.width!==width)progressBar.style.width=width;
   }
   if(status.autoAdvance){if(!guideAutoSince)guideAutoSince=Date.now();if(Date.now()-guideAutoSince>6000){guide.index++;guideAutoSince=0;drawGuide();}}else guideAutoSince=0;
  };guideRefresh=refresh;guideTimer=setInterval(refresh,1000);refresh();
  if(navigator.geolocation)guideWatch=navigator.geolocation.watchPosition(({coords:c})=>{guidePosition={lat:c.latitude,lng:c.longitude,accuracy:c.accuracy,speed:c.speed,time:Date.now()};document.dispatchEvent(new CustomEvent('goposition',{detail:guidePosition}));refresh()},()=>{guidePosition=null;refresh()},{enableHighAccuracy:true,maximumAge:0,timeout:15000});
 }
 const sharedLinkCache=new Map();
 async function shareSteps(steps){
  const journey=process('sharedJourney',{v:1,steps});
  if(journey.error||!Array.isArray(journey.steps)||!journey.steps.length){toast('This journey needs confirmed times before it can be shared');return}
  const payload=JSON.stringify({v:1,steps:journey.steps});
  let id=sharedLinkCache.get(payload);
  if(!id)try{
   toast('Creating journey link…');
   const response=await fetch('/api/shared-journeys',{method:'POST',headers:{'Content-Type':'application/json'},body:payload,signal:AbortSignal.timeout(10000)});
   const result=await response.json();if(!response.ok)throw Error(result.error||'Unable to create journey link');
   if(!/^[0-9a-f-]{36}$/.test(result.id))throw Error('Unable to create journey link');
   id=result.id;if(sharedLinkCache.size>=20)sharedLinkCache.delete(sharedLinkCache.keys().next().value);sharedLinkCache.set(payload,id);
  }catch(error){toast(error.message==='The operation was aborted due to timeout'?'Sharing timed out. Please try again.':error.message||'Unable to create journey link. Please try again.');return}
  const url=location.origin+'/' +(new URLSearchParams(location.search).has('demo')?'?demo':'')+'#journey='+id;
  if(window.busmapNativeShare&&nativeGO)try{nativeGO.postMessage({kind:'share',url});return}catch{}
  if(navigator.share)try{await navigator.share({title:'Follow my journey · Busmap',text:'See my expected journey progress and arrival time.',url});return}catch(error){if(error.name==='AbortError')return}
  try{await navigator.clipboard.writeText(url);toast('Journey link copied · includes your route, not live phone location');return}catch{}
  const dialog=el('dialog','shareDialog'),title=el('h2','','Share this journey'),field=el('textarea');
  title.id='shareLinkTitle';dialog.setAttribute('aria-labelledby',title.id);field.value=url;field.readOnly=true;field.ariaLabel=uiText('Journey link');
  dialog.append(title,el('p','','This link includes journey locations and times. Progress is estimated from buses and timetables.'),field,btn('Close',()=>{dialog.close();dialog.remove()},'close','primary'));
  document.body.append(dialog);dialog.addEventListener('close',()=>dialog.remove(),{once:true});dialog.showModal();field.focus();field.select();
 }
 function stopShared(clear=true){
  if(!sharedWatcher)return;
  sharedWatcher.controller?.abort();clearInterval(sharedTimer);sharedTimer=null;
  sharedWatcher.card.remove();sharedWatcher=null;document.body.classList.remove('shared-active');
  document.dispatchEvent(new CustomEvent('sharedposition',{detail:null}));stopSelection();
  if(clear&&location.hash.startsWith('#journey='))history.replaceState(null,'',location.pathname+location.search);
 }
 async function openSharedLink(){
  if(!location.hash.startsWith('#journey='))return;
  if(guide){pendingSharedLink=true;toast('End GO to view this shared journey');return}
  let journey;
  try{
   const hash=location.hash,encoded=hash.slice(9);
   let snapshot;
   if(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(encoded)){
    try{
     const response=await fetch('/api/shared-journeys/'+encoded,{cache:'no-store',signal:AbortSignal.timeout(10000)});
     snapshot=await response.json();if(!response.ok)throw Error(snapshot.error||'Unable to open journey link');
    }catch(error){if(location.hash===hash)toast(error.message||'Unable to open journey link. Please try again.');return}
    if(location.hash!==hash||guide)return;
   }else{
    if(encoded.length>32000||!/^[A-Za-z0-9_-]+$/.test(encoded))throw Error();
    const binary=atob(encoded.replaceAll('-','+').replaceAll('_','/'));
    snapshot=JSON.parse(new TextDecoder('utf-8',{fatal:true}).decode(Uint8Array.from(binary,c=>c.charCodeAt(0))));
   }
   journey=process('sharedJourney',snapshot);
   if(journey.error||!Array.isArray(journey.steps)||!Array.isArray(journey.segments))throw Error();
   if(encoded.length===36)sharedLinkCache.set(JSON.stringify({v:1,steps:journey.steps}),encoded);
  }catch{toast('This journey link is invalid or unsupported');history.replaceState(null,'',location.pathname+location.search);return}
  stopShared(false);show('Map');cancelLocate();
  const card=el('section','goCard sharedCard');card.setAttribute('aria-label',uiText('Shared journey tracking'));
  const watcher={journey,card,id:crypto.randomUUID(),buses:[],geometry:{},xmls:{},routes:{},routeStamps:{},hasBus:journey.steps.some(s=>s.mode==='ride'),pending:false,lastPoll:0,position:null};sharedWatcher=watcher;
  let ignoreSharedClick=0;
  const grab=btn('Expand shared journey',()=>{if(performance.now()<ignoreSharedClick)return;const expanded=card.classList.toggle('expanded');grab.setAttribute('aria-expanded',String(expanded));grab.ariaLabel=uiText(expanded?'Collapse shared journey':'Expand shared journey')},null,'goGrab');grab.setAttribute('aria-expanded','false');
  let touch;
  grab.onpointerdown=e=>{touch={id:e.pointerId,y:e.clientY};grab.setPointerCapture(e.pointerId)};
  grab.onpointerup=e=>{if(touch?.id!==e.pointerId)return;const dy=e.clientY-touch.y;touch=null;if(Math.abs(dy)>30){ignoreSharedClick=performance.now()+400;card.classList.toggle('expanded',dy<0);grab.setAttribute('aria-expanded',String(dy<0));}};
  grab.onpointercancel=()=>touch=null;
  const top=el('div','goTop'),tools=el('div','goTop'),share=btn('',()=>shareSteps(journey.steps),'share','round'),close=btn('',()=>stopShared(),'close','round');share.ariaLabel=uiText('Share journey');close.ariaLabel=uiText('Close shared journey');tools.append(share,close);top.append(el('small','goKicker','Shared journey'),tools);
  const title=el('strong','goTitle','Following the journey'),eta=el('p','goDetail'),hint=el('p','goHint'),progress=el('div','goProgress'),bar=el('i');progress.append(bar);
  eta.setAttribute('aria-live','polite');eta.setAttribute('aria-atomic','true');
  const controls=el('div','goActions');controls.append(btn('Expected position',()=>{if(watcher.position)map.panTo(watcher.position)},'location'),btn('Take this journey',()=>{const steps=journey.steps,segments=journey.segments;stopShared();startGuide(steps,segments,watcher.state?.index||0)},'route','primary'));
  const timeline=el('ol','goTimeline');
  journey.steps.forEach(s=>{const row=el('li');row.append(el('strong','',s.title),el('small','',process('departureLabel',s.at)));timeline.append(row)});
  card.append(grab,top,title,eta,hint,progress,controls,el('p','sharedPrivacy','Expected progress from live buses and schedules · not the traveller’s live phone location'),timeline);
  document.body.append(card);document.body.classList.add('shared-active');
  const dateFormat=new Intl.DateTimeFormat(document.documentElement.lang==='gd'?'gd-GB':'en-GB',{timeZone:'Europe/London',weekday:'short',day:'numeric',month:'short',year:'numeric'});
  const clockFormat=new Intl.DateTimeFormat(document.documentElement.lang==='gd'?'gd-GB':'en-GB',{timeZone:'Europe/London',hour:'2-digit',minute:'2-digit'}),clock=ms=>clockFormat.format(ms);
  const refresh=()=>{
   if(sharedWatcher!==watcher||document.hidden)return;
   for(const step of journey.steps){
    const ref=step.routeRef,xml=watcher.xmls[ref];if(step.mode!=='ride'||!xml)continue;
    const tracked=process('guideBus',{step,buses:watcher.buses}),trip=tracked?.trip||tracked||{};
    const stamp=String(trip.lastSeenAtTelemetrySource||'schedule');
    if(watcher.routeStamps[ref]!==stamp){
     const route=process('journey',{trip,xml});watcher.routes[ref]={rows:route.rows,next:route.next};watcher.routeStamps[ref]=stamp;
    }
   }
   const state=process('sharedJourneyStatus',{journey,now:Date.now(),buses:watcher.buses,geometry:watcher.geometry,routes:watcher.routes});
   const step=state.step;if(!step)return;watcher.state=state;setText(top.firstChild,'Shared journey · '+dateFormat.format(state.intervals[0].start));
   setText(title,state.complete?'Expected arrival reached':state.upcoming?'Journey starts '+clock(state.intervals[0].start):step.mode==='board'?'Waiting for the '+(step.line||'bus'):step.title);
   setText(eta,state.connectionRisk?'Connection at risk · arrival needs checking':state.complete?'Expected arrival '+clock(state.arrivalAt):state.upcoming&&state.intervals[0].start-Date.now()>21600000?'Arriving '+process('departureLabel',state.arrivalAt):'Arriving around '+clock(state.arrivalAt)+' · '+state.etaMinutes+' min');
   setText(hint,(state.position?state.positionSource:'Route position unavailable')+' · '+(state.complete?'expected destination':state.source==='Scheduled'?'timetable ETA':state.source+' ETA')+(state.asOf?' · as of '+clock(state.asOf):''));
   const width=Math.round(state.progress*100)+'%';if(bar.style.width!==width)bar.style.width=width;
   [...timeline.children].forEach((row,i)=>{row.className=i===state.index?'current':i<state.index?'done':'';row.setAttribute('aria-current',i===state.index?'step':'false');const interval=state.intervals[i],text=(interval.source==='Scheduled'?'Scheduled ':'Expected ')+clock(interval.end);setText(row.lastChild,text);});
   watcher.position=state.position;controls.firstChild.disabled=!state.position;
   document.dispatchEvent(new CustomEvent('sharedposition',{detail:state.position?{point:state.position,label:state.positionSource}:null}));
   if(watcher.hasBus&&!watcher.pending&&!state.complete&&(!state.upcoming||state.intervals[0].start-Date.now()<7200000)&&Date.now()-watcher.lastPoll>=5000){
    watcher.lastPoll=Date.now();watcher.pending=true;
    const point=state.position||[step.point.lat,step.point.lng];
    const controller=new AbortController();watcher.controller=controller;const timeout=setTimeout(()=>controller.abort(),10000);
    fetch('/api/buses?lat='+point[0].toFixed(4)+'&lng='+point[1].toFixed(4)+'&go=1',{cache:'no-store',signal:controller.signal})
     .then(r=>{if(!r.ok)throw Error();return r.json()}).then(data=>{if(sharedWatcher===watcher){watcher.buses=process('sharedJourneyVehicles',{journey,buses:process('buses',data).pins});document.dispatchEvent(new CustomEvent('sharedvehicles',{detail:watcher.buses}));refresh()}})
     .catch(()=>{}).finally(()=>{clearTimeout(timeout);watcher.pending=false;});
   }
  };
  watcher.refresh=refresh;sharedTimer=setInterval(refresh,1000);
  showJourney(journey.segments.map(s=>({...s,sharedId:watcher.id})),false);refresh();
 }
 document.addEventListener('sharedgeometry',({detail:d})=>{
  const watcher=sharedWatcher;if(!watcher||d.id!==watcher.id)return;
  watcher.geometry[d.stepIndex]=d.line;
  const step=watcher.journey.steps[d.stepIndex];if(d.xml&&step?.routeRef)watcher.xmls[step.routeRef]=d.xml;
  watcher.refresh();
 });
 window.addEventListener('hashchange',()=>{if(location.hash.startsWith('#journey='))openSharedLink();else stopShared(false)});
 document.addEventListener('visibilitychange',()=>{if(!document.hidden&&sharedWatcher){sharedWatcher.lastPoll=0;sharedWatcher.refresh()}});

 if(location.hash.startsWith('#journey='))setTimeout(openSharedLink,0);else try{const saved=JSON.parse(storage?.getItem('active-guide')||'null');if(saved?.steps?.length&&Array.isArray(saved.segments)&&saved.index<saved.steps.length)setTimeout(()=>startGuide(saved.steps,saved.segments,saved.index,saved.id||crypto.randomUUID(),!!saved.voice,!!saved.minimized),0);else sendNativeGO('ready',{empty:true})}catch{}
 const selectActions=p=>{
  actions.hidden=false;actions.replaceChildren();if(p.line){
   actions.append(btn('Follow',()=>{show('Map');map.panTo([p.lat,p.lng]);document.dispatchEvent(new CustomEvent('followbus',{detail:p.id}))},'location'),btn('GO',()=>{
    const current=cache.buses.get(p.id)||p,journey=current.guideRoute;
    if(!journey?.rows?.length){toast('The route is still loading. Try again shortly.');return}
    show('Cluster');header('Where are you getting off?',()=>show('Map'));const choices=el('div','options');
    for(const row of journey.rows.slice(journey.next??0)){
     choices.append(btn(row.name,()=>{
      const to={title:row.name,lat:row.point[0],lng:row.point[1]},from={title:'Current bus location',lat:current.lat,lng:current.lng};
      const route={legs:[{line:current.line,serviceId:current.trip.serviceId,tripId:current.trip.tripId,operator:current.trip.operator,destination:current.title,from,to,start:current.planned?current.trip.scheduledDepartureAt:Date.now(),end:row.scheduled,depart:'Now',arrive:row.time||'See timetable',routeRef:current.trip.kmlUrl?.split('/').pop()}]};
      startGuide(process('guideSteps',{route,to}).slice(2,3),process('mapSegments',{route,from,to,go:true}));
     },'stop','option'));
    }page.append(choices);
   },'route'));return;
  }
  actions.append(btn('From here',()=>{from=clean(p);shown=[];show('Plan')},'route'),btn('To here',()=>{to=clean(p);shown=[];show('Plan')},'pin'),btn('Save',()=>{show('Saved');storePlace(p,saved)},'heart'));
 };
 selectActions.cluster=(items,choosePin)=>{
  show('Cluster');header('Choose a bus or stop',()=>show('Map'));
  const box=el('div','options clusterOptions');
  for(const p of items){
   const row=btn('',()=>{show('Map');choosePin(p)},null,'option clusterOption');
   const marker=el('span',p.line?'badge':'clusterStop',p.line||'');if(p.line){marker.classList.toggle('council',p.trip?.operator==='Highland Council');styleServiceBadge(marker,p.line,p.trip?.operator)}else marker.append(icon('stop'));
   const title=el('span','clusterLabel',p.title);
   title.append(el('small','summary',p.line?busLocationLabel(p)+(p.trip?.operator?' · '+p.trip.operator:''):'Bus stop'));
   row.append(marker,title,icon('arrow'));box.append(row);
  }
  page.append(box);
 };
 selectActions.dismissCluster=()=>{if(tab==='Cluster'){show('Map');return true}return false};
 return selectActions;
}
