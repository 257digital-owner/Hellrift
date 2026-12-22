// Drives the real web build in Chrome as a phone would, and prints screenshots into the log.
const { chromium } = require('playwright-core');

const problems = [];
const HR = { w: 1150, h: 600 };

async function shot(page, name) {
  const data = (await page.screenshot({ type: 'jpeg', quality: 62, scale: 'css' })).toString('base64');
  for (let i = 0; i < data.length; i += 3000) console.log(`SHOT ${name} ${data.slice(i, i + 3000)}`);
  console.log(`SHOTEND ${name}`);
}

function watch(page, tag) {
  page.on('pageerror', e => problems.push(`${tag} pageerror: ${e.message}`));
  page.on('console', m => {
    if (m.type() === 'error') problems.push(`${tag} console: ${m.text()}`);
    console.log(`[${tag} console.${m.type()}] ${m.text().slice(0, 200)}`);
  });
}

async function measure(page, tag) {
  const m = await page.evaluate(() => {
    const c = document.getElementById('glcanvas');
    const r = c.getBoundingClientRect();
    return { inner: [innerWidth, innerHeight], screen: [screen.width, screen.height], density: devicePixelRatio,
      backing: [c.width, c.height], shown: [Math.round(r.width), Math.round(r.height)], full: !!document.fullscreenElement };
  });
  console.log(`MEASURE ${tag} ${JSON.stringify(m)}`);
  return m;
}

(async () => {
  const browser = await chromium.launch({
    channel: 'chrome',
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });

  // ---- phone held sideways ----
  const phone = await browser.newContext({
    viewport: { width: 915, height: 360 }, screen: { width: 915, height: 412 },
    deviceScaleFactor: 2.625, isMobile: true, hasTouch: true,
  });
  await phone.addInitScript(() => {
    // Listen to what actually reaches the speakers.
    window.__ctx = []; window.__starts = 0;
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...r) {
      if (to === this.context.destination && this.gain) {
        const c = this.context;
        if (!c.__an) { c.__an = c.createAnalyser(); c.__an.fftSize = 32768; window.__ctx.push(c); }
        connect.call(this, c.__an);
      }
      return connect.call(this, to, ...r);
    };
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...r) { window.__starts++; return start.apply(this, r); };
    window.__frames = 0; (function f() { window.__frames++; requestAnimationFrame(f); })();
  });
  const page = await phone.newPage();
  const sound = async tag => console.log(`MEASURE sound ${tag} ` + JSON.stringify(await page.evaluate(() => ({ starts: window.__starts, frames: window.__frames, ms: Math.round(performance.now()),
    ctx: window.__ctx.map(c => { const d = new Float32Array(32768); c.__an.getFloatTimeDomainData(d); let p = 0, q = 0; for (const x of d) { p = Math.max(p, Math.abs(x)); q += x * x; } return { state: c.state, rate: c.sampleRate, peak: +p.toFixed(3), rms: +Math.sqrt(q / d.length).toFixed(4) }; }) }))));
  watch(page, 'phone');
  await page.goto('http://127.0.0.1:8000/');
  await page.waitForTimeout(6000);
  await page.waitForTimeout(6000);
  let m = await measure(page, 'menu');
  await sound('menu-before-touch');
  await shot(page, 'menu');

  // Game units to screen pixels, the same way the page shrinks the canvas.
  const view = () => {
    const fit = Math.min(1, m.inner[0] / HR.w, m.inner[1] / HR.h);
    return { fit, sw: m.inner[0] / fit, sh: m.inner[1] / fit };
  };
  let { fit, sw, sh } = view();
  const css = (x, y) => ({ x: x * fit, y: y * fit });
  const card = css(sw / 2 - 555 + 92, sh / 2);
  await page.touchscreen.tap(card.x, card.y);
  await page.waitForTimeout(2500);
  m = await measure(page, 'game');
  ({ fit, sw, sh } = view());
  await shot(page, 'start');
  await sound('game');

  const cdp = await phone.newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const at = (id, x, y) => ({ id, ...css(x, y) });
  const stickHome = at(1, 170, sh - 130);
  const stickRight = at(1, 240, sh - 130);
  const sword = at(2, sw - 112, sh - 112);
  const skill1 = at(3, sw - 280, sh - 112);

  await touch('touchStart', [stickHome]);
  await page.waitForTimeout(200);
  await touch('touchMove', [stickRight]);
  await page.waitForTimeout(3000);
  await shot(page, 'moved');
  await touch('touchStart', [stickRight, sword]);
  await page.waitForTimeout(2000);
  await touch('touchStart', [stickRight, sword, skill1]);
  await page.waitForTimeout(150);
  await touch('touchMove', [stickRight, sword]);
  await page.waitForTimeout(700);
  await shot(page, 'fighting');
  await sound('fighting');
  await touch('touchEnd', []);

  const pause = css(sw - 214, 84);
  await page.touchscreen.tap(pause.x, pause.y);
  await page.waitForTimeout(1000);
  await shot(page, 'paused');
  await page.touchscreen.tap(pause.x - 200, pause.y + 100);
  await page.waitForTimeout(1000);
  await shot(page, 'resumed');
  const spk = css(sw - 214, 146);
  await page.touchscreen.tap(spk.x, spk.y);
  await page.waitForTimeout(1800);
  await sound('muted');

  // ---- turned upright, then sideways again ----
  await page.setViewportSize({ width: 412, height: 800 });
  await page.waitForTimeout(1500);
  await measure(page, 'upright');
  await shot(page, 'upright');
  await page.setViewportSize({ width: 915, height: 360 });
  await page.waitForTimeout(1500);
  await measure(page, 'sideways-again');
  await shot(page, 'sideways-again');
  await phone.close();

  // ---- desktop must still work with mouse and keys ----
  const desk = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  const pc = await desk.newPage();
  watch(pc, 'desktop');
  await pc.goto('http://127.0.0.1:8000/');
  await pc.waitForTimeout(12000);
  await measure(pc, 'desktop');
  await pc.mouse.click(1280 / 2 - 555 + 185 + 92, 720 / 2);
  await pc.waitForTimeout(1500);
  await pc.keyboard.down('d');
  await pc.waitForTimeout(2000);
  await pc.keyboard.up('d');
  await shot(pc, 'desktop');
  await desk.close();

  await browser.close();

  console.log(`PROBLEMS ${problems.length}`);
  problems.forEach(p => console.log(`PROBLEM ${p}`));
  if (problems.length) process.exit(1);
})().catch(e => { console.error(e); process.exit(1); });
