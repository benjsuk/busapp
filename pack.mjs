import {readFileSync,writeFileSync,readdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
const types={json:'application/json',html:'text/html;charset=utf-8',css:'text/css',js:'application/javascript',webmanifest:'application/manifest+json',png:'image/png'};
const files={};
for(const name of readdirSync('web')){
 const type=types[name.split('.').pop()];
 const content=readFileSync('web/'+name);
 files[name==='index.html'?'/':'/'+name]=[type,content.toString(type==='image/png'?'base64':'utf8')];
}
files['/bus.wasm']=['application/wasm',gzipSync(readFileSync('target/wasm32-unknown-unknown/release/busapp.wasm'),{level:9}).toString('base64')];
writeFileSync('assets.mjs','export const assets='+JSON.stringify(files)+';');
