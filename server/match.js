// One match, played out here and nowhere else: who stands where, who is hurt, who has won. The games
// only say what their player does. Lengths are the game's own units from the middle of the circle, life
// is a share from 0 to 1, and blows are counted in ordinary blows of whoever strikes, so that heroes of
// any level meet as equals.
'use strict';

const MODES = { coop: { least: 1, most: 4 }, royale: { least: 2, most: 4 }, versus: { least: 2, most: 2 } };
const MAPS = 10;                // the maps of the Companion's Gate and of the Oblivion Gate: `REGIONS` in the game
const CIRCLE = 640;
// How far the platform of each map reaches, across and down, in games that know them: ovals, as they are painted.
const RIMS = [
  [567, 344],
  [500, 368],
  [548, 239],
  [567, 298],
  [640, 438],
  [640, 286],
  [640, 426],
  [640, 415],
  [640, 380],
  [640, 473],
];
const TICK = 1 / 15;
// The same guard as the game's `guard.rs`: seconds it holds, and what a blow on it costs.
const GUARD = 2, TOLL = 0.25, BROKEN = 1.5;
const ROLL = 0.45, ROLL_REST = 0.8;
const BLOW = 0.055;             // life one ordinary blow takes from another player
const WAVES = 5;
// A fallen friend is lifted by whoever stands this near for this long.
const LIFT = 2.5, NEAR = 95;
const KINDS = ['Skeleton', 'Imp', 'Goatman', 'Troll'];
const FOES = {
  lesser: { life: 4, speed: 125, size: 20, reach: 78, wind: 0.85, rest: 2.0, wide: 72, harm: 0.06, blows: 1 },
  elite: { life: 34, speed: 120, size: 28, reach: 120, wind: 1.0, rest: 2.6, wide: 112, harm: 0.12, blows: 1 },
  boss: { life: 120, speed: 95, size: 58, reach: 330, wind: 1.0, rest: 3.0, wide: 118, harm: 0.17, blows: 3 },
};
const number = v => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const apart = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const short = v => Math.round(v * 1000) / 1000;

class Match {
  constructor(mode, luck = Math.random, oval = false) {
    Object.assign(this, { mode, luck, players: new Map(), phase: 'wait', time: 0, start: null, foes: [], falls: [], news: [], wave: 0, rest: 0, ring: CIRCLE, round: 0, map: Math.floor(luck() * MAPS), ids: 1, winners: null, oval, room: '' });
    this.rim = oval ? RIMS[this.map] : [CIRCLE, CIRCLE];
  }
  // How far out something is: 1 at the edge.
  out(p) { return Math.hypot(p.x / this.rim[0], p.y / this.rim[1]); }
  // The place `far` lengths out, or as far as that goes on an oval.
  at(a, far) { const k = far / CIRCLE; return { x: Math.cos(a) * k * this.rim[0], y: Math.sin(a) * k * this.rim[1] }; }
  get most() { return MODES[this.mode].most; }
  get least() { return MODES[this.mode].least; }
  get open() { return this.phase === 'wait' && this.players.size < this.most; }
  standing() { return [...this.players.values()].filter(p => p.alive); }

  join(name, cls, level = 1) {
    const id = this.ids++;
    // Two of one name are told apart.
    const others = [...this.players.values()].map(p => p.name), plain = name;
    for (let n = 2; others.includes(name); n++) name = `${plain} ${n}`;
    this.players.set(id, { id, name, cls, level, away: 0, lift: 0, x: 0, y: 0, fx: 0, fy: 1, swing: 0, step: 0, blocking: false, life: 1, alive: true, guard: GUARD, broken: 0, roll: 0, rollRest: 0, potions: 3, sip: 0, wins: 0, power: 14, stride: 300, fixes: 0, felled: 0 });
    if (this.players.size >= this.most) this.start = Math.min(this.start ?? 3, 3);
    // Friends in a room of their own say themselves when to begin.
    else if (!this.room && this.players.size >= 2 && this.start === null) this.start = 15;
    return id;
  }
  leave(id) {
    this.players.delete(id);
    if (this.phase === 'wait' && this.players.size < 2) this.start = null;
    if (this.phase === 'play' && this.mode !== 'coop' && this.players.size < 2) this.finish([...this.players.keys()]);
    if (this.phase === 'play' && !this.players.size) this.finish([]);
  }
  // Somebody would rather not wait for more.
  go() {
    if (this.phase === 'wait' && this.players.size >= this.least) this.start = Math.min(this.start ?? 1, 1);
  }

