const { chromium } = require('playwright-core');
const problems = [];
let stage = 'start';
async function shot(page, name) {
  stage = name;
  const data = (await page.screenshot({ type: 'jpeg', quality: 62, scale: 'css' })).toString('base64');
  for (let i = 0; i < data.length; i += 3000) console.log(`SHOT ${name} ${data.slice(i, i + 3000)}`);
}
const item = (slot, rarity, power, name, bonuses) => ({ slot, rarity, power, name, bonuses });
const hero = { class: 'Crusader', level: 10, xp: 40, gold: 812, rift: 4, stones: [4, 0, 1, 0, 0, 0, 0, 2], sockets: [null, null, 'VultureEye', null, null, null], kills: 240, gear: [item('Weapon', 'Rare', 48, 'Barrow Weapon of Ruin', [['Damage', 8]]), null, null, null, null, null], bag: [] };
// The machine this runs on may draw three pictures a second or thirty, and the game goes by pictures.
const drawn = (page, n) => page.evaluate(n => new Promise(done => { const end = setTimeout(done, 25000); const next = () => { if (n-- > 0) requestAnimationFrame(next); else { clearTimeout(end); done(); } }; next(); }), n);
const rest = (page, ms, n = 14) => Promise.all([page.waitForTimeout(ms), drawn(page, n)]);
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const fit = Math.min(1, 915 / 1150, 412 / 600), sw = 915 / fit, sh = 412 / fit;
  const hit = { id: 2, x: (sw - 112) * fit, y: (sh - 112) * fit };
  const lean = (x, y) => ({ id: 1, x: (130 + x) * fit, y: (sh - 130 + y) * fit });
  // Two phones meet at the Companion's Gate and fight; then one of them plays co-op alone.
  {
    const players = [];
    for (const [cls, name] of [['Druid', 'Bobby'], ['Sorceress', 'Joe']]) {
      const context = await browser.newContext({ viewport: { width: 915, height: 412 }, screen: { width: 915, height: 412 }, deviceScaleFactor: 1, isMobile: true, hasTouch: true, serviceWorkers: 'block' });
      await context.addInitScript(([hero, cls]) => { if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ heroes: [{ ...hero, class: cls, level: 60, perks: ['WideReach', 'IronWill', 'Echo', 'Devout'], sockets: [null, null, null, null, null, null], gear: [null, null, null, null, null, null],
        story: { golden: 6 }, mark: { door: null, inn: false, measure: 2, x: 4690, y: 4570, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] } }] })); }, [hero, cls]);
      const p = await context.newPage();
      p.on('pageerror', e => problems.push(`online: ${e.message}`));
      await p.goto('http://127.0.0.1:8000/?server=ws://127.0.0.1:10000'); await p.waitForTimeout(16000);
      players.push({ p, context, name, cls, line: await context.newCDPSession(p) });
    }
    const at = (x, y) => [x * fit, y * fit];
    const lift = (q, points) => q.line.send('Input.dispatchTouchEvent', { type: points.length ? 'touchMove' : 'touchEnd', touchPoints: points });
    const down = (q, points) => q.line.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: points });
    const now = async () => (await (await fetch('http://127.0.0.1:10000/')).json());
    // The champions are on the second page of heroes.
    const begin = async q => { await q.p.touchscreen.tap(...at(sw / 2 + 592, sh / 2 + 16)); await rest(q.p, 1500); await q.p.touchscreen.tap(...at(sw / 2 - 555 + 185 * (q.cls === 'Druid' ? 0 : 1) + 92, sh / 2)); await rest(q.p, 7000, 30); };
    const choose = async (q, i) => { await rest(q.p, 2500); await shot(q.p, `net-choose-${q.name}`); await q.p.touchscreen.tap(...at(sw / 2, sh / 2 - 187 + 134 + 58 * i + 25)); await rest(q.p, 1500); };
    for (const q of players) { await begin(q); await choose(q, 2); }
    await shot(players[1].p, 'net-wait');
    console.log('MEASURE online, waiting: ' + JSON.stringify(await now()));
    await players[0].p.waitForTimeout(16000);
    for (const q of players) await shot(q.p, `net-versus-${q.name}`);
    console.log('MEASURE online, fighting: ' + JSON.stringify(await now()));
    // Up to the middle from both sides, striking all the while.
    for (const [i, q] of players.entries()) { await down(q, [lean(0, 0)]); await down(q, [lean(0, 0), hit]); await lift(q, [lean(0, i ? 80 : -80), hit]); }
    await players[0].p.waitForTimeout(2600);
    for (const q of players) { await lift(q, []); await down(q, [hit]); }
    for (let i = 0; i < 4; i++) { await players[0].p.waitForTimeout(4000); await shot(players[i % 2].p, 'net-fight' + i); }
    for (let i = 0; i < 40 && (await now()).matches > 0; i++) await players[0].p.waitForTimeout(3000);
    for (const q of players) { await lift(q, []); await shot(q.p, `net-end-${q.name}`); }
    const after = await now();
    console.log('MEASURE online, afterwards: ' + JSON.stringify(after));
    if (after.matches > 0) problems.push('the match between two phones did not end');
    await players[1].context.close();
    const q = players[0];
    await q.p.reload(); await q.p.waitForTimeout(16000); await begin(q); await choose(q, 0); await q.p.touchscreen.tap(...at(sw / 2 + 120, sh / 2 + 103)); await q.p.waitForTimeout(9000);
    await down(q, [hit]);
    for (let i = 0; i < 3; i++) { await q.p.waitForTimeout(5000); await shot(q.p, 'net-coop' + i); }
    console.log('MEASURE online, co-op: ' + JSON.stringify(await now()));
    if ((await now()).matches !== 1) problems.push('co-op did not begin');
    await q.context.close();
  }
  console.log(`PROBLEMS ${problems.length}`); problems.forEach(p => console.log(`PROBLEM ${p}`));
  if (problems.some(p => !/plugin/.test(p))) process.exitCode = 1;
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
