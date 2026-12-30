'use strict';
const test = require('node:test');
const assert = require('node:assert');
const { server, stop } = require('./server');
const { Squares, MOST, discord } = require('./square');
const connect = port => new Promise((done, bad) => {
  const ws = new WebSocket(`ws://127.0.0.1:${port}`), all = [];
  ws.onmessage = e => { all.push(JSON.parse(e.data)); };
  ws.onopen = () => done({ say: m => ws.send(JSON.stringify(m)), all, close: () => ws.close(), until: async (f, ms = 6000) => { const end = Date.now() + ms; for (;;) { const m = all.findLast(f); if (m) return m; assert.ok(Date.now() < end, 'waited too long for ' + f); await new Promise(r => setTimeout(r, 20)); } } });
  ws.onerror = bad;
});
const wait = ms => new Promise(r => setTimeout(r, ms));

test('strangers see each other in the lobby, become friends and call each other to play', async () => {
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  const { port } = server.address(), a = await connect(port), b = await connect(port);
  a.say({ t: 'hello', name: 'Bobby', cls: 'Druid', level: 9 }); b.say({ t: 'hello', name: 'Joe', cls: 'Monk', level: 3 });
  const me = await a.until(m => m.t === 'soul'), you = await b.until(m => m.t === 'soul');
  a.say({ t: 'at', x: 10, y: 20, fx: 0, fy: 1 }); b.say({ t: 'at', x: 60.55, y: 20, fx: 1, fy: 0, r: 1 });
  const crowd = await a.until(m => m.t === 'crowd' && m.who.length === 2), joe = crowd.who.find(w => w.name === 'Joe');
  assert.equal(joe.soul, you.soul); assert.ok(!JSON.stringify(crowd).includes(you.key), 'nobody hears the key of another');
  const seen = await a.until(m => m.t === 'sq' && m.p.length === 2);
  assert.ok(Math.abs(seen.p.find(p => p.id === joe.id).x - 60.6) < 0.11);
  // Before they are friends one cannot call the other.
  a.say({ t: 'call', soul: you.soul }); a.say({ t: 'ask', soul: you.soul }); a.say({ t: 'ask', soul: you.soul });
  assert.equal((await b.until(m => m.t === 'ask')).name, 'Bobby');
  b.say({ t: 'yes', soul: me.soul });
  assert.equal((await a.until(m => m.t === 'friend')).soul, you.soul); await b.until(m => m.t === 'friend');
  assert.equal(b.all.filter(m => m.t === 'ask').length, 1); assert.ok(!b.all.some(m => m.t === 'call'));
  await a.until(m => m.t === 'pals' && m.who.length === 1 && m.who[0].at === 'lobby');
  // A room is opened, and the friend called into it.
  a.say({ t: 'join', mode: 'coop', name: 'Bobby', cls: 'Druid', v: 3, room: 'new' });
  const { room } = await a.until(m => m.t === 'you'); a.say({ t: 'call', soul: you.soul });
  const call = await b.until(m => m.t === 'call'); assert.deepEqual([call.mode, call.room, call.name], ['coop', room, 'Bobby']);
  b.say({ t: 'join', mode: call.mode, name: 'Joe', cls: 'Monk', v: 3, room: call.room });
  await a.until(m => m.t === 'wait' && m.n === 2); a.say({ t: 'go' }); await b.until(m => m.t === 'start');
  await b.until(m => m.t === 'pals' && m.who[0] && m.who[0].at === 'match');
  await wait(400);
  assert.equal((await (await fetch(`http://127.0.0.1:${port}/`)).json()).lobby, 0, 'whoever fights is not in the lobby');
  // Back in the lobby afterwards, and friends still when they come another day with their keys.
  a.say({ t: 'bye' }); a.say({ t: 'at', x: 1, y: 1 }); await b.until(m => m.t === 'pals' && m.who[0] && m.who[0].at === 'lobby');
  b.close(); await a.until(m => m.t === 'pals' && m.who.length === 0 && a.all.indexOf(m) > 5);
  const c = await connect(port); c.say({ t: 'hello', key: you.key, friends: [me.soul], name: 'Joe', cls: 'Monk' });
  assert.equal((await c.until(m => m.t === 'soul')).soul, you.soul); await c.until(m => m.t === 'pals' && m.who.length === 1);
  c.say({ t: 'call', soul: me.soul }); assert.equal((await a.until(m => m.t === 'call')).mode, '', 'only into the lobby');
  // The same player from a second window: the first is told.
  const d = await connect(port); d.say({ t: 'hello', key: you.key, friends: [me.soul], name: 'Joe', cls: 'Monk' }); await c.until(m => m.t === 'twin');
  a.close(); c.close(); d.close(); await wait(100); stop();
});

