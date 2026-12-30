const {chromium}=await import(process.env.BUSMAP_PLAYWRIGHT_MODULE||'playwright');
import assert from 'node:assert/strict';
import worker from '../worker.mjs';
const now=Date.now(),at=now-300000,end=now+1200000;
const a={lat:57.48,lng:-4.23,title:'Boarding stop'},b={lat:57.48,lng:-4.20,title:'Alighting stop'};
const board={mode:'board',tripId:'sheet-bus',serviceId:'S',line:'13A',operator:'Stagecoach',point:a,arrivalPoint:b,arrivalAt:end,at,routeRef:'sc-sheet.kml',title:'Hop on the 13A',action:"I'm on"};
const ride={...board,mode:'ride',boardingPoint:a,point:b,at:end,duration:end-at,title:'On the bus',action:"I'm off"};
const calls=[{name:'Before boarding',point:[57.48,-4.24],scheduled:at-60000},...Array.from({length:20},(_,i)=>({name:i===0?'Boarding stop':i===19?'Alighting stop':'Intermediate stop '+i,point:[57.48,-4.23+i*.03/19],scheduled:at+(end-at)*i/19})),{name:'Beyond alighting',point:[57.48,-4.19],scheduled:end+60000}];
const xml='<Placemark><LineString><coordinates>'+calls.map(c=>c.point[1]+','+c.point[0]).join(' ')+'</coordinates></LineString></Placemark>'+calls.map(c=>'<Placemark><name>'+c.name+'</name><description>'+Math.round(c.scheduled)+'</description><Point><coordinates>'+c.point[1]+','+c.point[0]+'</coordinates></Point></Placemark>').join('');
const browser=await chromium.launch({headless:true});
try{for(const mobile of [false,true]){
 const context=await browser.newContext({viewport:mobile?{width:375,height:667}:{width:1440,height:1000},isMobile:mobile,hasTouch:mobile,serviceWorkers:'block'}),page=await context.newPage(),errors=[];page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(({board,ride,segments,native})=>{if(native)window.busmapNativeEdgeToEdge=true;localStorage.setItem('busmap-settings',JSON.stringify({auto:false}));localStorage.setItem('active-guide',JSON.stringify({id:'sheet',steps:[board,ride],segments,index:1}));Object.defineProperty(navigator,'geolocation',{value:{watchPosition(){return 1},clearWatch(){},getCurrentPosition(){}}});},{board,ride,segments:[{mode:"bus",from:a,to:b,key:"sc-sheet",line:"13A",operator:"Stagecoach"}],native:process.env.BUSMAP_NATIVE_EDGE==='1'});
 await page.route('https://busapp.benjs.uk/**',async route=>{
  const url=new URL(route.request().url());
  if(url.pathname==='/api/buses')return route.fulfill({json:{services:[{vehicleId:'V',tripId:'sheet-bus',serviceId:'S',serviceNumber:'13A',operator:'Stagecoach',latitude:57.48,longitude:-4.22,lastSeenAtTelemetrySource:Date.now(),delaySeconds:120}]}});
  if(url.pathname==='/api/stops')return route.fulfill({json:{Stops:{Stop:[]},Events:{Event:[]}}});
  if(url.pathname.startsWith('/api/journey/'))return route.fulfill({body:xml});
  const response=await worker.fetch(new Request(url),{});return route.fulfill({status:response.status,headers:Object.fromEntries(response.headers),body:Buffer.from(await response.arrayBuffer())});
 });
 await page.goto('https://busapp.benjs.uk/');
 const card=page.getByRole('region',{name:'Active journey'});await card.waitFor({timeout:30000});
 if(mobile&&process.env.BUSMAP_NATIVE_EDGE==='1'){await page.waitForFunction(()=>document.documentElement.dataset.mapSheet==='1');const map=await page.locator('#map').boundingBox(),sheet=await card.boundingBox();assert.ok(Math.abs(map.y+map.height-sheet.y-24)<=1,'Native GO map overlaps the measured compact card by 24px')}
 assert.equal(await card.evaluate(n=>getComputedStyle(n).overflowY),'hidden');
 const action=await card.getByRole('button',{name:"I'm off",exact:true}).boundingBox(),bounds=await card.boundingBox();
 assert.ok(action.y+action.height<=bounds.y+bounds.height,'Primary action must fit in the minimised sheet');
 const stats=await card.locator('.goStats').boundingBox(),x=stats.x+30,y=stats.y+25;
 await page.mouse.move(x,y);await page.mouse.wheel(0,300);await page.waitForTimeout(150);assert.equal(await card.evaluate(n=>n.scrollTop),0);
 const touch=mobile?await context.newCDPSession(page):null;
 async function swipe(x,y){if(touch){await touch.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y}]});for(let d=10;d<=100;d+=10)await touch.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x,y:y-d}]});await touch.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});}
 else{await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x,y-100,{steps:10});await page.mouse.up();}
 }
 async function swipeDown(x,y){if(touch){await touch.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x,y}]});for(let d=10;d<=100;d+=10)await touch.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x,y:y+d}]});await touch.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});}}
 await swipe(x,y);
 await page.waitForFunction(()=>document.querySelector('.goCard').classList.contains('expanded'));
 await card.locator('.goStops li').first().waitFor();await page.waitForFunction(()=>document.querySelectorAll('.goStops li').length===20);
 assert.equal(await card.locator('.goStops li').first().locator('strong').innerText(),'Boarding stop');assert.equal(await card.locator('.goStops li').last().locator('strong').innerText(),'Alighting stop');
 assert.equal(await card.locator('.goStops li.done').count()>0,true);
 assert.equal(await card.evaluate(n=>getComputedStyle(n).overflowY),'auto');
 if(mobile&&process.env.BUSMAP_NATIVE_EDGE==='1'){await page.waitForTimeout(400);const map=await page.locator('#map').boundingBox(),sheet=await card.boundingBox();assert.ok(Math.abs(map.y+map.height-sheet.y-24)<=1,'Native GO overlap follows expanded geometry')}
 const expandedBounds=await card.boundingBox();if(mobile)await swipe(expandedBounds.x+expandedBounds.width/2,expandedBounds.y+expandedBounds.height-80);else{await page.mouse.move(expandedBounds.x+expandedBounds.width/2,expandedBounds.y+expandedBounds.height-80);await page.mouse.wheel(0,250)}
 await page.waitForTimeout(250);assert.ok(await card.evaluate(n=>n.scrollTop)>0,'Expanded content responds to scrolling gestures');
 await page.waitForFunction(()=>{const y=document.querySelector('.goCard').scrollTop;window.__sheetStill=y===window.__sheetY?(window.__sheetStill||0)+1:0;window.__sheetY=y;return window.__sheetStill>=5},null,{polling:100});
 await card.evaluate(n=>n.scrollTop=120);await page.waitForTimeout(1400);assert.equal(await card.evaluate(n=>n.scrollTop),120,'Live ticks preserve timeline scroll');
 await card.evaluate(n=>n.scrollTop=0);
 if(mobile){const topBounds=await card.boundingBox();await swipeDown(topBounds.x+topBounds.width/2,topBounds.y+topBounds.height/2);await page.waitForFunction(()=>!document.querySelector('.goCard').classList.contains('expanded'));assert.equal(await card.evaluate(n=>n.scrollTop),0,'A downward swipe at scroll-top collapses GO instead of rubber-banding');await page.waitForTimeout(400);await card.getByRole('button',{name:'Expand journey',exact:true}).click();await page.waitForFunction(()=>document.querySelector('.goCard').classList.contains('expanded'));}
 await card.getByRole('button',{name:'Collapse journey',exact:true}).click();
 assert.equal(await card.evaluate(n=>n.scrollTop),0);assert.equal(await card.getByRole('button',{name:'Expand journey',exact:true}).getAttribute('aria-expanded'),'false');
 await page.waitForTimeout(300);
 const primary=await card.getByRole('button',{name:"I'm off",exact:true}).boundingBox();await swipe(primary.x+primary.width/2,primary.y+primary.height/2);
 await page.waitForFunction(()=>document.querySelector('.goCard').classList.contains('expanded'));await page.waitForTimeout(400);assert.equal((await card.locator('.goKicker').innerText()).toLowerCase(),'step 2 of 2 · line 13a','Swiping over an action must not activate it');
 await card.getByRole('button',{name:'Collapse journey',exact:true}).click();
 await card.getByRole('button',{name:'Expand journey',exact:true}).click();assert.equal(await card.getByRole('button',{name:'Collapse journey',exact:true}).getAttribute('aria-expanded'),'true');
 const pill=page.getByRole('button',{name:'Resume GO'});
 await page.locator('.go-bus').waitFor();
 await page.waitForFunction(()=>document.querySelector('.itineraryMap')?.textContent.startsWith('Journey ·'));
 await card.getByRole('button',{name:'Minimise GO'}).click();
 await pill.waitFor();await card.waitFor({state:'hidden'});
 assert.equal(await page.locator('.go-bus').count(),0);
 assert.equal(await page.locator('.itineraryMap').evaluate(node=>node.hidden),true);
 await page.locator('#tabs').getByRole('button',{name:'Plan'}).click();
 await page.locator('#tabs').getByRole('button',{name:'Map'}).click();
 await page.waitForTimeout(1100);
 assert.equal(await page.locator('.go-bus').count(),0,'A live tick must not restore GO focus');
 await pill.click();await card.waitFor();
 await page.locator('.go-bus').waitFor();
 await page.waitForFunction(()=>document.querySelector('.itineraryMap')?.textContent.startsWith('Journey ·'));
 await pill.waitFor({state:'hidden'});
 assert.deepEqual(errors,[]);console.log((mobile?'Mobile touch':'Desktop')+': whole-card swipe, compact controls, scroll locking, all 20 stops and stable updates passed');await context.close();
}}finally{await browser.close()}
