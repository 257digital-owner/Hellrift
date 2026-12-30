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
    // Each phone wakes in the lobby, standing in the gate of its mode.
    const GATES = { square: [4800, 3500], coop: [3580, 909], royale: [7100, 1647], versus: [7335, 3573] };
    const enter = async (cls, name, mode) => {
      const context = await browser.newContext({ viewport: { width: 915, height: 412 }, screen: { width: 915, height: 412 }, deviceScaleFactor: 1, isMobile: true, hasTouch: true, serviceWorkers: 'block' });
      // Kept in reach, so that a line can be cut.
      await context.addInitScript(() => { const Real = window.WebSocket; window.WebSocket = class extends Real { constructor(...a) { super(...a); window.line = this; } }; });
      await context.addInitScript(([hero, cls, x, named]) => { if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ named, heroes: [{ ...hero, class: cls, level: 60, perks: ['WideReach', 'IronWill', 'Echo', 'Devout'], sockets: [null, null, null, null, null, null], gear: [null, null, null, null, null, null],
        story: { golden: 6 }, mark: { door: 'Companions', inn: false, measure: 2, x: x[0], y: x[1], life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] } }] })); }, [hero, cls, GATES[mode], mode !== 'square']);
      const p = await context.newPage();
      p.on('pageerror', e => problems.push(`online: ${e.message}`));
      // What the server tells this phone, so that the test can see where everybody is.
      const told = {};
      const net = { sent: {}, late: 0, last: null, words: 0 };
      p.on('websocket', ws => ws.on('framesent', f => { net.words += 1; try { const m = JSON.parse(f.payload); if (m.t === 'n') { net.sent[m.k] = Date.now(); net.last = m.k; } } catch { /* a voice */ } }));
      p.on('websocket', ws => ws.on('framereceived', f => { try { const m = JSON.parse(f.payload); if (m.t === 'n') { net.back = m.k; net.late = Date.now() - (net.sent[m.k] || 0); } } catch { /* a voice */ } }));
      p.on('websocket', ws => ws.on('framereceived', f => { try { const m = JSON.parse(f.payload); told[m.t] = m; } catch { /* not the game's */ } }));
      await p.goto('http://127.0.0.1:8000/?server=ws://127.0.0.1:10000'); await p.waitForTimeout(16000);
      return { p, context, name, cls, told, net, line: await context.newCDPSession(p) };
    };
    const at = (x, y) => [x * fit, y * fit];
    const lift = (q, points) => q.line.send('Input.dispatchTouchEvent', { type: points.length ? 'touchMove' : 'touchEnd', touchPoints: points });
    const down = (q, points) => q.line.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: points });
    const now = async () => (await (await fetch('http://127.0.0.1:10000/')).json());
    // The champions are on the second page of heroes.
    const ORDER = ['Barbarian', 'Wizard', 'Monk', 'Necromancer', 'DemonHunter', 'Crusader', 'Druid', 'Sorceress'];
    const begin = async q => {
      const n = ORDER.indexOf(q.cls);
      if (n >= 6) { await q.p.touchscreen.tap(...at(sw / 2 + 592, sh / 2 + 16)); await rest(q.p, 1500); }
      await q.p.touchscreen.tap(...at(sw / 2 - 555 + 185 * (n % 6) + 92, sh / 2)); await rest(q.p, 7000, 30);
    };
    // The panel at a gate: 0 anybody, 1 a room, 2 a friend's code. Then the keys of the code.
    const way = async (q, i) => { await q.p.touchscreen.tap(...at(sw / 2, sh / 2 - 54 + 54 * i)); await rest(q.p, 1500, 10); };
    const type = async (q, code) => { for (const d of code) { const i = d === '0' ? 10 : +d - 1; await q.p.touchscreen.tap(...at(sw / 2 + 62 + 82 * (i % 3), sh / 2 - 103 + 68 * Math.floor(i / 3))); await rest(q.p, 500, 6); } };
    // First the lobby itself: both are in it at once, see each other, become friends, and one calls the other to a match.
    {
      const pair = [];
      for (const [cls, name] of [['Crusader', 'Bobby'], ['Monk', 'Joe']]) pair.push(await enter(cls, name, 'square'));
      const [a, b] = pair, until = async (what, f) => { for (let i = 0; i < 60 && !f(); i++) await a.p.waitForTimeout(500); if (!f()) problems.push('the lobby: ' + what); };
      const tap = async (q, x, y) => { await q.p.touchscreen.tap(...at(x, y)); await rest(q.p, 1500, 10); };
      for (const q of pair) {
        await begin(q); await rest(q.p, 4000, 30);
        // The first time among others they are asked what to be called.
        const field = q.p.locator('#hr-ask input'); await field.waitFor({ timeout: 40000 }).catch(() => problems.push('the lobby: nobody was asked for a name'));
        if (q === pair[0]) await shot(q.p, 'lobby-name'); await field.fill(q.name).catch(() => { }); await q.p.locator('#hr-ask button').first().click().catch(() => { }); await rest(q.p, 1500, 10);
      }
      await until('the names are not seen', () => a.told.crowd && ['Bobby', 'Joe'].every(n => a.told.crowd.who.some(w => w.name === n)));
      await until('the two phones did not meet', () => a.told.crowd && a.told.crowd.who.length === 2 && a.told.sq && b.told.sq);
      console.log('MEASURE lobby: ' + JSON.stringify([a.told.crowd, a.told.sq]));
      await down(b, [lean(0, 0)]); await lift(b, [lean(-80, 0)]); await b.p.waitForTimeout(1200); await lift(b, []); await rest(a.p, 1000, 10);
      for (const q of pair) await shot(q.p, `lobby-together-${q.name}`);
      await tap(a, 46, 130); await shot(a.p, 'lobby-here'); await tap(a, sw / 2 + 270, sh / 2 - 121); await tap(a, sw / 2 + 299, sh / 2 - 183);
      await until('nobody was asked to be a friend', () => b.told.ask); await rest(b.p, 1000, 10); await shot(b.p, 'lobby-asked');
      await tap(b, sw / 2 - 116, 158); await until('they did not become friends', () => a.told.friend && b.told.friend);
      await until('a friend is not seen to be there', () => a.told.pals && a.told.pals.who.length === 1);
      // A phrase, and then words of their own.
      await tap(a, 178, 130); await shot(a.p, 'lobby-chat'); await tap(a, sw / 2 - 272, sh / 2 + 32); await until('the phrase was not heard', () => b.told.phrase);
      await tap(a, 178, 130); await tap(a, sw / 2 - 254, sh / 2 + 183); await a.p.locator('#hr-ask input').fill('meet me at the fountain').catch(() => problems.push('the lobby: nothing to write in')); await a.p.locator('#hr-ask button').first().click().catch(() => { });
      await until('the words did not arrive', () => b.told.say && b.told.say.text === 'meet me at the fountain'); await rest(b.p, 1200, 12); await shot(b.p, 'lobby-words'); await tap(a, sw / 2 + 299, sh / 2 - 183);
      // A status over the head, and a spell that the other sees.
      await tap(b, 178, 130); await tap(b, sw / 2 - 34, sh / 2 + 183); await b.p.locator('#hr-ask input').fill('ready for a duel').catch(() => problems.push('the lobby: no status can be written')); await b.p.locator('#hr-ask button').first().click().catch(() => { });
      await until('the status is not seen', () => a.told.crowd.who.some(w => w.status === 'ready for a duel')); await tap(b, sw / 2 + 299, sh / 2 - 183);
      let spell = 0; const watch = setInterval(() => { if (a.told.sq && a.told.sq.p.some(p => p.k > 0)) spell += 1; }, 20);
      for (let i = 0; i < 4 && !spell; i++) { await tap(b, sw - 280, sh - 112); await tap(b, sw - 112, sh - 112); }
      clearInterval(watch); if (!spell) problems.push('the lobby: a spell was not seen'); await shot(a.p, 'lobby-spell');
      await tap(a, 46, 130); await shot(a.p, 'lobby-friends'); await tap(a, sw / 2 + 270, sh / 2 - 121); await shot(a.p, 'lobby-invite'); await tap(a, sw / 2, sh / 2 + 42);
      await until('the friend was not called', () => b.told.call); await rest(b.p, 1000, 10); await shot(b.p, 'lobby-called');
      await tap(b, sw / 2 - 116, 158); await until('the call did not lead into the room', () => a.told.you && b.told.you && a.told.you.room === b.told.you.room);
      await rest(b.p, 1500, 10); await shot(b.p, 'lobby-room');
      const kept = await b.p.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save')); return [!!s.soul, s.friends]; });
      console.log('MEASURE lobby, kept in the save: ' + JSON.stringify(kept)); if (!kept[0] || (kept[1] || []).length !== 1) problems.push('the lobby: the friend is not in the save');
      for (const q of pair) await q.context.close();
      await new Promise(done => setTimeout(done, 3000));
    }
    for (const [cls, name] of [['Druid', 'Bobby'], ['Sorceress', 'Joe']]) players.push(await enter(cls, name, 'versus'));
    const [host, guest] = players;
    for (const q of players) { await begin(q); await rest(q.p, 4000, 30); }
    await shot(host.p, 'net-choose');
    await way(host, 1);
    for (let i = 0; i < 40 && !host.told.you; i++) await host.p.waitForTimeout(500);
    const room = (host.told.you || {}).room || '';
    await rest(host.p, 1000, 10); await shot(host.p, 'net-room');
    if (!/^\d{4}$/.test(room)) problems.push('no room was opened: ' + JSON.stringify(host.told.you));
    await way(guest, 2); await type(guest, room.slice(0, 2)); await shot(guest.p, 'net-code'); await type(guest, room.slice(2));
    await rest(guest.p, 1500, 10); await shot(guest.p, 'net-wait');
    if (!guest.told.you || guest.told.you.room !== room) problems.push('the code did not lead into the room');
    console.log('MEASURE online, waiting: ' + JSON.stringify(await now()));
    await players[0].p.waitForTimeout(16000);
    for (const q of players) await shot(q.p, `net-versus-${q.name}`);
    console.log('MEASURE online, fighting: ' + JSON.stringify(await now()));
    // Each makes for the other, striking all the while, through every round there is.
    for (const q of players) { await down(q, [lean(0, 0)]); await down(q, [lean(0, 0), hit]); }
    const seen = new Set();
    for (let i = 0, shots = 0; i < 600 && !players[0].told.end; i++) {
      for (const q of players) {
        const w = q.told.w, me = w && w.p.find(x => x.id === q.told.you.id), other = w && w.p.find(x => x.id !== q.told.you.id);
        if (!me || !other) continue;
        const dx = other.x - me.x, dy = other.y - me.y, d = Math.hypot(dx, dy) || 1, k = d > 60 ? 80 / d : 0;
        await lift(q, [lean(dx * k, dy * k), hit]);
        const at = `round ${w.round}, ${w.p.map(x => x.w).join(' to ')}`;
        if (!seen.has(at)) { seen.add(at); console.log(`MEASURE online, ${at}: apart ${d.toFixed(0)}, life ${w.p.map(x => x.l).join(' and ')}`); }
      }
      // Once, the guest's line is cut in the middle of it all.
      if (i === 6) { await guest.p.evaluate(() => window.line.close()); await rest(guest.p, 1500, 8); await shot(guest.p, 'net-cut'); }
      if (i % 25 === 12 && shots < 4) await shot(players[shots % 2].p, 'net-fight' + shots++);
      await players[0].p.waitForTimeout(400);
    }
    const last = players[0].told.w;
    console.log('MEASURE online, last word: ' + JSON.stringify(last && { round: last.round, p: last.p }));
    console.log('MEASURE online, ending: ' + JSON.stringify(players.map(q => q.told.end || null)));
    console.log('MEASURE online, taken up again: ' + JSON.stringify(guest.told.back || null));
    if (!guest.told.back) problems.push('the broken line was not taken up again');
    for (const q of players) { await lift(q, []); await rest(q.p, 1500, 8); await shot(q.p, `net-end-${q.name}`); q.told.start = null; }
    // Both want another.
    for (const q of players) { await q.p.touchscreen.tap(...at(sw / 2 + 120, sh / 2 + 113)); await rest(q.p, 800, 8); }
    for (let i = 0; i < 40 && !(host.told.start && guest.told.start); i++) await host.p.waitForTimeout(500);
    console.log('MEASURE online, once more: ' + JSON.stringify([host.told.start, guest.told.start]));
    if (!host.told.start || !guest.told.start) problems.push('a second match did not begin');
    await rest(host.p, 3000, 20); await shot(host.p, 'net-again');
    for (const q of players) await q.context.close();
    // Their places are kept a quarter of a minute, and then it is over.
    await new Promise(done => setTimeout(done, 22000));
    const after = await now();
    console.log('MEASURE online, afterwards: ' + JSON.stringify(after));
    if (after.matches > 0) problems.push('the match between two phones did not end');
    // Then co-op and Battle Royale, two phones each.
    for (const mode of ['coop', 'royale']) {
      const pair = [];
      for (const [cls, name] of [['Crusader', 'Bobby'], ['Wizard', 'Joe']]) pair.push(await enter(cls, name, mode));
      for (const q of pair) { await begin(q); await rest(q.p, 4000, 30); await way(q, 0); }
      await rest(pair[1].p, 3000, 20);
      if (pair[0].told.you) await pair[0].p.touchscreen.tap(...at(sw / 2 + 120, sh / 2 + 103));
      for (let i = 0; i < 40 && !pair[1].told.w; i++) await pair[0].p.waitForTimeout(1000);
      for (const q of pair) { await down(q, [lean(0, 0)]); await down(q, [lean(0, 0), hit]); }
      let most = 0, wave = 0, together = 0, chests = 0, powers = 0, thief = 0, walked = 0, struck = 0, bands = 0;
      for (let i = 0; i < (mode === 'coop' ? 110 : 320) && !pair[0].told.end; i++) {
        for (const q of pair) {
          const w = q.told.w, me = w && q.told.you && w.p.find(x => x.id === q.told.you.id); if (!me) continue;
          q.from ||= { x: me.x, y: me.y }; walked = Math.max(walked, Math.hypot(me.x - q.from.x, me.y - q.from.y)); if (w.m.some(x => x.l < 1)) struck = 1; bands = w.all || 0;
          together = Math.max(together, w.p.length); most = Math.max(most, w.m.length); wave = Math.max(wave, w.wave); chests = Math.max(chests, (w.c || []).length); powers = Math.max(powers, (w.o || []).length);
          if (w.m.some(x => x.kind === 'Thief') && !thief++) await shot(q.p, `net-${mode}-thief`);
          if (mode === 'royale' && chests && !q.chest) { q.chest = 1; await shot(q.p, `net-royale-chest-${q.name}`); }
          // In Battle Royale they go for the treasure first.
          const aims = mode === 'coop' ? (w.m.length ? w.m : (w.goal || []).length ? [{ x: w.goal[0], y: w.goal[1] }] : []) : i < 60 && (w.o || []).length + (w.c || []).length ? [...w.o, ...w.c] : w.p.filter(x => x.id !== me.id && x.up);
          const to = aims.sort((a, b) => Math.hypot(a.x - me.x, a.y - me.y) - Math.hypot(b.x - me.x, b.y - me.y))[0]; if (!to) continue;
          const dx = to.x - me.x, dy = to.y - me.y, d = Math.hypot(dx, dy) || 1, k = d > 40 ? 80 / d : 0;
          await lift(q, [lean(dx * k, dy * k), hit]);
        }
        if (i === (mode === 'coop' ? 60 : 30)) for (const q of pair) await shot(q.p, `net-${mode}-${q.name}`);
        await pair[0].p.waitForTimeout(400);
      }
      console.log(`MEASURE ${mode}: together ${together}, map ${JSON.stringify(pair[0].told.start && pair[0].told.start.map)}, wave ${wave}, creatures ${most}, bands ${bands}, walked ${Math.round(walked)}, struck ${struck}, chests ${chests}, powers ${powers}, thief ${thief}, line ${JSON.stringify(pair.map(q => [q.net.last, q.net.back, q.net.late, q.net.words]))}, ending ${JSON.stringify(pair.map(q => q.told.end || null))}`);
      if (together !== 2) problems.push(`${mode}: the two phones did not meet`);
      if (mode === 'coop' && (bands < 12 || most < 1 || walked < 300)) problems.push('co-op: the map was not walked');
      if (mode === 'royale' && !chests) problems.push('Battle Royale: no chest stood anywhere');
      if (mode === 'coop' && chests) problems.push('co-op has chests');
      if (mode === 'royale' && !pair[0].told.end) problems.push('Battle Royale did not end');
      for (const q of pair) { await lift(q, []); await shot(q.p, `net-${mode}-end-${q.name}`); await q.context.close(); }
    }
  }
  console.log(`PROBLEMS ${problems.length}`); problems.forEach(p => console.log(`PROBLEM ${p}`));
  if (problems.some(p => !/plugin/.test(p))) process.exitCode = 1;
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
