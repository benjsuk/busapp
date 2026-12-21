// This route sits in front of the application's existing Custom Domain Worker.
// fetch(request) reaches that origin; it does not re-enter this route.
export async function route(request, env, primaryFetch = fetch, fallbackFetch = fetch) {
  const primary = await primaryFetch(request);
  if (primary.status < 500 || primary.status > 599 || request.method !== 'GET') return primary;
  const source = new URL(request.url);
  const target = new URL(env.FALLBACK_ORIGIN);
  target.pathname = source.pathname;
  target.search = source.search;
  const headers = new Headers({Authorization: `Bearer ${env.FALLBACK_TOKEN}`});
  for (const name of ['accept', 'if-none-match', 'if-modified-since', 'range']) {
    if (request.headers.has(name)) headers.set(name, request.headers.get(name));
  }
  try {
    const fallback = await fallbackFetch(target, {
      headers, redirect: 'manual', signal: AbortSignal.timeout(15000),
    });
    if (fallback.status >= 500 || fallback.status === 401 || fallback.status === 403) {
      await fallback.body?.cancel();
      return primary;
    }
    const responseHeaders = new Headers(fallback.headers);
    responseHeaders.set('X-Busmap-Origin', 'carbon-fallback');
    responseHeaders.set('Cache-Control', 'no-store');
    await primary.body?.cancel();
    return new Response(fallback.body, {status: fallback.status, headers: responseHeaders});
  } catch {
    return primary;
  }
}

export default {fetch(request, env) {return route(request, env);}};
