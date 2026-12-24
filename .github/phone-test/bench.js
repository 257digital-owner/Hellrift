// How long the game itself takes over a picture while it fights by itself, and which functions take it.
// The names are there only in a build made with `wasm-opt -g`, so they are left out unless asked for.
module.exports = async (phone, note, names) => {
  const page = await phone.newPage();
  await page.goto('http://127.0.0.1:8000/3d/?watch=0&sharp=0.4&play=1');
  await page.waitForFunction(() => window.hrReady, null, { timeout: 240000, polling: 500 });
  await page.waitForTimeout(12000);
  // How fast this machine is today, to compare one run with another.
  const machine = await page.evaluate(() => { const t = performance.now(); let x = 1.5; for (let i = 0; i < 6e7; i++) { x = x * 1.0000001 + 0.3; if (x > 1e6) x = 1; } return [performance.now() - t, x][0]; });
  const cdp = await phone.newCDPSession(page);
  await page.evaluate(() => { window.took = []; const old = window.requestAnimationFrame; window.requestAnimationFrame = f => old(t => { const a = performance.now(); f(t); took.push(performance.now() - a); }); });
  await cdp.send('Profiler.enable'); await cdp.send('Profiler.setSamplingInterval', { interval: 400 });
  await cdp.send('Profiler.start'); await page.waitForTimeout(25000);
  const { profile } = await cdp.send('Profiler.stop');
  const took = (await page.evaluate(() => took)).sort((a, b) => a - b);
  note(`MEASURE 3d bench: middle ${took[took.length >> 1].toFixed(2)} ms, slowest tenth ${took[Math.floor(took.length * 0.9)].toFixed(2)} ms, ${took.length} pictures, machine ${machine.toFixed(0)}`);
  if (!names) { await page.close(); return; }
  const self = new Map(), by = new Map(profile.nodes.map(n => [n.id, n])), d = profile.timeDeltas;
  const up = new Map(); for (const n of profile.nodes) for (const c of n.children || []) up.set(c, n.id);
  const whole = new Map(); let busy = 0;
  profile.samples.forEach((s, i) => {
    let n = by.get(s); const name = m => m.callFrame.functionName || '?';
    if (['(idle)', '(program)'].includes(name(n))) return;
    busy += d[i]; self.set(name(n), (self.get(name(n)) || 0) + d[i]);
    const seen = new Set(); for (let k = s; k !== undefined; k = up.get(k)) { const m = name(by.get(k)); if (!seen.has(m)) { seen.add(m); whole.set(m, (whole.get(m) || 0) + d[i]); } }
  });
  const top = (m, n) => [...m].sort((a, b) => b[1] - a[1]).slice(0, n).map(([k, v]) => `${(v / busy * 100).toFixed(1)}% ${(v / 1000 / took.length).toFixed(2)}ms ${k.slice(0, 230)}`);
  for (const l of top(self, 60)) note('SELF ' + l);
  for (const l of top(whole, 170)) note('WHOLE ' + l);
  await page.close();
};
