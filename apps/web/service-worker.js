// Takes the place of the old game's worker, which would go on showing its old front page for ever.
// It empties that worker's stores, removes itself, and reloads the pages that worker was serving: the old
// front page becomes the new one, and the old game's other pages get the stylesheets it refused them for
// being from a newer build. Those pages wait for a worker of their own build before they start; this one is
// asked for by that build's address, so taking over from the old one is all they need.
addEventListener("install", () => skipWaiting());
addEventListener("activate", event => event.waitUntil((async () => {
  const old = (await caches.keys()).filter(name => name.startsWith("guns-only-"));
  await Promise.all(old.map(name => caches.delete(name)));
  await clients.claim();
  const pages = await clients.matchAll({ type: "window" });
  await registration.unregister();
  // With nothing old to clear this was only asked for by the classic game, and a flight in another tab is
  // none of its business.
  if (!old.length) return;
  for (const page of pages) {
    // The old worker never touched RC Odyssey, so a race there can carry on.
    if (!/^\/rc(\/|$)/.test(new URL(page.url).pathname)) page.navigate(page.url).catch(() => {});
  }
})()));
