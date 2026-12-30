// Hellrift's online server. Plain WebSockets carrying JSON, so the web game and a Godot build speak to it
// alike, and nothing but Node itself is needed to run it.
'use strict';
const http = require('http');
const { createHash, randomUUID, randomInt } = require('crypto');
const { Match, MODES, TICK } = require('./match');
const { Journey } = require('./journey');
const { Squares } = require('./square');
const words = require('./words');

const PORT = process.env.PORT || 10000;
const MOST_MATCHES = 40, LONGEST = 4096, TALK = 60, VOICE = 40;
// Seconds a lost player's place is kept, a finished match waits for another round, and the last of them for the others to want one.
const AWAY = 15, AFTER = 40, HURRY = 8;
// Pages that may connect. A program that is not a browser sends no origin.
const HOMES = (process.env.HOMES || 'https://257digital-owner.github.io,https://appassets.androidplatform.net').split(',');
const welcome = origin => !origin || HOMES.includes(origin) || /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin);

const matches = new Set(), squares = new Squares();
let playing = 0;

const server = http.createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'application/json', 'access-control-allow-origin': '*', 'cache-control': 'no-store' });
  res.end(JSON.stringify({ game: 'Hellrift', playing, matches: matches.size, lobby: [...squares.squares].reduce((n, s) => n + s.size, 0) }));
});

function frame(text, op = 1) {
  const body = Buffer.isBuffer(text) ? text : Buffer.from(text), n = body.length;
  const head = n < 126 ? Buffer.from([0x80 | op, n]) : n < 65536 ? Buffer.from([0x80 | op, 126, n >> 8, n & 255]) : Buffer.concat([Buffer.from([0x80 | op, 127, 0, 0, 0, 0]), Buffer.from([n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255])]);
  return Buffer.concat([head, body]);
}

server.on('upgrade', (req, socket) => {
  const key = req.headers['sec-websocket-key'];
  if (!key || !welcome(req.headers.origin)) { socket.end('HTTP/1.1 403 Forbidden\r\n\r\n'); return; }
  const accept = createHash('sha1').update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  socket.setNoDelay(true);
  const who = { match: null, soul: null, id: 0, v: 1, card: null, missed: 0, heard: Date.now(), said: 0, spoke: 0, voice: false,
    // A voice that would come late is not sent at all.
    speak: b => { if (socket.writable && socket.writableLength < 16000) socket.write(frame(b, 2)); }, send: m => { if (socket.writable && socket.writableLength < 200000) socket.write(frame(JSON.stringify(m))); }, close: () => socket.end(frame('', 8)) };
  sockets.add(who);
  playing += 1;
  let rest = Buffer.alloc(0), gone = false;
  const over = () => { if (!gone) { gone = true; playing -= 1; sockets.delete(who); lost(who); squares.gone(who); socket.destroy(); } };
  socket.on('data', data => {
    rest = Buffer.concat([rest, data]);
    while (rest.length >= 2) {
      const op = rest[0] & 15, masked = rest[1] & 128;
      let n = rest[1] & 127, at = 2;
      if (n === 126) { if (rest.length < 4) return; n = rest.readUInt16BE(2); at = 4; }
      // Nothing a game says is long, or in pieces, or without its mask.
      if (n > LONGEST || !masked || !(rest[0] & 128)) return over();
      if (rest.length < at + 4 + n) return;
      const mask = rest.subarray(at, at + 4), body = Buffer.from(rest.subarray(at + 4, at + 4 + n));
      for (let i = 0; i < n; i++) body[i] ^= mask[i & 3];
      rest = rest.subarray(at + 4 + n);
      who.heard = Date.now();
      if (op === 8) return over();
      if (op === 9) socket.write(frame(body, 10));
      if (op === 2 && n <= 600 && ++who.spoke <= VOICE) squares.speak(who, body);
      if (op === 1 && ++who.said <= TALK) { try { hear(who, JSON.parse(body.toString())); } catch { return over(); } }
    }
  });
  socket.on('error', over); socket.on('close', over); socket.on('end', over);
});
const sockets = new Set();

