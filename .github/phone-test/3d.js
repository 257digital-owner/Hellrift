// Plays the 3D prototype in a phone-sized browser: photographs it, and checks from its own
// numbers that the cameras do what they should.
const { chromium } = require('playwright-core');
const problems = [];
async function shot(page, name) {
  const data = (await page.screenshot({ type: 'jpeg', quality: 70, scale: 'css', timeout: 120000 })).toString('base64');
  for (let i = 0; i < data.length; i += 3000) console.log(`SHOT ${name} ${data.slice(i, i + 3000)}`);
}
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const phone = await browser.newContext({ viewport: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true });
  const page = await phone.newPage();
  const said = new Map();
  const hear = p => {
    p.on('pageerror', e => { if (!e.message.includes('Using exceptions for control flow')) problems.push(`pageerror: ${e.message.slice(0, 400)}`); });
    p.on('console', m => { if (['error', 'warning'].includes(m.type())) { const t = m.text().slice(0, 300); said.set(t, (said.get(t) || 0) + 1); } });
  };
  hear(page);
  // Drawn small, because this machine has no graphics chip.
  await page.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=0.6');
  try { await page.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 }); }
  catch (e) {
    console.log('PROBLEM never became ready: ' + await page.evaluate(() => document.getElementById('words').textContent) + ' ' + JSON.stringify([...said])); process.exit(1);
  }
  console.log('MEASURE ready note: ' + await page.evaluate(() => document.getElementById('note').textContent + ' | ' + document.getElementById('words').textContent));
  await page.waitForTimeout(4000);
  const last = () => page.evaluate(() => JSON.parse(hrTrace[hrTrace.length - 1] || 'null'));
  const mark = () => page.evaluate(() => hrTrace.length);
  const since = n => page.evaluate(n => hrTrace.slice(n).map(l => JSON.parse(l)), n);
  const say = (what, s) => console.log(`MEASURE 3d ${what}: ${JSON.stringify(s)}`);
  const check = (what, ok) => { console.log(`MEASURE 3d check ${ok ? 'ok  ' : 'FAIL'} ${what}`); if (!ok) problems.push(what); };
  const cdp = await phone.newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const wait = ms => page.waitForTimeout(ms);
  const change = async () => { await page.touchscreen.tap(915 - 172, 29); await wait(4500); };
  const S = { id: 1, x: 110, y: 300 };
  const push = async (x, y, ms) => { await touch('touchStart', [S]); await touch('touchMove', [{ ...S, x: S.x + x * 60, y: S.y - y * 60 }]); await wait(ms); };
  const off = async () => { await touch('touchEnd', []); await wait(900); };
  const drag = async (dx, dy) => {
    const f = { id: 2, x: 560, y: 220 };
    await touch('touchStart', [f]);
    for (let i = 1; i <= 8; i++) { await touch('touchMove', [{ ...f, x: f.x + dx * i / 8, y: f.y + dy * i / 8 }]); await wait(120); }
    await off();
  };
  const turned = (a, b) => Math.abs(((b - a + Math.PI) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) - Math.PI);
  if (!(await last())) { await shot(page, '3d-stuck'); }
  else {
    let a = await last(); say('start', a); await shot(page, '3d-close');
    check('starts over the shoulder, with the hero left of the middle', !a.fixed && a.off[0] < -4);
    await drag(140, 0); let b = await last(); say('after dragging right', b); await shot(page, '3d-looked');
    check("dragging turns the close camera, as far as the thumb went", Math.abs(turned(a.yaw, b.yaw) - 0.37) < 0.08);
    await drag(-140, 0);
    await push(0, 1, 2600); await shot(page, '3d-run'); b = await last(); await off(); say('running north', b);
    check('pushing up runs away from the camera', b.at[1] < a.at[1] - 0.5 && turned(b.face, b.yaw) < 0.3);
    // Change over with the thumb still down.
    await push(0, -1, 2500); a = await last(); let n = await mark();
    await touch('touchStart', [{ ...S, y: S.y + 60 }, { id: 3, x: 915 - 172, y: 29 }]); await wait(300);
    await touch('touchEnd', [{ ...S, y: S.y + 60 }]); await wait(4500); b = await last(); await shot(page, '3d-fixed');
    const over = await since(n); await off();
    say('changed over while running', b); say('frames on the way', over.filter(s => s.mix > 0 && s.mix < 1).map(s => [s.t, s.mix, s.eye, s.fov]));
    check('the button gives the fixed camera', b.fixed && b.mix === 1);
    check('a held thumb keeps its direction through the change', over.filter(s => s.stick[1] !== 0).every(s => turned(s.way, a.way) < 0.2));
    a = await last(); await drag(160, 60); b = await last();
    check('dragging does not turn the fixed camera', turned(a.yaw, b.yaw) < 0.002 && Math.abs(a.tip - b.tip) < 0.002);
    await push(-1, 0, 2500); b = await last(); await shot(page, '3d-fixed-west'); await off(); say('fixed, walking west', b);
    check('pushing left goes left in the picture', b.at[0] < a.at[0] - 0.3);
    check('the camera has not moved', a.zone !== b.zone || (a.eye[0] === b.eye[0] && a.eye[2] === b.eye[2]));
    await push(0, 1, 9000); await shot(page, '3d-fixed-north'); await off(); say('fixed, going north', await last());
    await push(1, 0.2, 7000); await shot(page, '3d-fixed-east'); await off(); say('fixed, going east', await last());
    await page.keyboard.press('v', { delay: 400 }); await wait(4500); b = await last(); say('V', b); await shot(page, '3d-back');
    check('V goes back over the shoulder', !b.fixed && b.mix === 0);
    check('it comes in behind the hero', turned(b.yaw, b.face) < 0.1);
    n = await mark(); await push(1, 0, 6000); await off(); const wall = await since(n);
    check('the close camera stays out of the walls', wall.every(s => s.fixed || s.clear > 0.05)); await shot(page, '3d-wall');
    const all = await since(0);
    say('frames a second here, without a graphics chip', all[all.length - 1].fps);
  }
  // Inside another page, as an arcade would hold it.
  await page.close();
  const arcade = await phone.newPage(); hear(arcade);
  await arcade.route('**/arcade.html', r => r.fulfill({ contentType: 'text/html', body: '<body style="margin:0;background:#234"><iframe id="g" src="/3d/?watch=1&sharp=0.5" allow="fullscreen" style="position:absolute;left:90px;top:30px;width:730px;height:340px;border:0"></iframe></body>' }));
  await arcade.goto('http://127.0.0.1:8000/arcade.html');
  const frame = await (await arcade.$('#g')).contentFrame();
  try {
    await frame.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await arcade.waitForTimeout(3000);
    await arcade.touchscreen.tap(90 + 730 - 172 * 340 / 412, 30 + 29 * 340 / 412); await arcade.waitForTimeout(4500);
    const s = await frame.evaluate(() => JSON.parse(hrTrace[hrTrace.length - 1]));
    check('it plays inside another page', s.fixed); await shot(arcade, '3d-arcade');
  } catch (e) { problems.push('inside another page: ' + e.message.slice(0, 200)); }
  await arcade.close();
  // The fight: begun with a thumb, then played by the game itself.
  const fight = await phone.newPage(); hear(fight);
  try {
    await fight.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=0.6');
    await fight.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await fight.waitForTimeout(2000);
    const now = () => fight.evaluate(() => JSON.parse(hrTrace[hrTrace.length - 1]));
    check('the town is quiet at first', (await now()).phase === 'Calm');
    await fight.touchscreen.tap(915 - 64, 412 - 64); await fight.waitForTimeout(9000);
    let s = await now(); say('after tapping the mace', s);
    check('tapping the mace opens the Rift', s.phase === 'Fight' && s.wave === 1 && s.foes > 0); await shot(fight, '3d-wave1');
    // The four skills, by their buttons: from the right edge and from the bottom.
    for (const [i, [x, y]] of [[160, 64], [147, 112], [112, 147], [64, 160]].entries()) {
      await fight.touchscreen.tap(915 - x, 412 - y); await fight.waitForTimeout(1200); await shot(fight, '3d-skill' + (i + 1));
      await fight.waitForTimeout(1500);
    }
    s = await now(); say('after the four skills', s);
    check('the four skill buttons cast', s.used >= 4);
    for (const w of [1, 5]) {
      await fight.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=0.6&play=' + w);
      await fight.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
      await fight.waitForTimeout(45000); s = await now(); say('played by itself from wave ' + w, s); await shot(fight, '3d-play' + w);
      check('it fights by itself from wave ' + w, s.phase !== 'Calm' && (s.kills > 0 || (s.warden >= 0 && s.warden < 1)));
    }
  } catch (e) { problems.push('the fight: ' + e.message.slice(0, 200)); }
  await fight.close();
  // The Painted Gate's levels: each one's floor from the start, and two of their Guardians.
  const gate = await phone.newPage(); hear(gate);
  try {
    // Every hero somewhere, and every level both quiet and in the middle of its last fight.
    const heroes = ['Barbarian', 'Wizard', 'Monk', 'Necromancer', 'DemonHunter', 'Crusader', 'Druid', 'Sorceress', 'Paladin', 'Hexer', 'Huntress', 'Assassin'];
    for (const [i, hero] of heroes.entries()) {
      const n = i % 6 + 1, play = i < 6 ? 0 : 5;
      await gate.goto(`http://127.0.0.1:8000/3d/?watch=1&sharp=0.8&gate=${n}&hero=${hero}` + (play ? `&play=${play}` : ''));
      await gate.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
      await gate.waitForTimeout(play ? 20000 : 5000); await shot(gate, `3d-gate${n}-${hero}`);
      const s = await gate.evaluate(() => JSON.parse(hrTrace[hrTrace.length - 1]));
      check(`level ${n} opens in 3D for ${hero}`, play ? s.phase !== 'Calm' : s.phase === 'Calm');
      if (!play) { await gate.touchscreen.tap(915 - 172, 29); await gate.waitForTimeout(4000); await shot(gate, `3d-gate${n}-wide`); }
    }
    // The six of the old company in a fight.
    for (const hero of heroes.slice(0, 6)) {
      await gate.goto(`http://127.0.0.1:8000/3d/?watch=1&sharp=0.8&gate=${heroes.indexOf(hero) + 1}&hero=${hero}&play=2`);
      await gate.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
      await gate.waitForTimeout(14000); await shot(gate, `3d-fight-${hero}`);
      const s = await gate.evaluate(() => JSON.parse(hrTrace[hrTrace.length - 1])); say(hero + ' fighting', s);
      check(`the ${hero} fights`, s.phase !== 'Calm');
    }
    // A hero from the 2D game: what they do is written down for it, and the way on is the next level.
    await gate.evaluate(() => { localStorage.setItem('hellrift-3d', 'Monk 1.200 1.100'); localStorage.removeItem('hellrift-3d-done'); });
    await gate.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=0.6&gate=2&keep=1&play=1');
    await gate.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await gate.waitForTimeout(40000);
    const done = await gate.evaluate(() => localStorage.getItem('hellrift-3d-done')); say('written down', done);
    check('what a hero does in 3D is written down', /^Monk 2 [1-9]\d* (left|won)$/.test(done || ''));
    await gate.evaluate(() => hr3dNext()); await gate.waitForURL(/gate=3/, { timeout: 20000 }).catch(() => {});
    check('one level leads to the next', gate.url().includes('gate=3'));
    // From the program on a PC: the hero comes in the address, and what is won goes home by its own door.
    await gate.route('http://127.0.0.1:8001/**', r => r.fulfill({ contentType: 'text/html', body: '<title>home</title>' }));
    await gate.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=0.6&gate=2&hero=Monk%201%201%20-&home=8001-0123456789abcdef');
    const asked = gate.url(); await gate.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await gate.evaluate(() => { hr3dDone(20, true); document.getElementById('flat').click(); });
    await gate.waitForURL(/:8001\//, { timeout: 60000 }).catch(() => {});
    console.log('MEASURE from a PC: ' + asked + ' then ' + gate.url());
    check('what is won goes home to a PC', gate.url().startsWith('http://127.0.0.1:8001/0123456789abcdef?done=Monk%202%2020%20won'));
  } catch (e) { problems.push('a level in 3D: ' + e.message.slice(0, 200)); }
  await gate.close();
  // Two photographs as sharp as a phone shows them.
  const fine = await phone.newPage(); hear(fine);
  await fine.goto('http://127.0.0.1:8000/3d/?watch=1&sharp=1.5');
  try {
    await fine.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
    await fine.waitForTimeout(6000); await shot(fine, '3d-fine-close');
    await fine.touchscreen.tap(915 - 172, 29); await fine.waitForTimeout(9000); await shot(fine, '3d-fine-fixed');
  } catch (e) { problems.push('sharp: ' + e.message.slice(0, 200)); }
  await fine.close();
  try { await require('./bench.js')(phone, l => console.log(l)); } catch (e) { problems.push('bench: ' + e.message.slice(0, 200)); }
  for (const [t, n] of said) console.log(`SAID ${n}x ${t}`);
  for (const p of problems) console.log('PROBLEM ' + p);
  console.log(`PROBLEMS ${problems.length}`);
  await browser.close();
})();
