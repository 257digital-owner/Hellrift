// Who is in the lobby, and who is whose friend. The lobby is one place shared by everybody in it, up to MOST at a time;
// when it is full another like it opens. The server keeps nothing: each game remembers its own friends and says who they
// are when it calls, and two are friends only while both say so.
'use strict';
const { createHash, randomUUID } = require('crypto');
const words = require('./words');

const MOST = 16, FRIENDS = 60, ASKS = 30, PAUSE = 4000, REPORTS = 8, PHRASES = 12;
const WHY = ['name', 'words', 'voice', 'other'];
const ids = (list, me) => new Set((Array.isArray(list) ? list : []).filter(f => /^[0-9a-f]{12}$/.test(f) && f !== me).slice(0, FRIENDS));
// A name on Discord, or the code of an invitation to a server there; nothing else is passed on.
const discord = v => {
  const s = String(v || '').trim(), code = /^(?:https:\/\/)?(?:www\.)?(?:discord\.gg|discord\.com\/invite)\/([A-Za-z0-9-]{2,32})\/?$/.exec(s);
  if (code) return 'discord.gg/' + code[1];
  return /^[a-z0-9._]{2,32}$/.test(s.replace(/^@/, '').toLowerCase()) ? s.replace(/^@/, '').toLowerCase() : '';
};
const number = (v, most) => Number.isFinite(v) ? Math.max(-most, Math.min(most, v)) : 0;
const round = (v, k) => Math.round(v * k) / k;

class Squares {
  constructor(now = Date.now, note = line => console.log(line)) { this.now = now; this.note = note; this.souls = new Map(); this.squares = new Set(); this.count = 0; }

  // A game says who it is. Its key is its own secret; others only ever see what is made from it.
  hello(who, m, card) {
    const key = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(m.key) ? m.key : randomUUID();
    const id = createHash('sha256').update('hellrift friend ' + key).digest('hex').slice(0, 12);
    const blocked = ids(m.blocked, id), friends = ids(m.friends, id);
    for (const b of blocked) friends.delete(b);
    const old = this.souls.get(id);
    // The same player from somewhere else: only the last of them is there.
    if (old && old.who !== who) { this.gone(old.who); old.who.send({ t: 'twin' }); }
    if (who.soul && who.soul.id !== id) this.gone(who);
    const soul = who.soul || { who, id, n: ++this.count, square: null, x: 0, y: 0, fx: 0, fy: 1, r: 0, s: 0, k: 0, b: 0, c: 0, was: '', stirred: true, asks: new Set(), refused: new Set(), asked: 0, called: new Map(), reports: 0, spoke: 0, words: [] };
    Object.assign(soul, card, { friends, blocked, discord: discord(m.discord), status: words.status(m.status) });
    who.soul = soul;
    this.souls.set(id, soul);
    who.send({ t: 'soul', soul: id, key, name: words.name(m.name) });
    if (soul.square) this.crowd(soul.square);
    this.stir(soul);
  }
  gone(who) {
    const soul = who.soul;
    if (!soul) return;
    this.out(soul);
    who.soul = null;
    if (this.souls.get(soul.id) === soul) this.souls.delete(soul.id);
    this.stir(soul);
  }

  friends(a, b) { return !!a && !!b && a.friends.has(b.id) && b.friends.has(a.id) && !this.hides(a, b); }
  // Whoever has blocked somebody, and whoever was blocked, are not there for each other.
  hides(a, b) { return !!a && !!b && (a.blocked.has(b.id) || b.blocked.has(a.id)); }
  pals(soul) { return [...soul.friends].map(f => this.souls.get(f)).filter(o => this.friends(soul, o)); }
  // Something about them has changed that their friends are to hear of.
  stir(soul) { soul.stirred = true; for (const o of this.pals(soul)) o.stirred = true; }
  where(soul) { return soul.who.match ? 'match' : soul.square ? 'lobby' : 'game'; }
  face(soul) { return { soul: soul.id, name: soul.name, cls: soul.cls, level: soul.level }; }

