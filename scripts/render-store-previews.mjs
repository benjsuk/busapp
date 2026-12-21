// Render marketing stills from genuine captures, without changing their UI.
// npm install --prefix release/<version>/.tools playwright
// node scripts/render-store-previews.mjs [--web]
import fs from 'node:fs/promises';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
const version=process.argv.find(a=>a.startsWith('--version='))?.slice(10)||(await fs.readFile('Cargo.toml','utf8')).match(/^version = "([^"]+)"/m)[1];
if(!/^\d+\.\d+\.\d+$/.test(version))throw Error('Expected a semver release version');
const {chromium}=await import(pathToFileURL(path.resolve('release/'+version+'/.tools/node_modules/playwright/index.mjs')));
const web=process.argv.includes('--web');
const root='release/'+version+'/screenshots';
const source=path.join(root,web?'web-previews':'raw');
const out=path.join(root,web?'web-marketing-drafts':'app-store');
await fs.mkdir(out,{recursive:true});
const captions=[
 ['01-map','Your next bus.\nIn view.','Live positions and nearby departures around Inverness.'],
 ['02-plan','A better way\nthere.','Compare buses, connections and walking.'],
 ['03-arrive-by','Be there when\nit matters.','Choose when to arrive, not just when to leave.'],
 ['04-personalise','Make it\nyour Busmap.','Your map. Your colours. Your journey.']
];
const browser=await chromium.launch({headless:true});
try {
 const page=await browser.newPage({viewport:{width:1206,height:2622},deviceScaleFactor:1});
 const sizes=web?[[1206,2622,null]]:[[1206,2622,null],[1206,2622,'iphone-medium-1206x2622'],[1320,2868,'iphone-large-1320x2868'],[1242,2688,'iphone-6.5-inch-1242x2688']];
 for(const [name,title,subtitle] of captions){
  let image;try{image=await fs.readFile(path.join(source,name+'.png'));}catch(error){if(error.code==='ENOENT'){console.log('No capture for '+name+'; skipped');continue;}throw error;}
  const html=`<!doctype html><html lang="en-GB"><meta charset="utf-8"><style>
  *{box-sizing:border-box}body{margin:0;background:#edf3fa;color:#172f4c;font-family:Arial,sans-serif;width:1206px;height:2622px;overflow:hidden}header{padding:88px 100px 0}.brand{font-size:30px;font-weight:700;letter-spacing:2px;color:#245eae}h1{font-size:100px;line-height:1.04;letter-spacing:-5px;margin:35px 0 24px;font-weight:800}p{font-size:38px;line-height:1.35;color:#52657e;margin:0;max-width:940px}.screen{position:absolute;top:660px;left:173px;width:860px;height:1870px;object-fit:contain;border-radius:35px;background:#fff;box-shadow:0 25px 65px #15335530}footer{position:absolute;bottom:26px;left:0;width:100%;text-align:center;font-size:23px;color:#52657e}</style><header><div class="brand">BUSMAP · BENJS.UK</div><h1>${title.replaceAll('\n','<br>')}</h1><p>${subtitle}</p></header><img class="screen" alt="Actual Busmap screen" src="data:image/png;base64,${image.toString('base64')}"><footer>${web?'Browser design preview · not an iOS capture':'Busmap for iPhone'}</footer></html>`;
  for(const [width,height,folder] of sizes){
   const scale=Math.min(width/1206,height/2622);
   const destination=folder?path.join(root,'upload-ready',folder):out;
   await fs.mkdir(destination,{recursive:true});
   await page.setViewportSize({width,height});
   await page.setContent(html);
   await page.addStyleTag({content:`html{background:#edf3fa}body{position:absolute;left:${(width-1206*scale)/2}px;top:${(height-2622*scale)/2}px;transform-origin:top left;transform:scale(${scale})}`});
   await page.locator('img').evaluate(image=>image.decode());
   await page.screenshot({path:path.join(destination,name+'.png'),omitBackground:false});
  }
 }
}finally{await browser.close();}
console.log('Saved '+out);
