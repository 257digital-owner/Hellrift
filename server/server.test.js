'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { server, stop } = require('./server');
const connect = port => new Promise((done, bad) => {
  const ws = new WebSocket(`ws://127.0.0.1:${port}`), all = [];
  ws.onmessage = e => { all.push(JSON.parse(e.data)); };
  ws.onopen = () => done({ say: m => ws.send(typeof m === 'string' ? m : JSON.stringify(m)), all, close: () => ws.close(), ws, until: async (f, ms = 8000) => { const end = Date.now() + ms; for (;;) { const m = all.find(f); if (m) return m; assert.ok(Date.now() < end, 'waited too long'); await new Promise(r => setTimeout(r, 20)); } } });
  ws.onerror = bad;
});

test('two games meet over the network, see each other and fight it out', async () => {
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const { port } = server.address();
  const a = await connect(port), b = await connect(port);
  a.say({ t: 'join', mode: 'versus', name: 'Bobby<script>', cls: 'Druid' });
  const me = await a.until(m => m.t === 'you');
  b.say({ t: 'join', mode: 'versus', name: 'Joe', cls: 'Monk' });
  const you = await b.until(m => m.t === 'you');
  const both = await a.until(m => m.t === 'wait' && m.n === 2);
  assert.deepEqual(both.who.map(p => p.name), ['Bobbyscript', 'Joe']);
  assert.equal(me.map, you.map);
  await b.until(m => m.t === 'start');
  const seen = await a.until(m => m.t === 'w' && m.p.length === 2);
  const spot = seen.p.find(p => p.id === you.id);
  b.say({ t: 's', x: spot.x + 30, y: spot.y, fx: 1, fy: 0, s: 0.5, n: 1, b: 0, r: 0 });
  await a.until(m => m.t === 'w' && m.p.some(p => p.id === you.id && Math.abs(p.x - spot.x - 30) < 0.01 && p.s === 0.5));
  // They walk up to each other, and one strikes.
  let k = 0;
  const walk = setInterval(() => { const w = a.all.filter(m => m.t === 'w').pop(), p = w.p.find(p => p.id === me.id), q = w.p.find(p => p.id === you.id); if (!p || !q) return; const d = Math.hypot(q.x - p.x, q.y - p.y) || 1, s = Math.min(20, d); a.say({ t: 's', x: p.x + (q.x - p.x) / d * s, y: p.y + (q.y - p.y) / d * s, fx: 1, fy: 0, h: k % 2 ? [[-you.id, 2]] : 'nonsense' }); if (k % 2 === 0) a.say({ t: 'h', id: -you.id, p: 2 }); k++; }, 60);
  const end = await a.until(m => m.t === 'end', 40000);
  clearInterval(walk);
  assert.equal(end.won, 1);
  assert.equal((await b.until(m => m.t === 'end')).won, 0);
  // Nonsense shuts the door on whoever sends it, and on nobody else.
  const c = await connect(port), shut = new Promise(r => { c.ws.onclose = r; });
  c.say('{{{'); await shut;
  a.say({ t: 'join', mode: 'coop', name: '', cls: 'Druid' });
  await a.until(m => m.t === 'wait' && m.mode === 'coop' && m.who[0].name === 'Pilgrim');
  const seenBy = await (await fetch(`http://127.0.0.1:${port}/`)).json();
  assert.equal(seenBy.playing, 2);
  a.close(); b.close();
});

