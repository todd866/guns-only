// RC_QA_ROOT=.rc-release-dist node tools/rc/check-load-recovery.cjs
// Hold real requests across the watchdog deadline, without changing the game clock.
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || '../../web/smoke/node_modules/playwright');
const assert = require('node:assert/strict');
const path = require('node:path');
const serve = require('./serve-static.cjs');

(async () => {
  const server = await serve(path.resolve(process.env.RC_QA_ROOT || '.rc-release-dist'), 0);
  let browser;
  try {
    browser = await chromium.launch({headless: true, executablePath: process.env.CHROME, args: ['--mute-audio']});
    const opening = async (pattern, fail) => {
      const page = await browser.newPage();
      let release;
      const held = new Promise(resolve => { release = resolve; });
      await page.route(pattern, async route => {
        await held;
        if (fail) return route.fulfill({status: 503, body: 'offline'});
        await route.continue();
      });
      await page.goto(`http://127.0.0.1:${server.address().port}/rc/`, {waitUntil: 'domcontentloaded'});
      if (!fail) await page.waitForFunction(() => !!window.__gunsOnlyRC, null, {timeout: 90000});
      const reload = page.getByRole('link', {name: 'Reload', exact: true});
      await reload.waitFor({state: 'visible', timeout: 20000});
      assert.ok(await page.locator('#start').isDisabled());
      release();
      if (fail) {
        await page.getByRole('button', {name: 'Retry', exact: true}).waitFor();
      } else {
        await page.waitForFunction(() => !document.querySelector('#start').disabled, null, {timeout: 90000});
      }
      assert.equal(await reload.count(), 0, 'The loading prompt must go away on readiness or explicit failure');
      await page.close();
    };
    await opening('**/rc/assets/world/manifest.json', true);
    await opening(/\/rc\/assets\/buggy\.glb(\.gz)?$/, false);
    console.log('RC opening recovery passed for a failed map and a delayed car');
  } finally {
    await browser?.close();
    server.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
