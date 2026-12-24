// Films the 3D prototype being played with two thumbs, one picture at a time, so that the film
// runs smoothly however slowly this machine draws.
const { chromium } = require('playwright-core');
const { execFileSync } = require('child_process');
const fs = require('fs');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const phone = await browser.newContext({ viewport: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true });
  const page = await phone.newPage();
  await page.goto('http://127.0.0.1:8000/3d/?watch=1&film=1&sharp=1');
  await page.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
  await page.waitForTimeout(5000);
  const cdp = await phone.newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  fs.mkdirSync('/tmp/film', { recursive: true });
  let n = 0;
  // One twentieth of a second of the game, and its picture.
  const frame = async () => {
    const was = await page.evaluate(() => { owed = 1; return hrTrace.length; });
    await page.waitForFunction(w => owed === 0 && hrTrace.length >= w + 3, was, { timeout: 60000, polling: 'raf' });
    await page.screenshot({ path: `/tmp/film/${String(n++).padStart(4, '0')}.jpg`, type: 'jpeg', quality: 80, scale: 'css', timeout: 60000 });
  };
  const frames = async k => { for (let i = 0; i < k; i++) await frame(); };
  const S = { id: 1, x: 110, y: 300 }, L = { id: 2, x: 560, y: 220 }, C = { id: 3, x: 915 - 62, y: 56 };
  const stick = (x, y) => ({ ...S, x: S.x + x * 60, y: S.y - y * 60 });
  const press = async p => { await touch('touchStart', [p]); await frame(); };
  const lift = async () => { await touch('touchEnd', []); await frame(); };
  const slide = async (from, dx, k) => { for (let i = 1; i <= k; i++) { await touch('touchMove', [{ ...from, x: from.x + dx * i / k }]); await frame(); } };
  const tapCam = async held => {
    await touch('touchStart', held ? [held, C] : [C]); await frame();
    await touch('touchEnd', held ? [held] : []); await frame();
  };

  await frames(20);
  await press(L); await slide(L, 150, 24); await slide({ ...L, x: L.x + 150 }, -150, 24); await lift();
  await press(S); await touch('touchMove', [stick(0, 1)]); await frames(50);
  await touch('touchMove', [stick(-0.5, 0.85)]); await frames(20);
  await touch('touchMove', [stick(0, -1)]); await frames(30);
  await tapCam(stick(0, -1)); await frames(40);
  await lift(); await press(S);
  await touch('touchMove', [stick(-1, 0)]); await frames(40);
  await touch('touchMove', [stick(0, 1)]); await frames(70);
  await touch('touchMove', [stick(1, 0.2)]); await frames(60);
  await lift(); await frames(10);
  await tapCam(); await frames(40);

  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', '20', '-i', '/tmp/film/%04d.jpg', '-c:v', 'libx264', '-preset', 'slow', '-crf', '27', '-pix_fmt', 'yuv420p', '-vf', 'scale=914:412', '-movflags', '+faststart', '/tmp/film.mp4']);
  const data = fs.readFileSync('/tmp/film.mp4').toString('base64');
  console.log(`MEASURE film: ${n} pictures, ${data.length} letters`);
  for (let i = 0; i < data.length; i += 3000) console.log(`FILM ${data.slice(i, i + 3000)}`);
  await browser.close();
})();
