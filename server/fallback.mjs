import http from 'node:http';
import {readFileSync} from 'node:fs';
import {Readable} from 'node:stream';
import {pipeline} from 'node:stream/promises';
import app from '../worker.mjs';

const env = JSON.parse(readFileSync(process.env.BUSMAP_FALLBACK_CONFIG, 'utf8'));
if (!env.FALLBACK_TOKEN || !env.SC_KEY || !env.GAPI) throw Error('Fallback credentials missing');

// Bounded equivalent of the Worker response cache. Never persist credentials.
const responses = new Map();
let cacheBytes = 0;
globalThis.caches = {default: {
  async match(request) {
    const entry = responses.get(request.url);
    if (!entry) return;
    if (entry.until <= Date.now()) {
      responses.delete(request.url); cacheBytes -= entry.body.byteLength; return;
    }
    return new Response(entry.body.slice(), {status: entry.status, headers: entry.headers});
  },
  async put(request, response) {
    const seconds = Number(response.headers.get('Cache-Control')?.match(/max-age=(\d+)/)?.[1] || 0);
    if (!seconds || !response.ok) return;
    const body = new Uint8Array(await response.arrayBuffer());
    if (body.byteLength > 2 * 1024 * 1024) return;
    const old = responses.get(request.url);
    if (old) {responses.delete(request.url); cacheBytes -= old.body.byteLength;}
    while (responses.size && (responses.size >= 32 || cacheBytes + body.byteLength > 8 * 1024 * 1024)) {
      const key = responses.keys().next().value;
      cacheBytes -= responses.get(key).body.byteLength; responses.delete(key);
    }
    responses.set(request.url, {body, status: response.status, headers: [...response.headers], until: Date.now() + seconds * 1000});
    cacheBytes += body.byteLength;
  },
}};
const rateLimits = new Map();
env.DESKTOP_LIMITER = {async limit() {
  const minute = Math.floor(Date.now() / 60000);
  if (!rateLimits.has(minute)) {rateLimits.clear(); rateLimits.set(minute, 0);}
  const count = rateLimits.get(minute) + 1; rateLimits.set(minute, count);
  return {success: count <= 180};
}};

let active = 0;
let requests = 0;
const server = http.createServer(async (req, res) => {
  if (req.headers.authorization !== `Bearer ${env.FALLBACK_TOKEN}`) {
    res.writeHead(401, {'Cache-Control': 'no-store'}); res.end(); return;
  }
  if (req.url === '/__health') {
    res.writeHead(200, {'Content-Type': 'application/json', 'Cache-Control': 'no-store'});
    res.end(JSON.stringify({ok: true, active, requests, cacheBytes})); return;
  }
  if (req.method !== 'GET') {res.writeHead(405); res.end(); return;}
  if (active >= 8) {res.writeHead(503, {'Retry-After': '2'}); res.end(); return;}
  requests++;
  active++;
  try {
    const headers = new Headers();
    for (const name of ['accept', 'if-none-match', 'if-modified-since', 'range']) {
      if (req.headers[name]) headers.set(name, req.headers[name]);
    }
    // Fixed origin preserves existing SDK referrer policy and cache keys.
    const incoming = new URL(req.url, 'http://localhost');
    const target = new URL('https://busapp.benjs.uk');
    target.pathname = incoming.pathname; target.search = incoming.search;
    const response = await app.fetch(new Request(target, {headers}), env, {
      waitUntil(promise) {promise.catch(() => console.warn('Fallback cache write failed'));},
    });
    res.writeHead(response.status, Object.fromEntries(response.headers));
    if (response.body) await pipeline(Readable.fromWeb(response.body), res);
    else res.end();
  } catch {
    if (!res.headersSent) res.writeHead(502, {'Cache-Control': 'no-store'});
    res.end();
    console.warn('Fallback request failed');
  } finally {active--;}
});
server.requestTimeout = 20000;
server.headersTimeout = 10000;
server.listen(18762, '127.0.0.1');
process.on('SIGTERM', () => {server.close(() => process.exit(0)); setTimeout(() => process.exit(0), 20000).unref();});
