import assert from 'node:assert/strict';
import {route} from '../server/router.mjs';
const request = new Request('https://busapp.benjs.uk/api/stops?lat=57.48&lng=-4.22');
const env = {FALLBACK_ORIGIN: 'https://bus-fallback.benjs.uk', FALLBACK_TOKEN: 'fixture-token'};
for (const status of [200, 204, 301, 304, 400, 401, 403, 404, 429]) {
  const primary = new Response(null, {status});
  assert.equal(await route(request, env, async () => primary, () => {throw Error('Must not contact Carbon');}), primary);
}
for (const status of [500, 502, 503, 504, 599]) {
  const response = await route(request, env, async () => new Response('primary', {status}), async (url, options) => {
    assert.equal(url.href, 'https://bus-fallback.benjs.uk/api/stops?lat=57.48&lng=-4.22');
    assert.equal(options.headers.get('Authorization'), 'Bearer fixture-token');
    return new Response('carbon');
  });
  assert.equal(await response.text(), 'carbon');
  assert.equal(response.headers.get('X-Busmap-Origin'), 'carbon-fallback');
}
for (const fallback of [async () => {throw Error('offline');}, async () => new Response(null, {status: 503})]) {
  const primary = new Response('original error', {status: 502});
  assert.equal(await route(request, env, async () => primary, fallback), primary);
  assert.equal(await primary.text(), 'original error');
}
await assert.rejects(route(request, env, async () => {throw Error('transport failure');}, () => {throw Error('Must not contact Carbon');}));
const post = new Request(request.url, {method: 'POST', body: 'fixture'});
const primary = new Response(null, {status: 503});
assert.equal(await route(post, env, async () => primary, () => {throw Error('Must not replay POST');}), primary);
console.log('Failover: only GET 5xx retries, status pass-through, query/auth preservation and failed backup handling passed');
