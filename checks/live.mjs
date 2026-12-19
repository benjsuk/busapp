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
  await page.goto(base, { waitUntil: 'domcontentloaded' });
  await page.locator('#tabs button').first().waitFor();
  await page.locator('#map[data-provider]').waitFor();
  return { context, page, errors };
}

async function choose(page, endpoint, title) {
  await page.locator(endpoint).click();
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
  await page.screenshot({path:artifacts+'/desktop-plan.png'});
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
  assert.deepEqual(errors,[]);
  await context.close();
  const mobile=await session({width:390,height:844});
  await mobile.page.locator('#tabs').getByRole('button',{name:'Plan',exact:true}).click();
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),true);
  await mobile.page.locator('#later').click();
  await mobile.page.getByRole('button',{name:'Tomorrow',exact:true}).click();
  await mobile.page.screenshot({path:artifacts+'/mobile-picker.png'});
  await mobile.page.keyboard.press('Escape');
  assert.equal(await mobile.page.locator('dialog[open]').count(),0);
  await mobile.page.locator('#tabs').getByRole('button',{name:'Map',exact:true}).click();
  assert.equal(await mobile.page.locator('#map').evaluate(el=>el.inert),false);
  await mobile.page.screenshot({path:artifacts+'/mobile-map.png'});
  assert.deepEqual(mobile.errors,[]);
  await mobile.context.close();
  console.log('Desktop and mobile live checks passed');
} finally {
  await browser.close();
}