function tell(match, what) { for (const who of match.crowd) who.send(what); }
function waiting(match) { tell(match, { ...match.waiting(), here: playing }); }
function wanted(match) { tell(match, { t: 'again', n: match.wants.size, of: match.crowd.size }); }

function quit(who) {
  const match = who.match;
  if (!match) return;
  who.match = null;
  match.crowd.delete(who); match.wants.delete(who);
  match.leave(who.id);
  if (match.told) wanted(match);
}
// The line broke without a word. In the middle of a match their place is kept for a while.
function lost(who) {
  const match = who.match, p = match && match.players.get(who.id);
  if (!p || match.phase !== 'play' || who.v < 3) return quit(who);
  who.match = null;
  match.crowd.delete(who);
  p.away = AWAY; p.blocking = false; p.swing = 0;
}
function back(who, key) {
  if (typeof key === 'string' && key) for (const match of matches) for (const p of match.players.values()) {
    if (p.key !== key || match.phase !== 'play') continue;
    quit(who);
    // Their old line may not know yet that it is dead.
    for (const old of [...match.crowd]) if (old.id === p.id) { old.match = null; match.crowd.delete(old); old.close(); }
    p.away = 0; p.fixes += 1;
    Object.assign(who, { match, id: p.id, v: p.v || (match.wide ? 4 : 3), card: { name: p.name, cls: p.cls, level: p.level } });
    match.crowd.add(who);
    who.send({ t: 'back' });
    return;
  }
  who.send({ t: 'gone' });
}

// Games that know how walk the whole of a map together; `map` is the one the first of them has come to.
function found(mode, oval, room = '', wide = false, map = 0) {
  if (matches.size >= MOST_MATCHES) return null;
  const match = Object.assign(wide ? new Journey(map) : new Match(mode, Math.random, oval), { crowd: new Set(), wants: new Set(), hurry: HURRY, after: AFTER, room });
  matches.add(match);
  return match;
}
function enter(who, match) {
  match.crowd.add(who);
  who.match = match;
  who.id = match.join(who.card.name, who.card.cls, who.card.level);
  const p = match.players.get(who.id), key = p.key = randomUUID();
  p.v = who.v;
  who.send({ t: 'you', id: who.id, mode: match.mode, map: match.map, room: match.room, key });
}
function freeRoom() {
  const taken = new Set([...matches].map(x => x.room));
  for (;;) { const code = String(randomInt(1000, 10000)); if (!taken.has(code)) return code; }
}

// The secret isle, and the fortress of Malachor, whose fall opens it. Games from before it do not know the way there.
const FORTRESS = 10, ISLE = 16;
function onward(match) {
  if (!match.wide) return 0;
  if (!match.winners.length) return match.map;
  if (match.map === FORTRESS && [...match.wants].every(who => who.v >= 5)) return ISLE;
  return match.map === ISLE ? FORTRESS + 1 : (match.map + 1) % ISLE;
}

// What a hero goes by, made fit to be shown to others.
function card(m) {
  const name = words.name(m.name) || 'Pilgrim';
  const cls = String(m.cls || '').replace(/[^A-Za-z]/g, '').slice(0, 16);
  return { name, cls, level: Math.min(999, Math.max(1, Math.floor(Number(m.level) || 1))) };
}

