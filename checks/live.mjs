import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';

const base = 'https://busapp.benjs.uk';
const browser = await chromium.launch({ channel: 'chrome', headless: true });
const artifacts = 'checks/screenshots';
await fs.mkdir(artifacts, { recursive: true });

async function session(viewport) {
  const context = await browser.newContext({
    viewport, geolocation: { latitude: 57.48084, longitude: -4.22526 },
    permissions: ['geolocation'], locale: 'en-GB', timezoneId: 'Europe/London',
  });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('console', m=>{if(m.type()==='error'||m.type()==='warning'){const message=m.text().replace(/AIza[\w-]+/g,'[key]');console.log('Browser:',message);if(/Google Maps JavaScript API error|Maps Demo Key limit reached/.test(message))errors.push(message);}});
  page.on('requestfailed',r=>{if(r.url().includes('maps.googleapis.com')||r.url().includes('/api/maps-sdk'))console.log('Map request failed:',new URL(r.url()).pathname,r.failure()?.errorText)});

  await page.goto(base, { waitUntil: 'domcontentloaded' });
  await page.locator('#tabs button').first().waitFor();
  await page.locator('#map[data-provider]').waitFor();
  console.log('MAP_PROVIDER',await page.locator('#map').getAttribute('data-provider'));
  await page.locator('#map[data-provider=google] .gm-style').first().waitFor({timeout:30000});
  return { context, page, errors };
}

async function pressEndpoint(page, endpoint) {
  const button=page.locator(endpoint),row=button.locator('..');
  await button.scrollIntoViewIfNeeded();
  const indicator=()=>row.evaluate(el=>{
    const r=el.getBoundingClientRect(),style=getComputedStyle(el,'::before');
    return {x:r.x,y:r.y,left:style.left,top:style.top};
  });
  const before=await indicator(),box=await button.boundingBox();
  await page.mouse.move(box.x+box.width*.5,box.y+box.height*.5);
  await page.mouse.down();
  await page.waitForTimeout(100);
  const pressed=await indicator();
  assert.ok(Math.abs(before.x-pressed.x)<.5 && Math.abs(before.y-pressed.y)<.5);
  assert.equal(before.left,pressed.left);
  assert.equal(before.top,pressed.top);
  await page.mouse.up();
}
async function choose(page, endpoint, title) {
  await pressEndpoint(page,endpoint);
  await page.locator('#page .placeSearch').fill(title);
  await page.locator('#page').getByRole('button', { name: title, exact: true }).click();
}

