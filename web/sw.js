// Keeps the game for when there is no network. With one, the newest version always comes first.
const KEPT = "hellrift";
self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", e => e.waitUntil(self.clients.claim()));
self.addEventListener("fetch", e => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== location.origin || url.pathname.includes("/download/") || e.request.headers.has("range")) { return; }
  // The address may ask for a level or a hero; the page is the same one.
  const key = url.origin + url.pathname;
  e.respondWith(fetch(e.request).then(answer => {
    if (answer.status === 200 && answer.type === "basic") {
      const copy = answer.clone();
      e.waitUntil(caches.open(KEPT).then(c => c.put(key, copy)).catch(() => { }));
    }
    return answer;
  }).catch(async problem => {
    const kept = await caches.match(key);
    if (kept) { return kept; }
    throw problem;
  }));
});
