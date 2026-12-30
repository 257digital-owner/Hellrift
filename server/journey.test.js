'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { Journey, LANDS, CELL } = require('./journey');

const luck = seed => { let n = seed + 7; return () => (n = (n * 16807 + 11) % 2147483647) / 2147483647; };
const begun = (map, many = 2) => { const m = new Journey(map, luck(map)); const ids = Array.from({ length: many }, (_, i) => m.join('P' + i, 'Monk')); m.go(); while (m.phase === 'wait') m.step(); return [m, ...ids.map(i => m.players.get(i))]; };

test('every map has a floor, a way in, and bands that can be got to', () => {
  assert.equal(LANDS.length, 17);
  LANDS.forEach((l, map) => {
    assert.equal(l.runs.reduce((a, b) => a + b, 0), l.w * l.h);
    const [m, a] = begun(map, 4);
    assert.ok([...m.players.values()].every(p => m.near(p)), `${map}: they start in the rock`);
    assert.ok(m.packs.length >= 12, `${map}: ${m.packs.length} bands`);
    // Flood the floor from the start: all bands and the circle lie on it.
    const seen = new Uint8Array(m.floor.length), at = [m.cell(a)]; seen[at[0]] = 1;
    while (at.length) { const c = at.pop(); for (const o of [c - 1, c + 1, c - l.w, c + l.w]) if (m.floor[o] && !seen[o]) { seen[o] = 1; at.push(o); } }
    const there = p => [0, 1, -1].some(y => [0, 1, -1].some(x => seen[m.cell({ x: p.x + x * CELL, y: p.y + y * CELL })]));
    m.packs.forEach((p, i) => assert.ok(there(p), `${map}: band ${i} is cut off`));
    assert.ok(there({ x: 0, y: 0 }), `${map}: the circle is cut off`);
    assert.ok(m.foes.every(f => there(f)), `${map}: a creature is cut off`);
    assert.ok(!m.foes.some(f => f.awake));
  });
});
test('nobody walks through rock, and everybody is told only of what is near them', () => {
  const [m, a] = begun(12);
  const was = { x: a.x, y: a.y }, fixes = a.fixes;
  a.stride = 420; m.move(a.id, { x: -m.land.mid[0] + 30, y: a.y });
  assert.deepEqual([a.x, a.y], [was.x, was.y]); assert.ok(a.fixes > fixes);
  const v = m.view(), told = m.about(v, a.id);
  assert.ok(v.m.length > 40 && told.m.length < v.m.length);
  assert.ok(told.all === m.packs.length && told.left === told.all && told.goal.length === 2);
  assert.ok(JSON.stringify(told).length < 9000);
});
test('a band wakes when somebody comes near, follows them along the floor, and strikes', () => {
  const [m, a, b] = begun(0);
  const pack = m.packs[3]; a.x = pack.x; a.y = pack.y; b.life = 1;
  let hurt = false;
  for (let i = 0; i < 15 * 12; i++) { m.step(); hurt ||= a.life < 1; assert.ok(m.foes.every(f => m.near(f)), 'in the rock'); if (a.life < 0.4) a.life = 1; }
  assert.ok(hurt && m.foes.some(f => f.awake) && m.foes.some(f => !f.awake), 'only those near by');
});
test('halls, then the Guardian, then it is won; the fallen get up with each hall cleared', () => {
  const [m, a, b] = begun(13);
  m.hurt(b, 5, null); assert.ok(!b.alive);
  let halls = 0, came = false;
  for (let i = 0; i < 15 * 400 && m.phase === 'play'; i++) {
    m.step(); for (const n of m.news) { halls += n.e === 'hall'; came ||= n.e === 'wave' && n.n === n.of; } m.news = [];
    a.life = 1; a.power = 14; const f = m.foes[0]; if (f) { a.x = f.x; a.y = f.y; m.strike(a.id, f.id, 10); }
  }
  assert.deepEqual([m.phase, m.winners, halls, came], ['over', [a.id, b.id], m.packs.length, true]);
  assert.ok(b.alive && a.felled > 40);
});
test('it is lost when nobody is left standing, and quick enough for a small server', () => {
  const [m, a, b] = begun(15, 4);
  const t = process.hrtime.bigint(); for (let i = 0; i < 300; i++) m.step(); const ms = Number(process.hrtime.bigint() - t) / 1e6 / 300;
  assert.ok(ms < 8, `${ms} ms a beat`);
  for (const p of m.players.values()) m.hurt(p, 5, null);
  m.step(); assert.deepEqual([m.phase, m.winners], ['over', []]);
});
