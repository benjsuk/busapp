import {chromium} from 'playwright';
const browser=await chromium.launch({channel:'chrome',headless:true});
const page=await browser.newPage();
page.on('response',async r=>{
 const u=new URL(r.url());if(u.hostname!=='api.ember.to'||r.request().method()!=='GET')return;
 try{
  const body=await r.json();
  console.log('EMBER',u.pathname,u.search,r.status(),JSON.stringify(body).length,JSON.stringify(body).slice(0,4500));
 }catch{console.log('EMBER',u.pathname,u.search,r.status())}
});
await page.goto('https://www.ember.to/map/',{waitUntil:'domcontentloaded'});
await page.waitForTimeout(20000);
await browser.close();