test('friends find the same lobby, a full one leads to another, and a no is a no', () => {
  const s = new Squares(() => 1e9), all = [];
  const come = (name, m = {}) => { const who = { match: null, soul: null, got: [], send: x => who.got.push(x) }; s.hello(who, m, { name, cls: 'Monk', level: 1 }); all.push(who); return who; };
  const first = come('First'), key = first.got.find(m => m.t === 'soul').key;
  const crowd = Array.from({ length: MOST }, (_, i) => come('P' + i)); for (const w of crowd) s.hear(w, { t: 'at', x: 0, y: 0 });
  s.hear(first, { t: 'at', x: 0, y: 0 });
  assert.equal(s.squares.size, 2); assert.equal(first.soul.square.size, 1);
  const pal = come('Pal', { friends: [first.soul.id] }); first.soul.friends.add(pal.soul.id);
  s.gone(crowd[0]); s.hear(pal, { t: 'at', x: NaN, y: 1e9 });
  assert.equal(pal.soul.square, first.soul.square, 'beside the friend, though the other lobby is fuller'); assert.deepEqual([pal.soul.x, pal.soul.y], [0, 20000]);
  const [, x, y] = crowd; s.hear(x, { t: 'ask', soul: y.soul.id }); s.hear(y, { t: 'no', soul: x.soul.id }); s.hear(x, { t: 'ask', soul: y.soul.id });
  assert.equal(y.got.filter(m => m.t === 'ask').length, 1); s.hear(y, { t: 'yes', soul: x.soul.id }); assert.ok(!s.friends(x.soul, y.soul));
  s.hear(first, { t: 'part', soul: pal.soul.id }); s.step(6); assert.deepEqual(pal.got.filter(m => m.t === 'pals').pop().who, []);
  assert.ok(key.length === 36);
});

test('only friends in the same place hear a voice, and only friends see a name on Discord', () => {
  const s = new Squares(), come = (name, m = {}) => { const who = { match: null, soul: null, voice: false, got: [], heard: [], send: x => who.got.push(x), speak: b => who.heard.push(b) }; s.hello(who, m, { name, cls: 'Monk', level: 1 }); return who; };
  const a = come('A', { discord: '@Bobby.Joe' }), b = come('B', { discord: 'https://discord.gg/abCD12' }), c = come('C'), sound = Buffer.from([1, 2, 3]);
  for (const w of [a, b, c]) { s.hear(w, { t: 'at', x: 0, y: 0 }); s.hear(w, { t: 'voice', on: 1 }); }
  s.speak(a, sound); assert.equal(b.heard.length + c.heard.length, 0, 'strangers hear nothing');
  s.hear(a, { t: 'ask', soul: b.soul.id }); s.hear(b, { t: 'yes', soul: a.soul.id });
  s.speak(a, sound); assert.equal(b.heard[0].toString('latin1'), a.soul.id + '\x01\x02\x03'); assert.equal(c.heard.length + a.heard.length, 0);
  s.step(6); assert.equal(b.got.filter(m => m.t === 'pals').pop().who[0].discord, 'bobby.joe'); assert.equal(a.got.filter(m => m.t === 'pals').pop().who[0].discord, 'discord.gg/abCD12');
  assert.ok(!JSON.stringify(c.got).includes('bobby.joe'));
  a.match = { phase: 'play' }; s.speak(a, sound); assert.equal(b.heard.length, 1, 'not out of a match into the lobby'); b.match = a.match; s.speak(a, sound); assert.equal(b.heard.length, 2);
  s.hear(b, { t: 'voice', on: 0 }); s.speak(a, sound); assert.equal(b.heard.length, 2); a.match = null; s.hear(a, { t: 'out' }); s.hear(b, { t: 'voice', on: 1 }); b.match = null; s.speak(a, sound); assert.equal(b.heard.length, 2, 'nowhere but behind the gate');
  assert.deepEqual(['x', 'java script', 'https://evil.example/abc', 'discord.gg/<b>', 'Name_1'].map(discord), ['', '', '', '', 'name_1']);
});

