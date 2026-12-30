// Hellrift's online server. Plain WebSockets carrying JSON, so the web game and a Godot build speak to it
// alike, and nothing but Node itself is needed to run it.
'use strict';
const http = require('http');
const { createHash } = require('crypto');
const { Match, MODES, TICK } = require('./match');

const PORT = process.env.PORT || 10000;
const MOST_MATCHES = 40, LONGEST = 2048, TALK = 60;
// Pages that may connect. A program that is not a browser sends no origin.
const HOMES = (process.env.HOMES || 'https://257digital-owner.github.io,https://appassets.androidplatform.net').split(',');
const welcome = origin => !origin || HOMES.includes(origin) || /^http:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/.test(origin);

const matches = new Set();
let playing = 0;

const server = http.createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'application/json', 'access-control-allow-origin': '*', 'cache-control': 'no-store' });
  res.end(JSON.stringify({ game: 'Hellrift', playing, matches: matches.size }));
});

function frame(text, op = 1) {
  const body = Buffer.from(text), n = body.length;
  const head = n < 126 ? Buffer.from([0x80 | op, n]) : n < 65536 ? Buffer.from([0x80 | op, 126, n >> 8, n & 255]) : Buffer.concat([Buffer.from([0x80 | op, 127, 0, 0, 0, 0]), Buffer.from([n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255])]);
  return Buffer.concat([head, body]);
}

server.on('upgrade', (req, socket) => {
  const key = req.headers['sec-websocket-key'];
  if (!key || !welcome(req.headers.origin)) { socket.end('HTTP/1.1 403 Forbidden\r\n\r\n'); return; }
  const accept = createHash('sha1').update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  socket.setNoDelay(true);
  const who = { match: null, id: 0, heard: Date.now(), said: 0, send: m => { if (socket.writable && socket.writableLength < 200000) socket.write(frame(JSON.stringify(m))); }, close: () => socket.end(frame('', 8)) };
  sockets.add(who);
  playing += 1;
  let rest = Buffer.alloc(0), gone = false;
  const over = () => { if (!gone) { gone = true; playing -= 1; sockets.delete(who); quit(who); socket.destroy(); } };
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
      if (op === 1 && ++who.said <= TALK) { try { hear(who, JSON.parse(body.toString())); } catch { return over(); } }
    }
  });
  socket.on('error', over); socket.on('close', over); socket.on('end', over);
});
const sockets = new Set();

function quit(who) {
  if (who.match) { who.match.crowd.delete(who); who.match.leave(who.id); who.match = null; }
}
function hear(who, m) {
  if (!m || typeof m !== 'object') return;
  if (m.t === 'join' && Object.hasOwn(MODES, m.mode)) {
    quit(who);
    const name = String(m.name || '').replace(/[^\p{L}\p{N} '-]/gu, '').trim().slice(0, 16) || 'Pilgrim';
    const cls = String(m.cls || '').replace(/[^A-Za-z]/g, '').slice(0, 16);
    // Games from before the painted platforms still play on a round one, among themselves.
    const oval = Number(m.v) >= 2;
    let match = [...matches].find(x => x.open && x.mode === m.mode && x.oval === oval);
    if (!match) {
      if (matches.size >= MOST_MATCHES) { who.send({ t: 'full' }); return; }
      match = Object.assign(new Match(m.mode, Math.random, oval), { crowd: new Set() });
      matches.add(match);
    }
    match.crowd.add(who);
    who.match = match;
    who.id = match.join(name, cls);
    who.send({ t: 'you', id: who.id, mode: match.mode, map: match.map });
    tell(match, match.waiting());
    return;
  }
  const match = who.match;
  if (!match) return;
  if (m.t === 's') match.move(who.id, m);
  else if (m.t === 'h') match.strike(who.id, m.id, m.p);
  else if (m.t === 'd') match.drink(who.id);
  else if (m.t === 'go') match.go();
  else if (m.t === 'bye') quit(who);
}
function tell(match, what) { for (const who of match.crowd) who.send(what); }

let last = Date.now(), beat = 0;
const clock = setInterval(() => {
  const now = Date.now(), dt = Math.min(0.2, (now - last) / 1000);
  last = now; beat += 1;
  for (const match of matches) {
    const before = match.phase;
    match.step(dt);
    if (match.phase === 'wait') { if (beat % 8 === 0) tell(match, match.waiting()); }
    else {
      if (before === 'wait') tell(match, { t: 'start', map: match.map, mode: match.mode, rim: match.rim });
      tell(match, match.view());
    }
    if (match.phase === 'over') {
      for (const who of match.crowd) { who.send({ t: 'end', won: match.winners.includes(who.id) ? 1 : 0, by: match.winners, felled: match.players.get(who.id)?.felled ?? 0 }); who.match = null; }
      match.crowd.clear();
    }
    if (match.phase === 'over' || !match.crowd.size) matches.delete(match);
  }
  if (beat % 15 === 0) for (const who of sockets) { who.said = 0; if (now - who.heard > 30000) who.close(); }
}, TICK * 1000);

if (require.main === module) server.listen(PORT, '0.0.0.0', () => console.log(`Hellrift online, port ${PORT}`));
module.exports = { server, stop: () => { clearInterval(clock); server.close(); server.closeAllConnections(); } };
