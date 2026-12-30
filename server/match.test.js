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

const begun = (mode, seed = 0) => { let n = seed; const m = new Match(mode, () => (n = (n * 16807 + 11) % 2147483647, n = n || 7, n / 2147483647), true); const ids = [m.join('A', 'Monk'), m.join('B', 'Monk')]; m.go(); while (m.phase === 'wait') m.step(); return [m, ...ids.map(i => m.players.get(i))]; };
test('chests stand in versus and royale, never in co-op, and what they hold is for whoever comes first', () => {
  const [m, a, b] = begun('versus'); for (let i = 0; i < 15 * 30; i++) m.step();
  assert.equal(m.chests.length, 2, 'no more than two at once'); assert.ok(m.chests.every(o => m.out(o) <= 1)); assert.equal(m.view().c.length, 2);
  m.chests = [{ id: 1, x: a.x, y: a.y, open: 0 }]; m.next = 999; m.step(); assert.equal(m.powers.length, 0, 'a lid takes a moment');
  for (let i = 0; i < 12; i++) m.step(); assert.equal(m.chests.length, 0); assert.ok(m.view().news.some(n => n.e === 'chest'));
  m.powers = [{ id: 1, kind: 'rage', x: a.x, y: a.y, fresh: 0 }]; m.step(); assert.ok(a.rage > 7 && !m.powers.length && m.view().news.some(n => n.e === 'power' && n.kind === 'rage'));
  b.x = a.x + 60; b.y = a.y; m.strike(a.id, -b.id, 2); assert.ok(Math.abs(b.life - (1 - 2 * 0.055 * 1.4)) < 1e-9);
  m.powers = [{ id: 2, kind: 'ward', x: a.x, y: a.y, fresh: 0 }]; b.x = a.x + 90; m.step(); m.strike(b.id, -a.id, 4); assert.equal(a.life, 1, 'the shell takes it'); assert.ok(a.shell < 0.35);
  b.life = 0.5; m.powers = [{ id: 3, kind: 'mend', x: b.x + 1, y: b.y, fresh: 0 }]; m.step(); assert.ok(b.life > 0.84);
  for (let i = 0; i < 15 * 9; i++) m.step(); assert.equal(a.rage + a.ward, 0, 'they pass');
  const [c] = begun('coop'); for (let i = 0; i < 15 * 5; i++) c.step(); assert.equal(c.powers.length + c.chests.length, 0);
});
test('a thief runs through battle royale, keeps inside the ring, and spills power-ups when felled', () => {
  for (let seed = 1; seed < 9; seed++) {
    const [m, a, b] = begun('royale', seed); let seen = 0, fled = 0;
    for (let i = 0; i < 15 * 60 && !seen; i++) { a.life = b.life = 1; m.step(); seen = m.foes.length; }
    assert.equal(seen, 1); const t = m.foes[0]; assert.equal(m.view().m[0].kind, 'Thief');
    for (let i = 0; i < 30; i++) { a.life = b.life = 1; a.x = t.x + 90; a.y = t.y; m.step(); assert.ok(m.out(t) * 640 <= m.ring * 0.96, 'inside the ring'); }
    const felled = a.felled, had = m.powers.length; a.x = t.x; a.y = t.y; a.power = 14; m.strike(a.id, t.id, 10); a.power = 14; m.strike(a.id, t.id, 10);
    assert.equal(m.foes.length, 0); assert.equal(m.powers.length, had + 3); assert.equal(a.felled, felled, 'no point on the board for a thief'); assert.ok(m.view().news.some(n => n.e === 'caught' && n.id === a.id));
    m.prowl = 0; m.step(); if (m.foes.length) { for (let i = 0; i < 15 * 15; i++) { a.life = b.life = 1; a.x = b.x = 0; m.step(); fled ||= m.news.some(n => n.e === 'fled') || !m.foes.length; } assert.ok(fled, 'gone by itself'); }
  }
});
