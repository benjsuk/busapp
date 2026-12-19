const version='busmap-29';
self.oninstall=e=>e.waitUntil(caches.open(version).then(c=>c.addAll(['/','/panel.html','/icons.js','/cache.js','/app.js','/app.css','/places.json','/google.js','/access.css','/gestures.js','/sheet.js','/map.js','/map.css','/boot.js','/bus.wasm','/manifest.webmanifest','/192.png','/512.png','https://unpkg.com/leaflet@1.9.4/dist/leaflet.css','https://unpkg.com/leaflet@1.9.4/dist/leaflet.js'])));
self.onactivate=e=>e.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith('busmap-')&&k!==version).map(k=>caches.delete(k)))));
self.onfetch=e=>{const u=new URL(e.request.url);if(u.pathname.startsWith('/api/')||u.origin!==self.location.origin&&u.hostname!=='unpkg.com')return;
 e.respondWith(fetch(e.request).catch(()=>caches.match(e.request)))};
