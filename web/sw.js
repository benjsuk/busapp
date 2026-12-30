const version='busmap-1.9.0';
self.oninstall=e=>e.waitUntil(caches.open(version).then(c=>c.addAll(['/','/favicon.svg','/favicon.ico','/panel.html','/icons.js','/gaelic.js','/cache.js','/app.js','/app.css','/places.json','/google.js','/access.css','/gestures.js','/sheet.js','/map.js','/map.css','/boot.js','/bus.wasm','/manifest.webmanifest','/192.png','/512.png'])));
self.onactivate=e=>e.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith('busmap-')&&k!==version).map(k=>caches.delete(k)))));
self.onfetch=e=>{const u=new URL(e.request.url);if(u.pathname.startsWith('/api/')||u.origin!==self.location.origin&&!['unpkg.com','cdn.jsdelivr.net'].includes(u.hostname))return;
 e.respondWith(fetch(e.request).catch(()=>caches.match(e.request)))};