  into(soul) {
    const mine = this.pals(soul);
    const room = [...this.squares].filter(s => s.size < MOST && ![...s].some(o => this.hides(soul, o))).map(s => [mine.filter(o => o.square === s).length * 100 + s.size, s]).sort((a, b) => b[0] - a[0])[0];
    const square = room ? room[1] : new Set();
    this.squares.add(square);
    square.add(soul);
    soul.square = square;
    this.crowd(square);
  }
  out(soul) {
    const square = soul.square;
    if (!square) return;
    soul.square = null;
    square.delete(soul);
    if (square.size) this.crowd(square); else this.squares.delete(square);
  }
  crowd(square) {
    square.fresh = true;
    for (const s of square) s.who.send({ t: 'crowd', id: s.n, who: [...square].filter(o => !this.hides(s, o)).map(o => ({ id: o.n, ...this.face(o), status: o.status })) });
  }

  hear(who, m) {
    const soul = who.soul;
    if (!soul) return;
    const target = typeof m.soul === 'string' ? this.souls.get(m.soul) : null, other = this.hides(soul, target) ? null : target;
    if (m.t === 'at') {
      if (who.match && who.match.phase !== 'wait') return;
      if (!soul.square) this.into(soul);
      [soul.x, soul.y, soul.fx, soul.fy] = [round(number(m.x, 20000), 10), round(number(m.y, 20000), 10), round(number(m.fx, 1), 100), round(number(m.fy, 1), 100)];
      // What they do is shown to the others, and does nothing to anybody: a blow, which of the three, a block, a spell.
      if (m.r) soul.r = 1;
      const did = (v, most) => Math.max(0, Math.min(most, Math.floor(Number(v)) || 0));
      soul.s = round(Math.max(0, number(m.s, 1)), 100); soul.k = did(m.n, 2); soul.b = m.b ? 1 : 0;
      if (m.c) soul.c = did(m.c, 5);
      soul.square.fresh = true;
    } else if (m.t === 'out') this.out(soul);
    else if (m.t === 'say' || m.t === 'phrase') {
      if (this.now() - soul.spoke < 700) return;
      soul.spoke = this.now();
      const near = [...(who.match ? [...who.match.crowd].map(w => w.soul) : soul.square || [])].filter(o => o && o !== soul && !this.hides(soul, o));
      if (m.t === 'phrase') {
        const n = Math.floor(Number(m.n));
        if (n >= 0 && n < PHRASES) for (const o of near) o.who.send({ t: 'phrase', n, id: soul.n, ...this.face(soul) });
        return;
      }
      // What is freely written goes to friends only, as a voice does.
      const text = words.text(m.text);
      if (!text) { who.send({ t: 'unsaid' }); return; }
      soul.words = [...soul.words, text].slice(-6);
      const heard = near.filter(o => this.friends(soul, o));
      for (const o of heard) o.who.send({ t: 'say', text, id: soul.n, ...this.face(soul) });
      who.send({ t: 'said', text, n: heard.length });
    } else if (m.t === 'block' || m.t === 'report') {
      if (!/^[0-9a-f]{12}$/.test(m.soul) || m.soul === soul.id) return;
      if (m.t === 'report' && target && ++soul.reports <= REPORTS) this.note('REPORT ' + JSON.stringify({ why: WHY[m.why] || 'other', of: target.id, name: target.name, status: target.status, by: soul.id, said: target.words, at: new Date(this.now()).toISOString() }));
      if (target) this.stir(soul);
      if (soul.blocked.size < FRIENDS) soul.blocked.add(m.soul);
      soul.friends.delete(m.soul); soul.asks.delete(m.soul); soul.stirred = true;
      if (target) { target.asks.delete(soul.id); target.stirred = true; }
      if (soul.square) this.crowd(soul.square);
    } else if (m.t === 'unblock') { soul.blocked.delete(m.soul); if (soul.square) this.crowd(soul.square); }
    else if (m.t === 'voice') who.voice = !!m.on;
    else if (m.t === 'status') { soul.status = words.status(m.text); who.send({ t: 'status', text: soul.status }); if (soul.square) this.crowd(soul.square); }
    else if (m.t === 'discord') { soul.discord = discord(m.name); this.stir(soul); }
    else if (m.t === 'ask') {
      if (!other || other === soul || other.square !== soul.square || !soul.square || this.friends(soul, other)) return;
      if (soul.asks.has(other.id)) return this.befriend(soul, other);
      // Whoever said no is not asked again, and the one who asks is not told.
      if (other.refused.has(soul.id) || other.asks.has(soul.id) || ++soul.asked > ASKS) return;
      other.asks.add(soul.id);
      other.who.send({ t: 'ask', ...this.face(soul) });
    } else if (m.t === 'yes') {
      if (!soul.asks.delete(m.soul)) return;
      if (other) this.befriend(soul, other); else who.send({ t: 'missed' });
    } else if (m.t === 'no') { if (soul.asks.delete(m.soul)) soul.refused.add(m.soul); }
    else if (m.t === 'part') {
      if (other) this.stir(soul);
      soul.friends.delete(m.soul);
      soul.stirred = true;
    } else if (m.t === 'call') {
      if (!this.friends(soul, other) || this.now() - (soul.called.get(other.id) || 0) < PAUSE) return;
      soul.called.set(other.id, this.now());
      const match = who.match && who.match.room && who.match.open ? who.match : null;
      other.who.send({ t: 'call', ...this.face(soul), mode: match ? match.mode : '', room: match ? match.room : '' });
    }
  }
  // A voice goes to friends who listen, and only while both are in the same lobby or the same match.
  speak(who, sound) {
    const soul = who.soul;
    if (!soul || !who.voice || !sound.length) return;
    const together = o => who.match ? o.who.match === who.match : !o.who.match && soul.square && o.square === soul.square;
    let whole = null;
    for (const o of this.pals(soul)) if (o.who.voice && together(o)) o.who.speak(whole = whole || Buffer.concat([Buffer.from(soul.id), sound]));
  }
  befriend(a, b) {
    for (const [x, y] of [[a, b], [b, a]]) {
      x.asks.delete(y.id); x.refused.delete(y.id);
      if (x.friends.size < FRIENDS) x.friends.add(y.id);
      x.who.send({ t: 'friend', ...this.face(y) });
    }
    this.stir(a); this.stir(b);
  }

  // Seven times a second: who is where, to all who see them; and now and then how friends are doing.
  step(beat) {
    for (const square of this.squares) {
      for (const s of [...square]) if (s.who.match && s.who.match.phase !== 'wait') this.out(s);
      if (!square.fresh || square.size < 2) continue;
      square.fresh = false;
      const p = new Map([...square].map(s => [s, { id: s.n, x: s.x, y: s.y, fx: s.fx, fy: s.fy, r: s.r, s: s.s, n: s.k, b: s.b, k: s.c }]));
      for (const s of square) { s.r = s.c = 0; s.who.send({ t: 'sq', p: [...p].filter(([o]) => !this.hides(s, o)).map(([, q]) => q) }); }
    }
    if (beat % 6) return;
    for (const soul of this.souls.values()) { const at = this.where(soul); if (at !== soul.was) { soul.was = at; this.stir(soul); } }
    for (const soul of this.souls.values()) {
      if (!soul.stirred) continue;
      soul.stirred = false;
      soul.who.send({ t: 'pals', who: this.pals(soul).map(o => ({ ...this.face(o), at: this.where(o), discord: o.discord })) });
    }
  }
}
module.exports = { Squares, MOST, discord };