  begin() {
    this.phase = 'play';
    this.time = 0;
    this.round += 1;
    this.ring = CIRCLE;
    this.falls = [];
    const all = [...this.players.values()];
    all.forEach((p, i) => {
      const a = Math.PI / 2 + i * 2 * Math.PI / all.length, far = this.mode === 'coop' ? 110 : 420, at = this.mode === 'coop' ? { x: Math.cos(a) * far, y: Math.sin(a) * far } : this.at(a, far);
      Object.assign(p, { ...at, life: 1, alive: true, lift: 0, guard: GUARD, broken: 0, roll: 0, potions: this.round === 1 ? 3 : p.potions, stride: 300, fixes: p.fixes + 1 });
    });
    if (this.mode === 'coop') { this.wave = 0; this.rest = 3; }
  }
  finish(winners) {
    this.phase = 'over';
    this.winners = winners;
  }

  // ---- what the players say they do

  move(id, m) {
    const p = this.players.get(id);
    if (!p || this.phase !== 'play' || !p.alive) return;
    const to = { x: number(m.x), y: number(m.y) }, far = apart(p, to);
    // Their word is taken for where they walked, but not for how fast.
    if (far <= p.stride + 20) {
      p.stride -= far;
      const out = this.out(to), k = out > 1 ? 1 / out : 1;
      p.x = to.x * k; p.y = to.y * k;
    } else {
      p.fixes += 1;
    }
    const long = Math.hypot(number(m.fx), number(m.fy)) || 1;
    p.fx = number(m.fx) / long; p.fy = number(m.fy) / long;
    p.swing = clamp(number(m.s), 0, 1); p.step = clamp(Math.floor(number(m.n)), 0, 2);
    p.blocking = m.b === 1 && p.broken <= 0 && p.guard > 0;
    if (m.r === 1 && p.rollRest <= 0) { p.roll = ROLL; p.rollRest = ROLL_REST; }
  }
  drink(id) {
    const p = this.players.get(id);
    if (p && p.alive && this.phase === 'play' && p.potions > 0 && p.sip <= 0 && p.life < 1) {
      p.potions -= 1; p.sip = 8; p.life = Math.min(1, p.life + 0.35);
    }
  }
  // A blow of `power` ordinary blows on another player or a creature.
  strike(id, target, power) {
    const p = this.players.get(id);
    if (!p || !p.alive || this.phase !== 'play') return;
    power = Math.min(clamp(number(power), 0, 10), p.power);
    if (power <= 0) return;
    const foe = this.foes.find(f => f.id === target);
    const other = foe || (this.mode === 'coop' ? null : this.players.get(-target));
    if (!other || other === p || apart(p, other) > 640) return;
    p.power -= power;
    if (foe) {
      foe.life -= power;
      if (foe.life <= 0) { this.foes = this.foes.filter(f => f !== foe); p.felled += 1; }
    } else if (other.alive) {
      this.hurt(other, power * BLOW, p);
    }
  }
  // Harm to a player: none in a roll, none on a guard that holds, all of it otherwise.
  hurt(p, harm, by) {
    if (!p.alive || p.roll > 0) return false;
    if (p.blocking) {
      if (p.guard > TOLL) {
        p.guard -= TOLL;
        this.news.push({ e: 'block', id: p.id });
        return false;
      }
      Object.assign(p, { guard: 0, broken: BROKEN, blocking: false });
      this.news.push({ e: 'broken', id: p.id });
    }
    p.life -= harm;
    if (p.life <= 0) {
      p.life = 0; p.alive = false; p.blocking = false;
      if (by) by.felled += 1;
      this.news.push({ e: 'fell', id: p.id, by: by ? by.id : 0 });
    }
    return true;
  }

