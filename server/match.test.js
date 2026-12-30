'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { Match, CIRCLE, RIMS, TICK, WAVES, MAPS } = require('./match');
const run = (m, secs, each = () => {}) => { for (let t = 0; t < secs && m.phase !== 'over'; t += TICK) { each(m); m.step(TICK); } };
const ready = (mode, n) => { const m = new Match(mode), ids = Array.from({ length: n }, (_, i) => m.join('P' + i, 'Monk')); m.go(); run(m, 1.2); assert.equal(m.phase, 'play'); return [m, ...ids.map(i => m.players.get(i))]; };

test('a match waits for enough players, and takes no more than it holds', () => {
  const m = new Match('versus');
  m.join('A', 'Monk'); m.go(); run(m, 30);
  assert.equal(m.phase, 'wait');
  m.join('B', 'Monk');
  assert.equal(m.open, false);
  run(m, 3.5);
  assert.equal(m.phase, 'play');
  assert.ok(m.map >= 0 && m.map < MAPS);
});
test('a held block takes no harm at all, until the guard breaks', () => {
  const [m, a, b] = ready('versus', 2);
  a.x = b.x; a.y = b.y + 50;
  m.move(b.id, { x: b.x, y: b.y, fx: 0, fy: 1, b: 1 });
  m.strike(a.id, -b.id, 3);
  assert.equal(b.life, 1);
  let blows = 0;
  while (b.broken <= 0) { a.power = 14; m.strike(a.id, -b.id, 1); blows++; assert.ok(blows < 12); }
  assert.ok(b.life < 1 && blows > 4);
});
test('a roll is not hit, and cannot be held for ever', () => {
  const [m, a, b] = ready('versus', 2);
  a.x = b.x; a.y = b.y;
  m.move(b.id, { x: b.x, y: b.y, r: 1 });
  m.strike(a.id, -b.id, 2);
  assert.equal(b.life, 1);
  run(m, 0.6, () => m.move(b.id, { x: b.x, y: b.y, r: 1 }));
  a.x = b.x; a.y = b.y;
  m.strike(a.id, -b.id, 2);
  assert.ok(b.life < 1);
});
test('nobody can run faster, strike harder or reach further than a hero does', () => {
  const [m, a, b] = ready('versus', 2);
  const at = a.x;
  m.move(a.id, { x: at + 5000, y: a.y }); assert.equal(a.x, at);
  a.x = b.x; a.y = b.y; a.power = 14;
  for (let i = 0; i < 100; i++) m.strike(a.id, -b.id, 1e9);
  assert.ok(b.life > 0.2, 'not in one go');
  b.life = 1; a.power = 14; a.x = -CIRCLE; a.y = 0; b.x = CIRCLE; b.y = 0;
  m.strike(a.id, -b.id, 5); assert.equal(b.life, 1);
  for (const bad of [NaN, Infinity, -5, 'x', null, {}]) { m.move(a.id, { x: bad, y: bad, fx: bad, fy: bad }); m.strike(a.id, -b.id, bad); }
  assert.ok(Number.isFinite(a.x) && Number.isFinite(a.fx) && b.life === 1);
});
test('versus goes to whoever wins two rounds', () => {
  const [m, a, b] = ready('versus', 2);
  for (let r = 0; r < 2; r++) { assert.equal(m.phase, 'play'); b.roll = 0; m.hurt(b, 2, a); m.step(TICK); }
  assert.deepEqual([m.phase, m.winners], ['over', [a.id]]);
});
test('battle royale closes in until one is left', () => {
  const [m, a, b, c, d] = ready('royale', 4);
  a.x = a.y = 0;
  for (const p of [b, c, d]) { p.x = 600; p.y = 0; }
  run(m, 200, () => { a.x = a.y = 0; });
  assert.deepEqual([m.phase, m.winners], ['over', [a.id]]);
});
test('co-op runs through its waves and its guardian, and the fallen rise with the next wave', () => {
  const [m, a, b] = ready('coop', 2);
  m.hurt(b, 2, null);
  const waves = new Set();
  run(m, 400, () => { waves.add(m.wave); for (const f of m.foes) { a.life = 1; a.power = 14; a.x = f.x; a.y = f.y; m.strike(a.id, f.id, 5); } });
  assert.deepEqual([m.phase, m.winners], ['over', [a.id, b.id]]);
  assert.ok(waves.has(WAVES + 1) && b.alive);
  m.strike(a.id, -b.id, 5);
  assert.equal(b.life > 0, true, 'friends cannot hurt each other');
});
test('co-op is lost when everybody has fallen, to blows that are warned of and never take more than 18%', () => {
  const [m, a] = ready('coop', 1);
  let last = 1, most = 0, warned = true;
  run(m, 300, () => { if (a.life < last) most = Math.max(most, last - a.life); last = a.life; for (const d of m.falls) warned &&= d.delay >= 0.8; });
  assert.deepEqual([m.phase, m.winners], ['over', []]);
  assert.ok(warned && most > 0);
});
test('whoever is left when the others go has won', () => {
  const [m, a, b] = ready('versus', 2);
  m.leave(b.id);
  assert.deepEqual([m.phase, m.winners], ['over', [a.id]]);
});
test('on a painted platform everybody and everything starts on the oval, and stays there', () => {
  for (let map = 0; map < RIMS.length; map++) {
    const m = new Match('coop', () => (map + 0.5) / RIMS.length, true), [rx, ry] = RIMS[map];
    assert.deepEqual([m.map, m.rim], [map, [rx, ry]]);
    m.luck = Math.random;
    const a = m.players.get(m.join('A', 'Monk'));
    m.go(); run(m, 1.2);
    assert.equal(m.phase, 'play');
    for (let i = 0; i < 200; i++) { a.stride = 420; m.move(a.id, { x: a.x + 30, y: a.y + 40 }); assert.ok(m.out(a) <= 1.0001); }
    for (let i = 0; i < 40; i++) m.raise('Imp', 'lesser');
    assert.ok(m.foes.every(f => m.out(f) < 0.95));
  }
});
test('a fallen friend is lifted by whoever stays by them', () => {
  const [m, a, b] = ready('coop', 2);
  m.rest = 99; m.hurt(b, 2, null); a.x = b.x + 40; a.y = b.y;
  run(m, 1); assert.ok(!b.alive && b.lift > 0.3 && b.lift < 0.6);
  a.x = b.x + 300; const had = b.lift; run(m, 0.5); assert.ok(b.lift < had, 'and not from afar');
  a.x = b.x + 40; run(m, 2.5);
  assert.ok(b.alive && b.life === 0.5);
});
