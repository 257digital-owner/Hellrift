const { chromium } = require('playwright-core');
const problems = [];
async function shot(page, name) {
  const data = (await page.screenshot({ type: 'jpeg', quality: 62, scale: 'css' })).toString('base64');
  for (let i = 0; i < data.length; i += 3000) console.log(`SHOT ${name} ${data.slice(i, i + 3000)}`);
}
const item = (slot, rarity, power, name, bonuses) => ({ slot, rarity, power, name, bonuses });
const hero = { class: 'Necromancer', level: 9, xp: 40, gold: 812, rift: 6, kills: 240,
  gear: [item('Weapon', 'Rare', 48, 'Barrow Weapon of Ruin', [['Damage', 8], ['Crit', 5]]), null, item('Chest', 'Magic', 30, 'Iron Chest of the Ox', [['Life', 22]]), null, null, item('Amulet', 'Magic', 26, 'Ashen Amulet of the Gale', [['Speed', 4]])],
  bag: [item('Weapon', 'Legendary', 70, 'Emberfall', [['Damage', 11], ['Life', 30], ['Cooldown', 9]]), item('Chest', 'Magic', 22, 'Ashen Chest of Quickening', [['Cooldown', 5]])] };
(async () => {
  const browser = await chromium.launch({ channel: 'chrome', args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const phone = await browser.newContext({ viewport: { width: 915, height: 412 }, screen: { width: 915, height: 412 }, deviceScaleFactor: 2.625, isMobile: true, hasTouch: true });
  await phone.addInitScript(h => { if (!localStorage.getItem('hellrift-save')) localStorage.setItem('hellrift-save', JSON.stringify({ heroes: [h] })); }, hero);
  const page = await phone.newPage();
  page.on('pageerror', e => problems.push(`pageerror: ${e.message}`));
  page.on('console', m => { if (m.type() === 'error' || m.type() === 'warning') problems.push(`console: ${m.text().slice(0, 200)}`); });
  const saved = async tag => { const s = JSON.parse(await page.evaluate(() => localStorage.getItem('hellrift-save'))); const h = s.heroes.find(h => h.class === 'Necromancer');
    console.log(`MEASURE save ${tag} heroes=${s.heroes.map(h => h.class)} ` + (h ? JSON.stringify({ lv: h.level, rift: h.rift, gold: h.gold, weapon: h.gear[0] && h.gear[0].name, bag: h.bag.map(i => i.name) }) : 'none')); };
  const fit = Math.min(1, 915 / 1150, 412 / 600), sw = 915 / fit, sh = 412 / fit;
  const tap = async (x, y, ms = 1200) => { await page.touchscreen.tap(x * fit, y * fit); await page.waitForTimeout(ms); };
  const fx = sw / 2 - 480, fy = Math.max(62, sh / 2 - 262);
  await page.goto('http://127.0.0.1:8000/'); await page.waitForTimeout(12000);
  await shot(page, 'menu');
  await tap(sw / 2 - 555 + 185 * 3 + 92, sh / 2, 2500);
  await saved('after-start');
  await tap(sw - 280, sh - 112, 500);           // Raise Bones
  await shot(page, 'minions');
  await tap(sw - 276, 84);                       // pouch
  await tap(fx + 344 + 30, fy + 84 + 30);        // first bag item
  await shot(page, 'compare');
  await tap(fx + 344 + 60, fy + 316 + 25);       // equip
  await shot(page, 'equipped');
  await saved('after-equip');
  await tap(fx + 960 - 35, fy + 30);             // close
  await shot(page, 'closed');
  await page.reload(); await page.waitForTimeout(12000);
  await saved('after-reload');
  const x = sw / 2 - 555 + 185 * 3 + 92, y = sh / 2 - 130 + 287;
  await tap(x, y); await shot(page, 'erase-asks'); await saved('one-tap'); await tap(x, y); await saved('erased'); await shot(page, 'menu-erased');
  console.log(`PROBLEMS ${problems.length}`); problems.forEach(p => console.log(`PROBLEM ${p}`));
  await browser.close();
})().catch(e => { console.error(e); process.exit(1); });