function hear(who, m) {
  if (!m || typeof m !== 'object') return;
  if (m.t === 'n') return who.send({ t: 'n', k: Number(m.k) || 0 });
  if (m.t === 'back') return back(who, m.key);
  if (m.t === 'hello') return squares.hello(who, m, card(m));
  squares.hear(who, m);
  if (m.t === 'join' && Object.hasOwn(MODES, m.mode)) {
    quit(who);
    who.v = Math.floor(Number(m.v) || 1);
    who.card = card(m);
    // Games from before the painted platforms still play on a round one, among themselves.
    const oval = who.v >= 2, wide = who.v >= 4 && m.mode === 'coop', fits = x => x.oval === oval && (x.mode !== 'coop' || !!x.wide === (who.v >= 4)) && (!x.wide || x.map !== ISLE || who.v >= 5), map = Number.isInteger(m.map) ? m.map : Math.floor(Math.random() * 10), code = /^\d{4}$/.test(m.room) ? String(m.room) : '';
    let match;
    if (code) {
      match = [...matches].find(x => x.room === code && x.open && fits(x));
      // Nobody gets to try every code there is.
      if (!match) { who.missed += 1; who.send({ t: 'noroom' }); if (who.missed > 12) who.close(); return; }
    } else if (m.room === 'new') match = found(m.mode, oval, freeRoom(), wide, map);
    else match = [...matches].find(x => x.open && !x.room && x.mode === m.mode && fits(x) && ![...x.crowd].some(o => squares.hides(who.soul, o.soul))) || found(m.mode, oval, '', wide, map);
    if (!match) { who.send({ t: 'full' }); return; }
    enter(who, match);
    waiting(match);
    return;
  }
  const match = who.match;
  if (!match) return;
  if (m.t === 's') {
    match.move(who.id, m);
    // Everybody struck since the last word, in the same breath: a hero among many strikes more than may be said one by one.
    if (Array.isArray(m.h)) for (const o of m.h.slice(0, 40)) if (Array.isArray(o)) match.strike(who.id, Number(o[0]), o[1]);
  }
  else if (m.t === 'h') match.strike(who.id, m.id, m.p);
  else if (m.t === 'd') match.drink(who.id);
  else if (m.t === 'go') match.go();
  else if (m.t === 'again' && match.phase === 'over') { match.wants.add(who); wanted(match); }
  else if (m.t === 'bye') quit(who);
}

// A finished match waits a while for its players to want another one.
function afterwards(match, dt) {
  const { wants, crowd } = match;
  match.after -= dt;
  if (wants.size) match.hurry -= dt;
  if (wants.size >= match.least && (wants.size === crowd.size || match.hurry <= 0)) {
    matches.delete(match);
    // Won, the way leads on to the next map; lost, it is tried again.
    const next = found(match.mode, match.oval, match.room, match.wide, onward(match));
    for (const who of wants) { crowd.delete(who); enter(who, next); }
    waiting(next);
    next.go();
  } else if (match.after > 0 && crowd.size) return;
  matches.delete(match);
  for (const who of crowd) { who.match = null; who.send({ t: 'again', n: 0, of: 0 }); }
}

let last = Date.now(), beat = 0;
const clock = setInterval(() => {
  const now = Date.now(), dt = Math.min(0.2, (now - last) / 1000);
  last = now; beat += 1;
  for (const match of [...matches]) {
    if (match.told) { afterwards(match, dt); continue; }
    const before = match.phase;
    match.step(dt);
    if (match.phase === 'wait') { if (beat % 8 === 0) waiting(match); }
    else {
      if (before === 'wait') tell(match, { t: 'start', map: match.map, mode: match.mode, rim: match.rim, wide: match.wide ? 1 : 0 });
      const view = match.view();
      if (match.wide) for (const who of match.crowd) who.send(match.about(view, who.id)); else tell(match, view);
    }
    if (match.phase === 'over') {
      match.told = true;
      const board = match.board();
      for (const who of [...match.crowd]) {
        who.send({ t: 'end', won: match.winners.includes(who.id) ? 1 : 0, by: match.winners, felled: match.players.get(who.id)?.felled ?? 0, board });
        if (who.v < 3) { who.match = null; match.crowd.delete(who); }
      }
    }
    if (!match.crowd.size && ![...match.players.values()].some(p => p.away > 0)) matches.delete(match);
  }
  if (beat % 2 === 0) squares.step(beat);
  if (beat % 15 === 0) for (const who of sockets) { who.said = who.spoke = 0; if (now - who.heard > 30000) who.close(); }
}, TICK * 1000);

if (require.main === module) server.listen(PORT, '0.0.0.0', () => console.log(`Hellrift online, port ${PORT}`));
module.exports = { server, stop: () => { clearInterval(clock); server.close(); server.closeAllConnections(); } };