const PORT = () => server.address().port;
test('friends meet in a room by its code, and strangers are not let into it', async () => {
  const a = await connect(PORT()), b = await connect(PORT()), c = await connect(PORT());
  a.say({ t: 'join', mode: 'versus', name: 'Bobby', cls: 'Druid', level: 12, v: 3, room: 'new' });
  const { room } = await a.until(m => m.t === 'you');
  assert.match(room, /^\d{4}$/);
  c.say({ t: 'join', mode: 'versus', name: 'Stranger', cls: 'Monk', v: 3 });
  assert.equal((await c.until(m => m.t === 'you')).room, '');
  c.say({ t: 'join', mode: 'versus', name: 'Stranger', cls: 'Monk', v: 3, room: room === '1000' ? '1001' : '1000' });
  await c.until(m => m.t === 'noroom');
  // The room is found by its code from any gate.
  b.say({ t: 'join', mode: 'coop', name: 'Bobby', cls: 'Monk', level: 7, v: 3, room });
  assert.equal((await b.until(m => m.t === 'you')).mode, 'versus');
  const full = await a.until(m => m.t === 'wait' && m.n === 2);
  assert.deepEqual(full.who.map(p => [p.name, p.level]), [['Bobby', 12], ['Bobby 2', 7]]);
  c.say({ t: 'n', k: 41 }); assert.equal((await c.until(m => m.t === 'n')).k, 41);
  for (const x of [a, b, c]) x.close();
});
test('friends go to the secret isle together, and a game from before it is never sent there', async () => {
  const a = await connect(PORT()), b = await connect(PORT()), old = await connect(PORT());
  a.say({ t: 'join', mode: 'coop', name: 'A', cls: 'Monk', room: 'new', map: 16, v: 5 });
  const you = await a.until(m => m.t === 'you');
  assert.equal(you.map, 16);
  old.say({ t: 'join', mode: 'coop', name: 'O', cls: 'Monk', room: you.room, map: 3, v: 4 });
  await old.until(m => m.t === 'noroom');
  b.say({ t: 'join', mode: 'coop', name: 'B', cls: 'Druid', room: you.room, map: 3, v: 5 });
  assert.equal((await b.until(m => m.t === 'you')).map, 16, 'whoever is called along sees the isle too');
  a.say({ t: 'go' });
  const start = await b.until(m => m.t === 'start');
  assert.ok(start.map === 16 && start.wide === 1);
  a.close(); b.close(); old.close();
});

test('a lost line is taken up again, and a finished match can be played again', async () => {
  const a = await connect(PORT()), b = await connect(PORT());
  a.say({ t: 'join', mode: 'versus', name: 'A', cls: 'Druid', v: 3, room: 'new' });
  const { room } = await a.until(m => m.t === 'you');
  b.say({ t: 'join', mode: 'versus', name: 'B', cls: 'Monk', v: 3, room });
  const you = await b.until(m => m.t === 'you');
  await a.until(m => m.t === 'w');
  b.close();
  await a.until(m => m.t === 'w' && m.p.some(p => p.id === you.id && p.a === 1));
  const again = await connect(PORT());
  again.say({ t: 'back', key: 'nonsense' }); await again.until(m => m.t === 'gone');
  again.say({ t: 'back', key: you.key }); await again.until(m => m.t === 'back');
  const w = await again.until(m => m.t === 'w' && m.p.some(p => p.id === you.id && p.a === 0));
  assert.equal(w.p.length, 2);
  // One leaves for good: the other has won, and may not play on alone.
  again.say({ t: 'bye' });
  const end = await a.until(m => m.t === 'end');
  assert.equal(end.won, 1);
  assert.deepEqual(end.board.map(p => p.name), ['A']);
  a.close(); again.close();
  // Two who both want another go have it.
  const c = await connect(PORT());
  c.say({ t: 'join', mode: 'coop', name: 'C', cls: 'Monk', v: 3, room: 'new' });
  await c.until(m => m.t === 'you'); c.say({ t: 'go' });
  await c.until(m => m.t === 'w');
  const over = c.until(m => m.t === 'end', 90000);
  await over;
  c.all.length = 0;
  c.say({ t: 'again' });
  await c.until(m => m.t === 'start');
  await c.until(m => m.t === 'w' && m.p.length === 1 && m.p[0].l === 1);
  c.close(); stop();
});
