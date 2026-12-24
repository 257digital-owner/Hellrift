// Films the 3D game playing by itself, one picture at a time, so that the film
// runs smoothly however slowly this machine draws.
const { chromium } = require('playwright-core');
const { execFileSync } = require('child_process');
const fs = require('fs');
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const phone = await browser.newContext({ viewport: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true });
  const page = await phone.newPage();
  fs.mkdirSync('/tmp/film', { recursive: true });
  let n = 0;
  // One twentieth of a second of the game, and its picture.
  const frame = async () => {
    const was = await page.evaluate(() => { owed = 1; return hrTrace.length; });
    await page.waitForFunction(w => owed === 0 && hrTrace.length >= w + 3, was, { timeout: 60000, polling: 'raf' });
    const path = `/tmp/film/${String(n).padStart(4, '0')}.jpg`;
    await page.screenshot({ path, type: 'jpeg', quality: 84, scale: 'css', timeout: 60000 });
    // A few of them are shown by themselves.
    if (n % 18 === 9) {
      const data = fs.readFileSync(path).toString('base64');
      for (let i = 0; i < data.length; i += 3000) console.log(`SHOT film-${String(n).padStart(3, '0')} ${data.slice(i, i + 3000)}`);
    }
    n++;
  };
  // The game plays by itself: the third wave, then the Warden.
  for (const [wave, frames] of [[3, 150], [5, 190]]) {
    await page.goto('http://127.0.0.1:8000/3d/?watch=1&film=1&sharp=1&play=' + wave);
    await page.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await page.waitForTimeout(4000);
    for (let i = 0; i < frames; i++) { await frame(); }
  }
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', '20', '-i', '/tmp/film/%04d.jpg', '-c:v', 'libx264', '-preset', 'slow', '-crf', '27', '-pix_fmt', 'yuv420p', '-vf', 'scale=914:412', '-movflags', '+faststart', '/tmp/film.mp4']);
  const data = fs.readFileSync('/tmp/film.mp4').toString('base64');
  console.log(`MEASURE film: ${n} pictures, ${data.length} letters`);
  for (let i = 0; i < data.length; i += 3000) console.log(`FILM ${data.slice(i, i + 3000)}`);
  await browser.close();
})();