  // ---- the clock

  step(dt = TICK) {
    if (this.phase === 'wait') {
      if (this.start !== null && (this.start -= dt) <= 0 && this.players.size >= this.least) this.begin();
      return;
    }
    if (this.phase !== 'play') return;
    this.time += dt;
    // Whoever lost the line has a while to come back; their hero stands where they left it.
    for (const p of [...this.players.values()]) if (p.away > 0 && (p.away -= dt) <= 0) this.leave(p.id);
    if (this.phase !== 'play') return;
    for (const p of this.players.values()) {
      p.power = Math.min(14, p.power + 5.5 * dt);
      p.stride = Math.min(420, p.stride + 620 * dt);
      p.roll = Math.max(0, p.roll - dt); p.rollRest = Math.max(0, p.rollRest - dt);
      p.sip = Math.max(0, p.sip - dt); p.broken = Math.max(0, p.broken - dt);
      if (p.blocking) { p.guard -= dt; if (p.guard <= 0) Object.assign(p, { guard: 0, broken: BROKEN, blocking: false }); }
      else p.guard = Math.min(GUARD, p.guard + 1.2 * dt);
    }
    if (this.mode === 'coop') { this.lifting(dt); this.creatures(dt); }
    if (this.mode === 'royale') this.closing(dt);
    this.landing(dt);
    this.judge(dt);
  }
  // Whoever has fallen in co-op rises again if a friend stays by them.
  lifting(dt) {
    const up = this.standing();
    for (const p of this.players.values()) {
      if (p.alive) continue;
      p.lift = Math.max(0, p.lift + (up.some(q => apart(p, q) < NEAR) ? dt / LIFT : -dt / LIFT / 2));
      if (p.lift < 1) continue;
      Object.assign(p, { alive: true, life: 0.5, lift: 0, guard: GUARD, broken: 0, fixes: p.fixes + 1 });
      this.news.push({ e: 'lifted', id: p.id });
    }
  }
  closing(dt) {
    if (this.time > 20) this.ring = Math.max(this.oval ? 260 : 150, CIRCLE - (this.time - 20) * 7);
    for (const p of this.standing()) if (this.out(p) * CIRCLE > this.ring) { p.roll = 0; const b = p.blocking; p.blocking = false; this.hurt(p, 0.07 * dt, null); p.blocking = b && p.alive; }
  }
  raise(kind, grade) {
    const n = this.players.size, a = this.luck() * 2 * Math.PI, far = grade === 'boss' ? 200 : 380 + this.luck() * 200;
    const life = FOES[grade].life * (grade === 'lesser' ? 1 : 1 + 0.6 * (n - 1));
    this.foes.push({ id: 1000 + this.ids++, kind, grade, ...this.at(a, far), life, full: life, wind: 0, rest: 1 + this.luck() * 2 });
  }
  creatures(dt) {
    if (!this.foes.length) {
      this.rest -= dt;
      if (this.rest > 0) return;
      if (this.wave > WAVES) return this.finish([...this.players.keys()]);
      this.wave += 1;
      this.rest = 4;
      for (const p of this.players.values()) if (!p.alive) Object.assign(p, { alive: true, life: 0.6, x: 0, y: 120, fixes: p.fixes + 1, guard: GUARD });
      if (this.wave > WAVES) this.raise('Guardian', 'boss');
      else {
        const many = 3 + this.wave + 2 * (this.players.size - 1);
        for (let i = 0; i < many; i++) this.raise(KINDS[Math.floor(this.luck() * KINDS.length)], 'lesser');
        if (this.wave >= 3) this.raise(KINDS[Math.floor(this.luck() * KINDS.length)], 'elite');
      }
      this.news.push({ e: 'wave', n: this.wave, of: WAVES + 1 });
    }
    const prey = this.standing();
    if (!prey.length) return;
    for (const f of this.foes) {
      const own = FOES[f.grade], near = prey.reduce((a, b) => (apart(f, a) < apart(f, b) ? a : b)), far = apart(f, near);
      f.fx = (near.x - f.x) / (far || 1); f.fy = (near.y - f.y) / (far || 1);
      f.rest -= dt;
      if (f.wind > 0) { f.wind -= dt; continue; }
      if (far < own.reach && f.rest <= 0) {
        f.wind = own.wind; f.rest = own.rest + this.luck() * 0.8 + own.wind;
        for (let i = 0; i < own.blows; i++) {
          const spread = i * 90, a = this.luck() * 2 * Math.PI;
          this.falls.push({ id: this.ids++, x: near.x + Math.cos(a) * spread, y: near.y + Math.sin(a) * spread, wide: own.wide, left: own.wind + i * 0.35, delay: own.wind + i * 0.35, harm: own.harm });
        }
      } else if (far > own.size + 34) {
        f.x += f.fx * own.speed * dt; f.y += f.fy * own.speed * dt;
      }
    }
    // Nobody stands inside anybody.
    for (const a of this.foes) for (const b of this.foes) {
      const far = apart(a, b), room = FOES[a.grade].size + FOES[b.grade].size;
      if (a.id < b.id && far < room) { const k = (room - far) / 2 / (far || 1); a.x -= (b.x - a.x) * k; a.y -= (b.y - a.y) * k; b.x += (b.x - a.x) * k; b.y += (b.y - a.y) * k; }
    }
  }
  landing(dt) {
    for (const d of this.falls) {
      d.left -= dt;
      if (d.left <= 0) for (const p of this.standing()) if (apart(p, d) < d.wide + 8) this.hurt(p, d.harm, null);
    }
    this.falls = this.falls.filter(d => d.left > 0);
  }
  judge() {
    const up = this.standing();
    if (this.mode === 'coop') { if (!up.length) this.finish([]); return; }
    if (up.length > 1) return;
    if (this.mode === 'royale') return this.finish(up.map(p => p.id));
    // Versus: the first to win two rounds.
    for (const p of up) p.wins += 1;
    const best = up[0];
    if (best && best.wins >= 2) this.finish([best.id]);
    else { this.begin(); this.news.push({ e: 'round', n: this.round }); }
  }

