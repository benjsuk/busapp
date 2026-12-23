const {chromium}=await import(process.env.BUSMAP_PLAYWRIGHT_MODULE||'playwright');
import assert from 'node:assert/strict';
import worker from '../worker.mjs';
import {sharedStore} from '../checks/shared-store-fixture.mjs';
const env={SHARED_JOURNEYS:sharedStore(),DESKTOP_LIMITER:{limit:async()=>({success:true})}};
const browser=await chromium.launch({headless:true});
const now=Date.now(),start=now-300000,end=now+900000;
const point=(lat,lng,title)=>({lat,lng,title});
const a=point(57.48,-4.24,'Boarding stop'),b=point(57.48,-4.22,'Alighting stop'),c=point(57.481,-4.218,'Destination');
const steps=[{mode:'walk',point:a,walkOrigin:point(57.48,-4.245,'Origin'),at:start,duration:120000,title:'Walk to the stop'},
 {mode:'board',point:a,at:start,duration:0,tripId:'shared-one',serviceId:'s',title:'Hop on the 1'},
 {mode:'ride',point:b,boardingPoint:a,at:end,duration:1200000,tripId:'shared-one',serviceId:'s',line:'1',operator:'Stagecoach',routeRef:'sc-shared.kml',title:'On the way to Alighting stop'},
 {mode:'walk',point:c,at:end+180000,duration:180000,title:'Last bit to Destination'}];
