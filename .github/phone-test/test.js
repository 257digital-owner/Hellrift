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
  const phone = await browser.newContext({ viewport: { width: 915, height: 412 }, screen: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true, serviceWorkers: 'block' });
  await phone.addInitScript(h => { if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ named: true, heroes: [h] })); }, hero);
  const page = await phone.newPage();
  page.on('pageerror', e => problems.push(`pageerror: ${e.message}`));
  page.on('console', m => { if (m.type() === 'error' || m.type() === 'warning') problems.push(`after ${stage}: ${m.text().slice(0, 200)}`); });
  const saved = async tag => { const s = JSON.parse(await page.evaluate(() => localStorage.getItem('hellrift-save')));
    console.log(`MEASURE save ${tag} ` + s.heroes.map(h => `${h.class} lv${h.level} rift${h.rift} chapter=${h.story && h.story.chapter} attrs=${h.attrs} perks=${h.perks} stones=${h.stones} sockets=${h.sockets} peril=${h.peril} look=${JSON.stringify(h.look)}`).join(' | ')); };
  const fit = Math.min(1, 915 / 1150, 412 / 600), sw = 915 / fit, sh = 412 / fit;
  const tap = async (x, y, ms = 1200) => { await page.touchscreen.tap(x * fit, y * fit); await rest(page, ms); };
  // The two buttons of the world map: back to town (0) and close (1).
  const notes = Math.min(480, Math.max(330, sw * 0.36)), half = (notes - 42) / 2;
  const mapButton = i => [sw - notes - 24 + (i ? 28 + half * 1.62 : 14 + half * 0.62), sh - 65];
  const fx = sw / 2 - 480, fy = Math.max(62, sh / 2 - 262);
  // Holding the game back a few seconds keeps the loading screen up long enough to photograph.
  const late = async route => { await new Promise(done => setTimeout(done, 4000)); await route.continue(); };
  await page.route('**/*.wasm', late);
  await page.goto('http://127.0.0.1:8000/'); await page.waitForTimeout(700); await shot(page, 'splash'); await page.waitForTimeout(1900); await shot(page, 'loading'); await page.waitForTimeout(12400);
  await page.unroute('**/*.wasm', late);
  await shot(page, 'menu');
  const card = async i => { await tap(sw / 2 - 555 + 185 * i + 92, sh / 2, 3500); await drawn(page, 30); };
  await card(5);                                   // the old-format Crusader, level 10
  await shot(page, 'powers');
  await tap(sw / 2 - 435 + 140, sh / 2 + 40, 2500); // first power
  await page.waitForTimeout(3500);
  await shot(page, 'powers2');
  await tap(sw / 2 + 0, sh / 2 + 40, 3000);         // second evolution: the winged form
  await shot(page, 'winged');
  await saved('evolved');
  await tap(sw - 240, 96);
  await tap(fx + 478 + 65, fy + 30); await tap(fx + 150, fy + 58 + 21); await tap(fx + 344 + 30, fy + 402 + 26); // gear tab, the weapon, the first gem
  await shot(page, 'gems');
  await tap(fx + 478 + 138 + 65, fy + 30);         // growth tab
  await tap(fx + 330 + 27, fy + 112 + 24); await tap(fx + 330 + 27, fy + 112 + 24);
  await shot(page, 'growth');
  await tap(fx + 478 + 276 + 65, fy + 30);         // look tab
  // Full looks: put one on, keep it, take it back, and put the kept one on again.
  const panelX = fx + 436, panelW = Math.min(700, sw - 14 - panelX), shelfX = panelX + 140, shelfW = panelW - 154;
  const worn = () => page.evaluate(() => { const h = JSON.parse(localStorage.getItem('hellrift-save')).heroes.slice(-1)[0]; return JSON.stringify([h.look.outfit, h.look.wings, h.look.aura, (h.wardrobe || []).map(l => l && l.outfit)]); });
  const steps = [];
  const dress = async (name, x, y) => { await tap(x, y, 2200); steps.push(`${name} ${await worn()}`); };
  await dress('high court', shelfX + shelfW * 0.75, fy + 62 + 75 * 3.5); await shot(page, 'look');
  await dress('kept', shelfX + shelfW / 6, fy + 62 + 450 - 26);
  await dress('undone', panelX + panelW - 63, fy + 30);
  await dress('worn again', shelfX + shelfW / 6, fy + 62 + 450 - 84); await shot(page, 'look-own');
  console.log('MEASURE looks: ' + steps.join(' | '));
  if (steps.join() !== 'high court [4,5,1,[null,null,null]],kept [4,5,1,[4,null,null]],undone [0,0,0,[4,null,null]],worn again [4,5,1,[4,null,null]]') { problems.push('looks: ' + steps.join(' | ')); }
  await tap(fx + 960 - 35, fy + 30);
  await tap(sw - 298, sh - 300, 250); await shot(page, 'dodge');
  await page.waitForTimeout(9000); await shot(page, 'fight');
  await tap(sw - 240, 36); await shot(page, 'pause'); await tap(sw / 2 - 133, sh / 2 + 45, 900); await saved('save-button');
  await tap(sw / 2 + 133, sh / 2 + 45, 2500);       // save and quit
  await card(0); await shot(page, 'cutscene');     // a brand new hero: the opening plays first
  await tap(sw - 70, 35, 1500); await shot(page, 'mirror'); // skip it
  await tap(476, 560, 3500);
  await shot(page, 'begun');
  await page.route('**/*.wasm', late);
  await page.reload(); await page.waitForTimeout(2600); await shot(page, 'loading-hero');
  const painting = await page.evaluate(() => [document.getElementById('art').style.backgroundImage, JSON.parse(localStorage.getItem('hellrift-save')).heroes.slice(-1)[0].class]);
  console.log('MEASURE loading painting: ' + painting.join(' for '));
  if (!painting[0].includes('loading.jpg')) { problems.push('wrong loading painting: ' + painting.join(' for ')); }
  await page.waitForTimeout(12400); await saved('reloaded'); await page.unroute('**/*.wasm', late); await shot(page, 'menu-after');
  await card(0); await page.waitForTimeout(5000); await shot(page, 'resumed');
  // Walk up to the captain, hear her out, look at the map, then go west and fight.
  const cdp = await phone.newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const hit = { id: 2, x: (sw - 112) * fit, y: (sh - 112) * fit };
  const lean = (x, y) => ({ id: 1, x: (130 + x) * fit, y: (sh - 130 + y) * fit });
  await touch('touchStart', [lean(0, 0)]); await touch('touchMove', [lean(-60, -50)]);
  await page.waitForTimeout(3500); await touch('touchEnd', []); await shot(page, 'talk');
  for (let i = 0; i < 8; i++) await tap(sw / 2, sh - 120, 2600);
  await shot(page, 'chapter'); await saved('after-talk');
  await tap(sw - 110, 80, 2500); await shot(page, 'world-map'); await tap(...mapButton(1), 2500); await shot(page, 'map-closed');
  await touch('touchStart', [lean(0, 0)]); await touch('touchStart', [lean(0, 0), hit]); await touch('touchMove', [lean(-80, 0), hit]);
  for (let i = 0; i < 8; i++) { await page.waitForTimeout(2500); await shot(page, 'west' + i); }
  await touch('touchEnd', []); await saved('end');
  // Every skill once, to see its shape.
  for (const [i, [x, y]] of [[280, 112], [257.5, 196], [196, 257.5], [112, 280]].entries()) { await page.touchscreen.tap((sw - x) * fit, (sh - y) * fit); await page.waitForTimeout(450); await shot(page, 'skill' + i); await page.waitForTimeout(1500); }
  // An old save from inside the inn, which is gone: the hero comes back to the town square.
  await page.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
    const h = s.heroes.find(h => h.class === 'Crusader');
    h.mark = { door: null, inn: true, x: 960, y: 1000, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
    localStorage.setItem('hellrift-save', JSON.stringify(s)); });
  await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(6000); await shot(page, 'town');
  const woke = await page.evaluate(() => JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader').mark);
  console.log(`MEASURE from the old inn to: ${JSON.stringify(woke && [woke.door, woke.inn, woke.x, woke.y])}`);
  if (!woke || woke.inn || woke.door) problems.push('a save from the old inn does not come back to town');
  // The Golden Mask's quest, step by step, each from a save that has come that far.
  const quest = async (golden, x, y, name) => {
    await page.evaluate(([golden, x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader');
      h.level = 60; h.perks = ['WideReach', 'IronWill', 'Echo', 'Devout']; h.story.golden = golden; h.story.golden_aside = false; h.story.fifth_defeated = golden >= 6;
      h.mark = { door: null, inn: false, measure: 2, x, y, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [golden, x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(6000); await shot(page, name);
  };
  const come = () => page.evaluate(() => JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader').story.golden);
  const walk = async (x, y, ms) => { await touch('touchStart', [lean(0, 0)]); await touch('touchMove', [lean(x, y)]); await page.waitForTimeout(ms); await touch('touchEnd', []); await page.waitForTimeout(1500); };
  await quest(0, 7846, 5254, 'gold-mask'); await walk(45, -75, 450); await shot(page, 'gold-talk');
  await tap(sw / 2, sh - 120, 2600); await tap(sw / 2, sh - 120, 600); await shot(page, 'gold-light'); await page.waitForTimeout(2600); await shot(page, 'gold-arrow');
  await quest(1, 4176, 3516, 'gold-trolls');
  await touch('touchStart', [hit]);
  for (let i = 0; i < 4; i++) { await page.waitForTimeout(6000); await shot(page, 'gold-fight' + i); }
  await touch('touchEnd', []);
  await quest(4, 4224, 5674, 'gold-gate'); await page.waitForTimeout(3000); await shot(page, 'gold-scene');
  await tap(sw / 2, sh / 2, 2500); await shot(page, 'gold-scene2'); await tap(sw - 70, 35, 6000); await shot(page, 'gold-lobby');
  // The Golden Gate stands in town now, and leads to the lobby.
  await quest(5, 7896, 5354, 'gold-town'); await quest(5, 7896, 5180, 'gold-in'); await page.waitForTimeout(9000); await tap(sw - 70, 35, 6000); await shot(page, 'gold-lobby2');
  await quest(6, 6396, 6174, 'gold-companions');
  console.log(`MEASURE golden quest came to: ${await come()}`);
  await quest(6, 8306, 5209, 'oblivion-gate');
  // Both gates open and five levels won: he sends the hero on, map by map.
  await quest(6, 7846, 5254, 'town-mask');
  await page.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save')); const h = s.heroes.find(h => h.class === 'Crusader');
    h.mark = { door: 'Companions', inn: false, measure: 2, x: 3805, y: 3615, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] }; localStorage.setItem('hellrift-save', JSON.stringify(s)); });
  await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(4000); await shot(page, 'lobby-mask'); await walk(0, -85, 450); await shot(page, 'gold-send');
  for (const [n, region, x, y] of [[0, 0, 5100, 3812], [3, 3, 5640, 6220], [5, 5, 8580, 6512]]) {
    await page.evaluate(([n, region, x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader');
      h.story.golden = 6; h.story.fifth_rift = true; h.story.errand = n; h.story.errand_on = true;
      h.mark = { door: { Region: region }, inn: false, measure: 2, x, y, life: 1, wave: 5, seed: 7, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [n, region, x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(4000); await shot(page, `errand${n + 1}`); await page.waitForTimeout(3500); await shot(page, `errand${n + 1}-later`);
  }
  // Faces and boots, seen close by, coming towards the viewer. The first of them wears a dye, which is to stay off his face.
  const kept = await page.evaluate(() => localStorage.getItem('hellrift-save'));
  for (const [i, cls, outfit] of [[0, 'Barbarian', 4], [2, 'Monk', 0], [3, 'Necromancer', 0], [4, 'DemonHunter', 0], [1, 'Wizard', 0]]) {
    await page.evaluate(([kept, cls, outfit]) => { const s = JSON.parse(kept); const h = s.heroes.find(h => h.class === 'Crusader');
      h.class = cls; h.level = 28; h.look = { ...h.look, outfit, wings: 0, aura: 0, build: 0 }; h.story.errand_on = false;
      h.mark = { door: null, inn: false, measure: 2, x: 7306, y: 5594, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      s.heroes = [h]; localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [kept, cls, outfit]);
    await page.reload(); await page.waitForTimeout(15000); await card(i); await page.waitForTimeout(5000);
    await walk(8, 85, 700); await shot(page, `close-${cls}`); 
  }
  await page.evaluate(kept => localStorage.setItem('hellrift-save', kept), kept);
  // The map that is its painting, at places one can hold beside it.
  for (const [name, x, y] of [['gate', 1720, 1080], ['house', 830, 372], ['arch', 1730, 372], ['lake', 1230, 560], ['bridge', 740, 830], ['ring', 610, 200], ['chasm', 330, 530]]) {
    await page.evaluate(([x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader'); h.story.errand_on = false;
      h.mark = { door: { Region: 5 }, inn: false, measure: 2, x: x * 6, y: y * 6 / 0.82, life: 1, wave: 5, seed: 7, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(5500); await shot(page, `canvas-${name}`);
  }
  // The lobby at its gates and about its fountain.
  for (const [name, x, y] of [['plaza', 1000, 560], ['horns', 690, 740], ['north', 1200, 250], ['east', 1440, 385]]) {
    await page.evaluate(([x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader'); h.story.errand_on = false;
      h.mark = { door: 'Companions', inn: false, measure: 2, x: x * 5, y: y * 5 / 0.82, life: 1, wave: 1, seed: 1, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(5500); await shot(page, `lobby-${name}`);
  }
  // Everyone in town, from close by.
  await page.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save')); s.heroes.find(h => h.class === 'Crusader').story.errand_on = false; localStorage.setItem('hellrift-save', JSON.stringify(s)); });
  for (const [name, x, y] of [['square', 7306, 5750], ['west', 6736, 5970], ['north', 6916, 5390]]) await quest(6, x, y, 'folk-' + name);
  // The bag, with every spare piece sold in two taps and the better one kept.
  await page.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
    const h = s.heroes.find(h => h.class === 'Crusader'), piece = power => ({ slot: 'Weapon', rarity: 'Rare', power, name: 'Barrow Weapon of Ruin', bonuses: [['Damage', 8]] });
    h.gear[0] = piece(48); h.bag = [piece(12), piece(20), piece(90), piece(9)];
    localStorage.setItem('hellrift-save', JSON.stringify(s)); });
  await quest(6, 7306, 5750, 'bag-before');
  const gold = () => page.evaluate(() => { const h = JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader'); return [h.gold, h.bag.length, h.bag.map(i => i.power).join('+')]; });
  const had = await gold();
  await tap(sw - 240, 96, 2500); await tap(fx + 478 + 65, fy + 30); await tap(fx + 476, fy + 363); await shot(page, 'bag-all'); await tap(fx + 476, fy + 363, 3000); await shot(page, 'bag-done');
  const has = await gold();
  console.log(`MEASURE salvage all: ${JSON.stringify(had)} to ${JSON.stringify(has)}`);
  if (has[1] !== 1 || has[2] !== '90' || has[0] <= had[0]) problems.push('salvage all: ' + JSON.stringify([had, has]));
  // The five maps behind the lobby, and the five behind the Oblivion Gate: the painting on the way in, the ground, and the map.
  for (let n = 0; n < 10; n++) {
    const [x, y] = [[840, 520], [885, 890], [820, 740], [940, 850], [1060, 560], [1720, 1080], [1200, 760], [830, 760], [560, 740], [1120, 580]][n].map((v, i) => i ? v * 6 / 0.82 : v * 6);
    await page.evaluate(([n, x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader');
      h.mark = { door: { Region: n }, inn: false, measure: 2, x, y, life: 1, wave: 5 + n, seed: 7, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [n, x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(6000); await shot(page, `road${n + 1}`);
    await tap(sw - 90, 60, 2500); await shot(page, `road${n + 1}-map`); await tap(sw / 2, sh / 2, 1500);
    const at = await page.evaluate(() => JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader').mark);
    console.log(`MEASURE on the road: ${JSON.stringify(at && [at.door, at.x, at.y])}`);
    if (!at || !at.door || at.door.Region !== n) problems.push(`map ${n + 1} behind the lobby did not open`);
  }
  // The Guardians beyond the Oblivion Gate, each met in its circle with every hall behind the hero cleared.
  for (const [n, x, y] of [[5, 610, 163], [7, 1370, 165], [8, 1390, 100], [9, 310, 262]].map(([n, x, y]) => [n, x * 6, y * 6 / 0.82])) {
    await page.evaluate(([n, x, y]) => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader');
      h.mark = { door: { Region: n }, inn: false, measure: 2, x, y: y + 60, life: 1, wave: 5 + n, seed: 7, toll: 0, open: false, cleared: [...Array(60).keys()], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, [n, x, y]);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(5000); await shot(page, `boss${n - 4}`);
    await page.waitForTimeout(3000); await shot(page, `boss${n - 4}-fight`);
  }
  // Five of the painted levels, which have pictures and models of their own.
  for (const site of ['Nest', 'Moor', 'Chapel', 'Coast', 'Throne']) {
    await page.evaluate(site => { const s = JSON.parse(localStorage.getItem('hellrift-save'));
      const h = s.heroes.find(h => h.class === 'Crusader');
      h.perks = ['WideReach', 'IronWill', 'Echo', 'Devout'];
      h.level = 60; // Nobody plays here, and the boss is near: strong enough to stand it.
      h.mark = { door: { Map: site }, inn: false, measure: 2, x: 936, y: 2000, life: 1, wave: 5, seed: 7, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
      localStorage.setItem('hellrift-save', JSON.stringify(s)); }, site);
    await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(6000); await shot(page, 'level-' + site.toLowerCase());
    const at = await page.evaluate(() => { const m = JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader').mark; return JSON.stringify(m ? m.door : 'no mark: the hero fell'); });
    console.log(`MEASURE in level: ${at}`);
    if (!at.includes(site)) problems.push(`not in ${site}: ${at}`);
  }
  await tap(sw - 240, 36); await shot(page, 'pause-level');
  await tap(sw / 2 + 200, sh / 2 - 210); await shot(page, 'pause-controls');
  // With the tale told, the Inter-Dimensional Gate in town leads out to the 3D page. That is built and tested by another
  // workflow; here an empty one stands in for it.
  await page.evaluate(() => { const s = JSON.parse(localStorage.getItem('hellrift-save')), h = s.heroes.find(h => h.class === 'Crusader');
    h.story.chapter = 37; h.story.plane = 5; h.story.golden = 6;
    h.mark = { door: null, inn: false, measure: 2, x: 7686, y: 5740, life: 1, wave: 1, seed: 7, toll: 0, open: false, cleared: [], shrines: [], vaults: [] };
    localStorage.setItem('hellrift-save', JSON.stringify(s)); });
  await page.route('**/3d/**', r => r.fulfill({ contentType: 'text/html', body: '<title>3D</title>' }));
  await page.reload(); await page.waitForTimeout(15000); await card(5); await page.waitForTimeout(5000); await shot(page, 'inter-gate');
  for (let i = 0; i < 6 && !page.url().includes('gate='); i++) { await page.keyboard.down('w').catch(() => {}); await page.waitForTimeout(500); await page.keyboard.up('w').catch(() => {}); await page.waitForURL(/gate=/, { timeout: 5000 }).catch(() => {}); }
  console.log('MEASURE the Inter-Dimensional Gate went to: ' + page.url());
  if (!page.url().includes('3d/?gate=6')) problems.push('the Inter-Dimensional Gate went to ' + page.url());
  // Coming home from there: straight on with the hero, paid for what they did, and the gate a level on.
  await page.evaluate(() => localStorage.setItem('hellrift-3d-done', 'Crusader 1 24 won;Crusader 2 9 left'));
  await page.goto('http://127.0.0.1:8000/?home'); await page.waitForTimeout(17000); await shot(page, 'home-from-3d');
  const home = await page.evaluate(() => { const h = JSON.parse(localStorage.getItem('hellrift-save')).heroes.find(h => h.class === 'Crusader'); return { sites: h.sites, painted: h.painted, kept: localStorage.getItem('hellrift-3d-done') }; });
  console.log('MEASURE home from 3D: ' + JSON.stringify(home));
  if (!home.sites[0] || home.painted !== 1 || home.kept) problems.push('not paid for 3D: ' + JSON.stringify(home));
  // The playtest bot, every hero in turn; it must leave the saved heroes alone.
  let botDone = false;
  page.on('console', m => { if (m.text().startsWith('BOT ')) { console.log('MEASURE ' + m.text()); botDone = m.text().startsWith('BOT finished'); } });
  await page.goto('http://127.0.0.1:8000/?turned-off'); await page.waitForTimeout(12000);
  const before = await page.evaluate(() => localStorage.getItem('hellrift-save'));
  await page.goto('http://127.0.0.1:8000/?bot=all&secs=20'); await page.waitForTimeout(35000); await shot(page, 'bot');
  await page.evaluate(() => { Object.defineProperty(document, 'hidden', { configurable: true, value: true }); document.dispatchEvent(new Event('visibilitychange')); });
  await page.evaluate(() => { delete document.hidden; document.dispatchEvent(new Event('visibilitychange')); });
  for (let i = 0; i < 40 && !botDone; i++) await page.waitForTimeout(5000);
  await page.waitForTimeout(3000); await shot(page, 'bot-results');
  console.log(`MEASURE graphics level kept: ${await page.evaluate(() => localStorage.getItem('hellrift-ease'))}`);
  console.log(`MEASURE bot left the saves alone: ${before === await page.evaluate(() => localStorage.getItem('hellrift-save'))}`);
  // A hero asked for by name, one of the later six by the short name.
  const begun = page.waitForEvent('console', { predicate: m => m.text().startsWith('BOT start '), timeout: 60000 }).then(m => m.text(), () => 'nothing');
  await page.goto('http://127.0.0.1:8000/?bot=1&hero=assassin&secs=5');
  const who = await begun;
  console.log(`MEASURE named hero: ${who}`);
  if (!who.includes('hero=Veilblade ')) problems.push(`hero=assassin gave: ${who}`);
  // The one loading painting, whatever is saved, on a page whose game never arrives, so the screen stays up.
  const look = async (context, save) => {
    const p = await context.newPage();
    await p.route('**/*.wasm', route => route.abort());
    await p.goto('http://127.0.0.1:8000/');
    if (save !== undefined) { await p.evaluate(text => localStorage.setItem('hellrift-save', text), save); await p.reload(); }
    const found = await p.evaluate(async () => {
      const file = (document.getElementById('art').style.backgroundImage.match(/loading[a-z_]*\.jpg/) || ['none'])[0];
      const picture = new Image();
      picture.src = file;
      const drawn = await picture.decode().then(() => picture.naturalWidth, () => 0);
      let last = null;
      try { last = JSON.parse(localStorage.getItem('hellrift-save')).heroes.slice(-1)[0].class; } catch (e) { }
      return { file, drawn, last };
    });
    await p.close();
    return found;
  };
  const expect = (what, found, file) => {
    console.log(`MEASURE painting ${what}: ${found.file} ${found.drawn}px`);
    if (found.file !== file || !found.drawn) problems.push(`loading painting, ${what}: ${found.file} ${found.drawn}px, wanted ${file}`);
  };
  // First with the save the game itself has just written.
  const own = await look(phone);
  expect(`of the game's own save (${own.last})`, own, 'loading.jpg');
  const fresh = await browser.newContext({ serviceWorkers: 'block' });
  expect('for a newcomer', await look(fresh), 'loading.jpg');
  expect('for a spoilt save', await look(fresh, 'not json'), 'loading.jpg');
  for (const name of 'Barbarian Wizard Monk Necromancer DemonHunter Crusader Druid Sorceress Paladin Hexer Huntress Assassin'.split(' ')) {
    // Another hero sits first, to show that the last one is the one that counts.
    const save = JSON.stringify({ named: true, heroes: [{ class: name === 'Monk' ? 'Wizard' : 'Monk' }, { class: name }] });
    expect(name, await look(fresh, save), 'loading.jpg');
  }
  // The two cameras, on a page of their own with a plain hero standing in town.
  await page.close();
  {
    const context = await browser.newContext({ viewport: { width: 915, height: 412 }, screen: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true, serviceWorkers: 'block' });
    await context.addInitScript(h => { if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ named: true, heroes: [h] })); }, { ...hero, level: 1, xp: 0 });
    const p = await context.newPage();
    p.on('pageerror', e => problems.push(`camera page: ${e.message}`));
    await p.goto('http://127.0.0.1:8000/'); await p.waitForTimeout(13000);
    const press = async (x, y, ms) => { await p.touchscreen.tap(x * fit, y * fit); await rest(p, ms, ms > 5000 ? 40 : 14); };
    const wide = () => p.evaluate(() => !!JSON.parse(localStorage.getItem('hellrift-save')).wide_camera);
    const want = async (what, value) => {
      const is = await wide();
      console.log(`MEASURE camera ${what}: wide=${is}`);
      if (is !== value) problems.push(`camera ${what}: wide=${is}`);
    };
    await press(sw / 2 - 555 + 185 * 5 + 92, sh / 2, 6000);
    await shot(p, 'cam-close');
    await press(sw - 300, 36, 4000);
    await want('after the button', true);
    await shot(p, 'cam-wide');
    // Back and forth before walking off, since bumping into somebody starts a talk that takes the buttons.
    await press(sw - 300, 36, 3000);
    await want('after the button again', false);
    await shot(p, 'cam-back');
    await p.keyboard.press('v', { delay: 200 }); await rest(p, 2500);
    await want('after the V key', true);
    const session = await context.newCDPSession(p);
    const finger = (type, x, y) => session.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ id: 1, x: (130 + x) * fit, y: (sh - 130 + y) * fit }] });
    const walk = async (x, y, ms, name) => {
      await finger('touchStart', 0, 0); await finger('touchMove', x, y);
      await p.waitForTimeout(ms); await shot(p, name); await finger('touchEnd'); await p.waitForTimeout(600);
    };
    await walk(0, -80, 3500, 'cam-north1');
    await walk(0, -80, 3500, 'cam-north2');
    await walk(-80, 0, 4000, 'cam-west');
    // The choice is still there after leaving and coming back.
    await p.reload(); await p.waitForTimeout(13000);
    await press(sw / 2 - 555 + 185 * 5 + 92, sh / 2, 6000);
    await shot(p, 'cam-again');
    await want('after coming back', true);
    await context.close();
  }
  // A handheld PC: the whole game with a controller and nothing else. Its state is made up here.
  {
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, screen: { width: 1280, height: 800 }, serviceWorkers: 'block' });
    await context.addInitScript(h => {
      if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ named: true, heroes: ['Barbarian', 'Wizard', 'Monk', 'Necromancer', 'DemonHunter', 'Crusader'].map(c => ({ ...h, class: c })) }));
      window.pad = { axes: [0, 0, 0, 0], down: [] };
      navigator.getGamepads = () => [{ connected: true, mapping: 'standard', axes: window.pad.axes, buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: window.pad.down.includes(i), value: window.pad.down.includes(i) ? 1 : 0 })) }];
    }, { ...hero, level: 1, xp: 0, held: ['Wrath', 'Storms'] });
    const p = await context.newPage();
    p.on('pageerror', e => problems.push(`controller page: ${e.message}`));
    p.on('console', m => { if (m.type() === 'error') problems.push(`controller page: ${m.text().slice(0, 200)}`); });
    await p.goto('http://127.0.0.1:8000/'); await p.waitForTimeout(15000);
    const push = (axes, down) => p.evaluate(([axes, down]) => { window.pad = { axes, down }; }, [axes, down]);
    const press = async (b, ms = 1500) => { await push([0, 0, 0, 0], [b]); await drawn(p, 3); await push([0, 0, 0, 0], []); await rest(p, ms); };
    // A little to the right, onto whichever card that is on a machine of this speed.
    await push([0.5, 0, 0, 0], []); await rest(p, 400, 5); await push([0, 0, 0, 0], []); await drawn(p, 3); await shot(p, 'pad-heroes');
    await press(0, 7000); await shot(p, 'pad-field');
    const mark = () => p.evaluate(() => { const h = JSON.parse(localStorage.getItem('hellrift-save')).heroes.slice(-1)[0]; return { who: h.class, x: h.mark && h.mark.x, y: h.mark && h.mark.y, held: h.held }; });
    await rest(p, 4000); const from = await mark();
    await push([-1, 0, 0, 0], []); await rest(p, 3000, 40); await shot(p, 'pad-walk'); await push([0, 0, 0, 0], []); await rest(p, 4000);
    const to = await mark();
    console.log(`MEASURE controller walks: ${JSON.stringify(from)} to ${JSON.stringify(to)}`);
    if (!from.who || Math.hypot(from.x - to.x, from.y - to.y) < 40) problems.push('the controller does not walk');
    await press(14, 1200); await shot(p, 'pad-choice'); await press(2, 700); await shot(p, 'pad-blessed'); await rest(p, 4000);
    const spent = await mark();
    console.log(`MEASURE controller blessing: ${JSON.stringify(to.held)} to ${JSON.stringify(spent.held)}`);
    if ((spent.held || []).length !== 1) problems.push('the controller calls no blessing: ' + JSON.stringify(spent.held));
    await press(9, 1500); await shot(p, 'pad-pause'); await press(1, 1200); await shot(p, 'pad-back');
    await context.close();
  }
  // Kept on the device: with the network gone it still opens, and it can be installed.
  {
    const context = await browser.newContext({ viewport: { width: 1000, height: 600 } });
    const p = await context.newPage();
    await p.goto('http://127.0.0.1:8000/'); await p.waitForTimeout(12000);
    const app = await p.evaluate(async () => {
      const m = await (await fetch(document.querySelector('link[rel=manifest]').href)).json();
      const sizes = await Promise.all(m.icons.map(async i => { const g = new Image(); g.src = i.src; await g.decode(); return g.naturalWidth; }));
      return { name: m.name, display: m.display, sizes, worker: !!(await navigator.serviceWorker.getRegistration()) };
    });
    console.log('MEASURE app: ' + JSON.stringify(app));
    if (app.sizes.join() !== '192,512,512' || !app.worker) problems.push('cannot be installed: ' + JSON.stringify(app));
    await p.reload(); await p.waitForTimeout(12000);
    await context.setOffline(true);
    await p.reload().catch(() => {}); await p.waitForTimeout(15000); await shot(p, 'offline');
    const open = await p.evaluate(() => document.getElementById('loading') && document.getElementById('loading').style.display === 'none').catch(() => false);
    console.log('MEASURE opens without a network: ' + open);
    if (!open) problems.push('does not open without a network');
    await context.close();
  }
  console.log(`PROBLEMS ${problems.length}`); problems.forEach(p => console.log(`PROBLEM ${p}`));
  // What the engine's page always mutters is no news; anything else is.
  if (problems.some(p => !/plugin|AudioContext|registration blocked by Playwright/.test(p))) process.exitCode = 1;
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