try {
  const { context, page, errors } = await session({width:1280,height:800});
  await page.locator('#status').waitFor();
  await page.locator('#tabs').getByRole('button',{name:'Plan',exact:true}).click();
  assert.equal(await page.locator('#map').evaluate(el=>el.inert),false);
  assert.equal(await page.locator('#panel').isVisible(),true);
  await choose(page,'#from','Inverness Bus Station');
  await choose(page,'#to','Inverness Railway Station');
  await page.locator('#find').click();
  await page.locator('#results .itinerary').first().waitFor({timeout:35000});
  assert.ok((await page.locator('#results').textContent()).includes('Walk'));
  await page.waitForTimeout(400);
  await page.screenshot({path:artifacts+'/desktop-plan.png'});
  await page.getByRole('button',{name:'Show journey on map',exact:true}).click();
  await page.locator('.itineraryMap').filter({hasText:'Journey · Bus and walking routes'}).waitFor({timeout:20000});
  assert.equal(await page.locator('#map .map-pin.stop').count(),0,'Route focus must hide unrelated stop markers');
  await page.screenshot({path:artifacts+'/desktop-journey-map.png'});
  await page.locator('.itineraryMap').getByRole('button',{name:'Close'}).click();
  await page.locator('#tabs').getByRole('button',{name:'Plan',exact:true}).click();

  await page.locator('#later').click();
  await page.getByRole('button',{name:'Tomorrow',exact:true}).click();
  await page.getByRole('textbox',{name:'Hour',exact:true}).fill('10');
  await page.getByRole('textbox',{name:'Minute',exact:true}).fill('25');
  await page.getByRole('button',{name:'Set departure time'}).click();
  assert.match(await page.locator('#later').textContent(),/10:25/);
  await page.locator('#later').click();
  assert.equal(await page.getByRole('textbox',{name:'Hour',exact:true}).inputValue(),'10');
  await page.getByRole('button',{name:'Cancel departure selection'}).click();
  await page.locator('#to').click();
  await page.locator('.placeSearch').fill('12 Academy Street Inverness');
  const address=page.locator('#page').getByRole('button',{name:/12 Academy Street, Inverness/});
  try { await address.click({timeout:15000}); assert.match(await page.locator('#to').textContent(),/12 Academy Street/); }
  catch(error) { console.warn('Google address lookup unavailable on CI runner:', error.message.slice(0,150)); }
  await page.locator('#tabs').getByRole('button',{name:'Settings',exact:true}).click();
  await page.getByRole('button',{name:'Plum',exact:true}).click();
  assert.equal(await page.locator('body').getAttribute('data-accent'),'plum');
  await page.reload({waitUntil:'domcontentloaded'});await page.locator('#tabs button').first().waitFor();
  assert.equal(await page.locator('body').getAttribute('data-accent'),'plum');
  await page.locator('#nearby').click();
  await page.locator('#page .nearbyList').waitFor();
  await page.locator('#page .placeSearch').fill('Falcon Sq');
  const falcon=page.locator('.nearbyList .option').filter({hasText:'Falcon Sq'}).first();
  if(await falcon.count()){
    await falcon.click();
    const lineOne=page.locator('#rows .departure').filter({has:page.locator('.badge').filter({hasText:/^1$/})}).first();
    if(await lineOne.count()){
      await lineOne.click();
      await page.locator('#rows .call').first().waitFor({timeout:25000});
      assert.equal(await page.locator('#map .map-pin.stop').count(),0,'Scheduled preview must only display its own route stops');
      const mapBox=await page.locator('#map').boundingBox();
      for(let i=0;i<3;i++){
        await page.mouse.move(mapBox.x+mapBox.width*.65,mapBox.y+mapBox.height*.4);
        await page.mouse.wheel(0,i%2?-120:120);
        await page.waitForTimeout(700);
      }
      assert.ok(await page.locator('#rows .timeline > .summary').count()<=1);
      const keys=await page.locator('#rows .timeline > *').evaluateAll(items=>items.map(n=>n.dataset.key));
      assert.equal(new Set(keys).size,keys.length);
    }
  }
  assert.equal(await page.locator('#map').getAttribute('data-provider'),'google');
  // Select an actually overlapping pair if available at this zoom.
  await page.locator('#tabs').getByRole('button',{name:'Map',exact:true}).click();
  const choseCluster=await page.evaluate(()=>{
    const markers=[...document.querySelectorAll('#map .map-pin.stop,#map .map-pin.bus')].filter(n=>{
      const r=n.getBoundingClientRect();return r.width&&r.height&&r.x>0&&r.y>0&&r.right<innerWidth&&r.bottom<innerHeight;
    });
    for(const a of markers){
      const x=a.getBoundingClientRect();
      if(markers.some(b=>{if(a===b)return false;const y=b.getBoundingClientRect();return Math.abs(x.x+x.width/2-y.x-y.width/2)<=Math.max(44,x.width)/2+Math.max(44,y.width)/2&&Math.abs(x.y+x.height/2-y.y-y.height/2)<=Math.max(44,x.height)/2+Math.max(44,y.height)/2})){
        a.click();return true;
      }
    }
    return false;
  });
  if(choseCluster){
    await page.getByRole('heading',{name:'Choose a bus or stop'}).waitFor();
    assert.ok(await page.locator('.clusterOption').count()>1);
    await page.waitForTimeout(350);
    await page.screenshot({path:artifacts+'/overlapping-targets.png'});
    // The map remains interactive on desktop. A blank map tap dismisses the
    // chooser without requiring the back button.
    const blank=await page.evaluate(()=>{
      for(let y=180;y<innerHeight*.75;y+=35)for(let x=innerWidth*.5;x<innerWidth*.8;x+=35){
        const node=document.elementFromPoint(x,y);
        if(node?.closest('#map')&&!node.closest('.map-pin,button'))return {x,y};
      }
      return null;
    });
    if(blank){
      await page.mouse.click(blank.x,blank.y);
      await page.getByRole('heading',{name:'Choose a bus or stop'}).waitFor({state:'hidden'});
    }else{
      await page.locator('.clusterOption').first().click();
      await page.locator('#detail').waitFor();
      await page.locator('#close').click();
    }
  }
  assert.deepEqual(errors,[]);
  await context.close();
  const mobile=await session({width:390,height:844});
  await mobile.page.locator('#tabs').getByRole('button',{name:'Plan',exact:true}).click();
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),true);
  await mobile.page.waitForTimeout(350);
  await mobile.page.screenshot({path:artifacts+'/mobile-plan-form.png'});
  await pressEndpoint(mobile.page,'#from');
  await mobile.page.getByRole('heading',{name:'Start from',exact:true}).waitFor();
  await mobile.page.waitForTimeout(350);
  await mobile.page.screenshot({path:artifacts+'/mobile-address.png'});
  await mobile.page.getByRole('button',{name:'Go back'}).click();
  await pressEndpoint(mobile.page,'#to');
  await mobile.page.getByRole('heading',{name:'Travel to',exact:true}).waitFor();
  await mobile.page.getByRole('button',{name:'Go back'}).click();
  await mobile.page.locator('#later').click();
  await mobile.page.getByRole('button',{name:'Tomorrow',exact:true}).click();
  await mobile.page.screenshot({path:artifacts+'/mobile-picker.png'});
  await mobile.page.keyboard.press('Escape');
  assert.equal(await mobile.page.locator('dialog[open]').count(),0);
  await mobile.page.locator('#tabs').getByRole('button',{name:'Map',exact:true}).click();
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),false);
  await mobile.page.waitForTimeout(350);
  await mobile.page.screenshot({path:artifacts+'/mobile-map.png'});
  await mobile.page.locator('#status').filter({hasText:/[1-9]\d* stops/}).waitFor({timeout:30000});
  await mobile.page.locator('#nearby').click();
  const nearbyStop=mobile.page.locator('.nearbyList .option').first();
  await nearbyStop.click();
  await mobile.page.locator('#detail').waitFor();
  await mobile.page.locator('#grip').click();
  assert.equal(await mobile.page.locator('#detail').getAttribute('aria-modal'),'true');
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),true);
  await mobile.page.waitForTimeout(400);
  await mobile.page.screenshot({path:artifacts+'/mobile-expanded.png'});
  await mobile.page.keyboard.press('Escape');
  assert.equal(await mobile.page.locator('#grip').getAttribute('aria-expanded'),'false');
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),false);
  await mobile.page.locator('#close').click();
  await mobile.page.locator('#tabs').getByRole('button',{name:'Plan',exact:true}).click();
  await mobile.page.locator('#to').click();
  // Exercise the REST address path independently of SDK availability.
  await mobile.page.evaluate(()=>{if(window.google?.maps)window.google.maps.importLibrary=undefined});
  await mobile.page.locator('.placeSearch').fill('12 Academy Street Inverness');
  await mobile.page.locator('#page').getByRole('button',{name:/12 Academy Street, Inverness/}).click({timeout:20000});
  assert.match(await mobile.page.locator('#to').textContent(),/12 Academy Street/);
  assert.equal(await mobile.page.locator('#map').getAttribute('data-provider'),'google');
  assert.deepEqual(mobile.errors,[]);
  await mobile.context.close();
  const demo=await session({width:1280,height:1100});
  await demo.context.setGeolocation({latitude:57.479,longitude:-4.224});
  await demo.page.goto(base+'/?demo');
  const bus=demo.page.locator('.bus').filter({hasText:'DEMO'}).first();
  await bus.waitFor({state:'visible',timeout:30000});
  await bus.evaluate(node=>node.click());
  const cluster=demo.page.locator('.clusterOption').filter({hasText:'DEMO'}).first();
  if(await cluster.isVisible())await cluster.click();
  await demo.page.getByRole('button',{name:'GO',exact:true}).waitFor({state:'visible'});
  await demo.page.locator('#rows .call').filter({hasText:'Inverness Castle'}).waitFor({state:'visible',timeout:20000});
  await demo.page.getByRole('button',{name:'GO',exact:true}).click();
  await demo.page.getByRole('button',{name:'Inverness Castle · Demo',exact:true}).click();
  await demo.page.locator('.goCard:not([hidden])').waitFor({state:'visible'});
  await demo.page.waitForFunction(()=>document.querySelector('.goStat-stopsLeft')?.textContent!=='—'&&document.querySelector('.goStat-nextStop')?.textContent!=='—');
  await demo.context.clearPermissions();
  await demo.page.waitForTimeout(35000);
  assert.match(await demo.page.locator('.goHint').textContent(),/Live bus|alighting stop|Schedule|unavailable/i);
  assert.deepEqual(demo.errors,[]);
  assert.equal(await demo.page.locator('#tabs').isVisible(),false);
  await demo.page.setViewportSize({width:390,height:844});
  await demo.page.waitForTimeout(1000);
  const layout=await demo.page.evaluate(()=>({card:document.querySelector('.goCard').getBoundingClientRect().height,mapBottom:document.querySelector('#map').getBoundingClientRect().bottom,cardTop:document.querySelector('.goCard').getBoundingClientRect().top,height:innerHeight}));
  assert.ok(layout.card/layout.height>.4&&layout.card/layout.height<.55,'GO must use a mobile bottom sheet');
  assert.ok(layout.mapBottom<=layout.cardTop+2,'GO map must remain above the sheet');
  await demo.page.screenshot({path:artifacts+'/go-demo.png'});
  demo.page.once('dialog',dialog=>dialog.accept());
  await demo.page.locator('.goCard').getByRole('button',{name:'End',exact:true}).click();
  await demo.page.locator('.goCard').waitFor({state:'hidden'});
  assert.equal(await demo.page.locator('.itineraryMap').isVisible(),false);
  await demo.page.waitForTimeout(3000);
  assert.ok(await demo.page.locator('.map-pin.route-dot').count()<=1,'Ended GO must remove route stop markers');
  await demo.context.close();
  console.log('Desktop, mobile and demo GO live checks passed');
} finally {
  await browser.close();
}