test('what is written goes to friends, a phrase to everybody, and whoever is blocked is gone', () => {
  let time = 1e9; const notes = [], s = new Squares(() => time += 1000, x => notes.push(x));
  const come = (name, m = {}) => { const who = { match: null, soul: null, got: [], send: x => who.got.push(x), speak() {} }; s.hello(who, { name, ...m }, { name, cls: 'Monk', level: 1 }); s.hear(who, { t: 'at', x: 0, y: 0 }); return who; };
  const last = (w, t) => w.got.filter(m => m.t === t).pop();
  const a = come('A'), b = come('B'), c = come('C');
  s.hear(a, { t: 'ask', soul: b.soul.id }); s.hear(b, { t: 'yes', soul: a.soul.id });
  s.hear(a, { t: 'say', text: ' hello   there ' }); assert.equal(last(b, 'say').text, 'hello there'); assert.equal(last(c, 'say'), undefined); assert.equal(last(a, 'said').n, 1);
  s.hear(a, { t: 'say', text: 'go to evil.example.com now' }); assert.equal(last(b, 'say').text, 'hello there'); assert.ok(last(a, 'unsaid'));
  s.hear(c, { t: 'phrase', n: 2 }); assert.equal(last(a, 'phrase').n, 2); assert.equal(last(a, 'phrase').name, 'C'); s.hear(c, { t: 'phrase', n: 99 }); assert.equal(a.got.filter(m => m.t === 'phrase').length, 1);
  s.hear(b, { t: 'report', soul: a.soul.id, why: 1 }); assert.match(notes[0], /"why":"words".*"said":\["hello there"\]/);
  assert.deepEqual(last(b, 'crowd').who.map(w => w.name), ['B', 'C']); assert.deepEqual(last(a, 'crowd').who.map(w => w.name), ['A', 'C']); assert.deepEqual(last(c, 'crowd').who.length, 3);
  s.step(6); assert.equal(last(b, 'sq').p.length, 2); assert.deepEqual(last(a, 'pals').who, []);
  s.hear(a, { t: 'say', text: 'still there?' }); s.hear(a, { t: 'ask', soul: b.soul.id }); s.hear(a, { t: 'phrase', n: 1 }); assert.equal(last(b, 'say').text, 'hello there'); assert.equal(b.got.filter(m => m.t === 'ask').length, 1, 'only the first, from before'); assert.equal(last(b, 'phrase').name, 'C');
  // Another day the block still holds, and they are put into different lobbies.
  s.gone(a); const again = come('A', { blocked: [b.soul.id] }); assert.notEqual(again.soul.square, b.soul.square);
  s.hear(b, { t: 'unblock', soul: a.soul && a.soul.id });
});
test('names and words are fit to be shown', () => {
  const w = require('./words');
  assert.deepEqual(['Bobby Joe', '  Zoë-7 ', 'Sh1tHead', 'F u c k', '<b>Ann</b>', 'Dick', 'Dickens', 'Cassandra', ''].map(w.name), ['Bobby Joe', 'Zoë-7', '', '', 'bAnnb', '', 'Dickens', 'Cassandra', '']);
  assert.equal(w.text('what the f**k'), 'what the f**k'); assert.equal(w.text('you SHIIIT now'), 'you **** now'); assert.equal(w.text('call 555 123 4567'), ''); assert.equal(w.text('wave 3 of 6'), 'wave 3 of 6'); assert.equal(w.text('x'.repeat(500)).length, 120);
});

test('a status is seen over a head in the lobby, and blows there are only shown', () => {
  const s = new Squares(), come = (name, m = {}) => { const who = { match: null, soul: null, got: [], send: x => who.got.push(x) }; s.hello(who, m, { name, cls: 'Monk', level: 1 }); s.hear(who, { t: 'at', x: 0, y: 0 }); return who; };
  const last = (w, t) => w.got.filter(m => m.t === t).pop(), a = come('A', { status: 'looking for co-op!' }), b = come('B');
  assert.equal(last(b, 'crowd').who[0].status, 'looking for co-op!');
  s.hear(a, { t: 'status', text: 'one two three four five six' }); assert.equal(last(a, 'status').text, 'one two three four'); assert.equal(last(b, 'crowd').who[0].status.length, 18);
  s.hear(a, { t: 'status', text: 'discord.gg/abc' }); assert.equal(last(b, 'crowd').who[0].status, ''); s.hear(a, { t: 'status', text: 'sh1t' }); assert.ok(!last(a, 'status').text.includes('sh1t'));
  s.hear(a, { t: 'at', x: 1, y: 2, s: 0.4, n: 2, b: 1, c: 3 }); s.step(2); let p = last(b, 'sq').p.find(q => q.x === 1); assert.deepEqual([p.s, p.n, p.b, p.k], [0.4, 2, 1, 3]);
  s.hear(a, { t: 'at', x: 1, y: 2, s: 9, n: 'x', c: 99 }); s.step(2); p = last(b, 'sq').p.find(q => q.x === 1); assert.deepEqual([p.s, p.n, p.b, p.k], [1, 0, 0, 5]);
  s.hear(a, { t: 'h', id: -2, p: 10 }); assert.ok(!('l' in p), 'nobody has a life to lose there');
});
