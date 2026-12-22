import {readFileSync,writeFileSync,readdirSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
const etag=body=>JSON.stringify(createHash('sha256').update(body).digest('hex').slice(0,24));
const types={json:'application/json',html:'text/html;charset=utf-8',css:'text/css',js:'application/javascript',webmanifest:'application/manifest+json',png:'image/png',ico:'image/x-icon',svg:'image/svg+xml'};
const version=readFileSync('Cargo.toml','utf8').match(/^version = "([^"]+)"/m)[1];
const files={};
for(const name of readdirSync('web')){
 const type=types[name.split('.').pop()];
 const content=readFileSync('web/'+name);
 const binary=type==='image/png'||type==='image/x-icon';
 files[name==='index.html'?'/':'/'+name]=[type,content.toString(binary?'base64':'utf8'),etag(content)];
}
const wasm=readFileSync('target/wasm32-unknown-unknown/release/busapp.wasm');
files['/bus.wasm']=['application/wasm',gzipSync(wasm,{level:9}).toString('base64'),etag(wasm)];
writeFileSync('assets.mjs','export const version='+JSON.stringify(version)+';export const assets='+JSON.stringify(files)+';');