  // ---- what everybody is told

  waiting() {
    return { t: 'wait', mode: this.mode, n: this.players.size, of: this.most, in: this.start === null ? -1 : Math.max(0, Math.ceil(this.start)), room: this.room, who: [...this.players.values()].map(p => ({ id: p.id, name: p.name, cls: p.cls, level: p.level })) };
  }
  // How everybody did, the winners first.
  board() {
    const won = p => (this.winners || []).includes(p.id) ? 1 : 0;
    return [...this.players.values()].map(p => ({ id: p.id, name: p.name, cls: p.cls, level: p.level, felled: p.felled, wins: p.wins, won: won(p) })).sort((a, b) => b.won - a.won || b.wins - a.wins || b.felled - a.felled);
  }
  view() {
    const news = this.news; this.news = [];
    return {
      t: 'w', time: short(this.time), wave: this.wave, ring: Math.round(this.ring), round: this.round, news,
      p: [...this.players.values()].map(p => ({ id: p.id, x: short(p.x), y: short(p.y), fx: short(p.fx), fy: short(p.fy), s: short(p.swing), n: p.step, b: p.blocking ? 1 : 0, r: p.roll > 0 ? 1 : 0, l: short(p.life), g: short(p.guard), k: p.broken > 0 ? 1 : 0, d: p.potions, f: p.fixes, w: p.wins, h: short(p.lift), a: p.away > 0 ? 1 : 0, up: p.alive ? 1 : 0 })),
      m: this.foes.map(f => ({ id: f.id, kind: f.kind, grade: f.grade, x: short(f.x), y: short(f.y), fx: short(f.fx || 0), fy: short(f.fy || 1), l: short(f.life / f.full), c: f.wind > 0 ? short(1 - f.wind / FOES[f.grade].wind) : 0 })),
      z: this.falls.map(d => ({ id: d.id, x: short(d.x), y: short(d.y), wide: d.wide, left: short(d.left), delay: short(d.delay) })),
    };
  }
}

module.exports = { Match, MODES, MAPS, RIMS, CIRCLE, TICK, WAVES };