const token=Buffer.from(JSON.stringify({v:1,steps})).toString('base64url');
let delay=120,polls=0;
const xml='<Placemark><LineString><coordinates>-4.24,57.48 -4.235,57.48 -4.23,57.48 -4.22,57.48</coordinates></LineString></Placemark>'+[a,b].map((p,i)=>'<Placemark><name>'+p.title+'</name><description>'+[start,end][i]+'</description><Point><coordinates>'+p.lng+','+p.lat+'</coordinates></Point></Placemark>').join('');
try{
 for(const mobile of (process.env.BUSMAP_ONLY_MOBILE?[true]:[false,true])){
  const ctx=await browser.newContext({viewport:mobile?{width:402,height:874}:{width:1440,height:1000},isMobile:mobile,hasTouch:mobile,serviceWorkers:'block'});
  const page=await ctx.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(native=>{if(native)window.busmapNativeEdgeToEdge=true;window.busmapNativeApp={version:'1.6.9',build:'42'};Object.defineProperty(navigator,'share',{value:async data=>{window.__lastShared=data}});window.__gpsCalls=0;Object.defineProperty(navigator,'geolocation',{value:{getCurrentPosition(){window.__gpsCalls++},watchPosition(){if(!window.__allowGPS)throw Error('Shared viewer requested GPS tracking');window.__gpsCalls++;return 77},clearWatch(){}}});},process.env.BUSMAP_NATIVE_EDGE==='1');
  await page.route('https://busapp.benjs.uk/**',async route=>{
   const url=new URL(route.request().url());
   if(url.pathname==='/api/buses'){
    polls++;
    return route.fulfill({json:{services:[{vehicleId:'shared-bus',tripId:'shared-one',serviceId:'s',serviceNumber:'1',kmlUrl:'sc-shared.kml',operator:'Stagecoach',latitude:57.48,longitude:-4.235,lastSeenAtTelemetrySource:Date.now(),delaySeconds:delay,finalStopName:'Alighting stop'}]}});
   }
   if(url.pathname.startsWith('/api/journey/'))return route.fulfill({body:xml,contentType:'application/vnd.google-earth.kml+xml'});
   if(url.pathname==='/api/stops')return route.fulfill({json:{Stops:{Stop:[]},Events:{Event:[]}}});
   if(url.pathname.startsWith('/api/')&&url.pathname!=='/api/version'&&!url.pathname.startsWith('/api/shared-journeys'))return route.continue();
   const response=await worker.fetch(new Request(url,{method:route.request().method(),headers:{...route.request().headers(),origin:url.origin},...(route.request().postData()?{body:route.request().postData()}: {})}),env);
   return route.fulfill({status:response.status,headers:Object.fromEntries(response.headers),body:Buffer.from(await response.arrayBuffer())});
  });
  await page.route('https://routing.openstreetmap.de/**',route=>route.fulfill({json:{code:'Ok',routes:[{geometry:{coordinates:[[-4.245,57.48],[-4.24,57.48],[-4.22,57.48],[-4.218,57.481]]}}]}}));
  await page.goto('https://busapp.benjs.uk/#journey='+token,{waitUntil:'domcontentloaded'});
  const card=page.getByRole('region',{name:'Shared journey tracking'});await card.waitFor({timeout:45000});
  await page.waitForFunction(()=>document.querySelector('.sharedCard .goHint')?.textContent.includes('ETA'),{timeout:20000});
  await page.waitForTimeout(1500);
  if(mobile&&process.env.BUSMAP_NATIVE_EDGE==='1'){const map=await page.locator('#map').boundingBox(),sheet=await card.boundingBox();assert.ok(Math.abs(map.y+map.height-sheet.y-24)<=1,'Native shared journey overlaps the map by 24px')}
  const before=await card.locator('.goDetail').innerText();
  assert.ok(await card.innerText().then(t=>t.includes('not the traveller’s live phone location')));
  await card.getByRole('button',{name:'Expand shared journey',exact:true}).click();assert.ok(await card.locator('.goTimeline').isVisible());
  assert.equal(await card.locator('.goTimeline li').count(),4);
  await card.getByRole('button',{name:'Share journey',exact:true}).click();await page.waitForFunction(()=>window.__lastShared?.url);const reshared=await page.evaluate(()=>window.__lastShared.url);assert.ok(reshared.length<80);const decoded=JSON.parse(env.SHARED_JOURNEYS.rows.get(new URL(reshared).hash.slice(9)).payload);assert.equal(decoded.steps[2].tripId,'shared-one');assert.equal(decoded.steps[2].at,end);assert.equal(decoded.position,undefined);
  delay=600;await page.waitForTimeout(6500);const after=await card.locator('.goDetail').innerText();assert.notEqual(before,after,'Live ETA must update without reload');
  assert.ok(polls>=2);assert.equal(await page.evaluate(()=>window.__gpsCalls),0,'An observer must not be asked for GPS');
  await card.getByRole('button',{name:'Close shared journey'}).click();assert.equal(await card.count(),0);assert.equal(new URL(page.url()).hash,'');
  if(mobile&&process.env.BUSMAP_NATIVE_EDGE==='1'){await page.waitForFunction(()=>!document.documentElement.hasAttribute('data-map-sheet'));assert.equal(Math.round((await page.locator('#map').boundingBox()).height),874,'Closing restores the edge-to-edge map')}
  await page.goto(reshared,{waitUntil:'domcontentloaded'});await card.waitFor({timeout:20000});assert.equal(await page.evaluate(()=>window.__gpsCalls),0);await card.getByRole('button',{name:'Close shared journey'}).click();
  await page.evaluate(()=>{window.__allowGPS=true;window.__lastShared=null});
  await page.getByRole('button',{name:'List nearby buses and stops'}).click();
  await page.locator('.nearbyList h2').filter({hasText:/^Buses$/}).locator('xpath=following-sibling::div[1]').getByRole('button').first().click();
  await page.locator('#rows .call').first().waitFor({timeout:15000});
  if(mobile&&process.env.BUSMAP_NATIVE_EDGE==='1'){await page.waitForTimeout(400);const map=await page.locator('#map').boundingBox(),sheet=await page.locator('#detail').boundingBox();assert.ok(map.y+map.height>=sheet.y+24,'Native floating bus-detail card retains map underneath: '+JSON.stringify({map,sheet,state:await page.evaluate(()=>({classes:document.body.className,measured:document.documentElement.dataset.mapSheet,bottom:document.documentElement.style.getPropertyValue('--map-sheet-bottom')}))}))}
  await page.getByRole('button',{name:'GO',exact:true}).click();
  await page.locator('#page .options .option').last().click();
  await page.locator('.goCard:not(.sharedCard)').getByRole('button',{name:'Share journey',exact:true}).click();
  await page.waitForFunction(()=>window.__lastShared?.url);const activeLink=await page.evaluate(()=>window.__lastShared.url);assert.ok(activeLink.length<80);const active=JSON.parse(env.SHARED_JOURNEYS.rows.get(new URL(activeLink).hash.slice(9)).payload);assert.equal(active.steps.length,1);assert.equal(active.steps[0].tripId,'shared-one');
  page.on('dialog',dialog=>dialog.accept());
  await page.getByRole('button',{name:'End journey',exact:true}).click();
  await page.getByRole('button',{name:'Settings',exact:true}).click();
  await page.waitForFunction(()=>document.querySelectorAll('.versionRow')[1]?.textContent.match(/Server version[0-9]+[.]/));
  assert.match(await page.locator('.versionRow').first().innerText(),/App version[\s\S]*1.6.9 \(build 42\)/);
  assert.ok(!(await page.locator('.versionRow').nth(1).innerText()).includes('1.6.9'));
  assert.deepEqual(errors,[]);console.log((mobile?'Mobile':'Desktop')+': shared link, live ETA change, timeline expansion and close passed');
  await ctx.close();delay=120;
 }
}finally{await browser.close();}
