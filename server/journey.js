// Co-op across a whole map: friends walk one of the game's own maps together, from its gate through every hall to its
// Guardian. Where the floor runs is the game's own word: `lands.json` is written by the game's test `the_server_walks_the_
// same_maps`. Places are told from the middle of the Guardian's circle, as in every other match.
'use strict';
const { Match, FOES, KINDS, GUARD, apart, short } = require('./match');
const LANDS = require('./lands.json');

const CELL = 48, FAR = 0xffff;
const LIMIT = 46;               // cells a creature will follow somebody for
const WAKES = 430, SEEN = 1250;
const CALM = 700, REST = 0.03;  // life a second comes back while nothing is near
const SHRINE = 120, BLESS = 0.2;

// Unrolls the runs of rock and floor a land is written as.
const floors = LANDS.map(l => { const g = new Uint8Array(l.w * l.h); let at = 0, v = 0; for (const n of l.runs) { if (v) g.fill(1, at, at + n); at += n; v ^= 1; } return g; });

class Journey extends Match {
  constructor(map, luck = Math.random) {
    super('coop', luck, true);
    this.wide = true;
    this.map = Math.min(LANDS.length - 1, Math.max(0, Math.floor(Number(map) || 0)));
    this.land = LANDS[this.map]; this.floor = floors[this.map];
    this.rim = [0, 0];
    this.packs = []; this.left = 0; this.look = 0; this.ways = new Map(); this.risen = false; this.done = 0;
  }
  cell(p) {
    const x = Math.floor((p.x + this.land.mid[0]) / CELL), y = Math.floor((p.y + this.land.mid[1]) / CELL);
    return x < 0 || y < 0 || x >= this.land.w || y >= this.land.h ? -1 : y * this.land.w + x;
  }
  walkable(p) { const c = this.cell(p); return c >= 0 && this.floor[c] === 1; }
  // Edges are coarser here than in the game, so whoever is a step from the floor is on it.
  near(p) { for (const [x, y] of [[0, 0], [34, 0], [-34, 0], [0, 34], [0, -34]]) if (this.walkable({ x: p.x + x, y: p.y + y })) return true; return false; }
  settle(p, to) { if (this.near(to)) { p.x = to.x; p.y = to.y; } else p.fixes += 1; }

  begin() {
    super.begin();
    const all = [...this.players.values()], [sx, sy] = this.land.start;
    all.forEach((p, i) => { p.x = sx + (i - (all.length - 1) / 2) * 60; p.y = sy; });
    this.foes = []; this.risen = false; this.done = 0;
    this.packs = this.land.packs.map(([x, y, vault]) => ({ x, y, vault, awake: false }));
    this.left = this.packs.length;
    this.packs.forEach((pack, i) => {
      for (let k = 0; k < 2 + Math.min(4, all.length); k++) this.settleFoe(pack, i, 'lesser');
      if (pack.vault || this.luck() < 0.14) this.settleFoe(pack, i, 'elite');
    });
  }
  settleFoe(pack, i, grade) {
    let at = { x: pack.x, y: pack.y };
    for (let n = 0; n < 12; n++) {
      const a = this.luck() * 2 * Math.PI, far = 40 + this.luck() * 110, to = { x: pack.x + Math.cos(a) * far, y: pack.y + Math.sin(a) * far * 0.8 };
      if (this.walkable(to)) { at = to; break; }
    }
    this.foe(KINDS[Math.floor(this.luck() * KINDS.length)], grade, at, i);
  }
  foe(kind, grade, at, pack) {
    const life = FOES[grade].life * (grade === 'lesser' ? 1 : 1 + 0.6 * (this.players.size - 1));
    this.foes.push({ id: 1000 + this.ids++, kind, grade, x: at.x, y: at.y, fx: 0, fy: 1, life, full: life, wind: 0, rest: 0.6 + this.luck() * 1.6, pack, awake: false });
  }
  strike(id, target, power) {
    const f = this.foes.find(o => o.id === target);
    super.strike(id, target, power);
    if (f) this.wake(f);
  }
  wake(f) { for (const o of this.foes) if (o === f || (f.pack >= 0 && o.pack === f.pack)) o.awake = true; }

  // How many steps every cell about somebody is from them.
  way(p) {
    const { w } = this.land, floor = this.floor, d = new Uint16Array(floor.length).fill(FAR), from = this.cell(p);
    if (from < 0) return d;
    d[from] = 0;
    let edge = [from];
    for (let n = 1; n <= LIMIT && edge.length; n++) {
      const next = [];
      for (const c of edge) for (const o of [c - 1, c + 1, c - w, c + w]) if (floor[o] && d[o] === FAR) { d[o] = n; next.push(o); }
      edge = next;
    }
    return d;
  }
  // One step nearer by that count; straight on over the last of it.
  toward(f, p, d, step) {
    const c = this.cell(f), far = apart(f, p) || 1;
    let to = p;
    if (c >= 0 && d[c] > 2) {
      const { w } = this.land;
      let best = d[c], at = c;
      for (const x of [-1, 0, 1]) for (const y of [-w, 0, w]) {
        const o = c + x + y;
        if (d[o] < best && (!x || !y || (this.floor[c + x] && this.floor[c + y]))) { best = d[o]; at = o; }
      }
      if (at !== c) to = { x: (at % w + 0.5) * CELL - this.land.mid[0], y: (Math.floor(at / w) + 0.5) * CELL - this.land.mid[1] };
    }
    const long = to === p ? far : apart(f, to) || 1, go = { x: f.x + (to.x - f.x) / long * step, y: f.y + (to.y - f.y) / long * step };
    if (this.near(go)) { f.x = go.x; f.y = go.y; }
  }

  // Everybody who has fallen gets up beside somebody who has not.
  raiseFallen() {
    const by = this.standing()[0];
    if (by) for (const p of this.players.values()) if (!p.alive) Object.assign(p, { alive: true, life: 0.6, lift: 0, x: by.x, y: by.y, fixes: p.fixes + 1, guard: GUARD });
  }

  creatures(dt) {
    const prey = this.standing();
    if (!prey.length) return;
    if ((this.look -= dt) <= 0) { this.look = 0.35; this.ways = new Map(prey.map(p => [p.id, this.way(p)])); }
    const steps = (f, p) => { const d = this.ways.get(p.id), c = this.cell(f); return d && c >= 0 ? d[c] : FAR; };
    for (const f of this.foes) if (!f.awake && prey.some(p => apart(p, f) < (f.grade === 'boss' ? 620 : WAKES) && steps(f, p) < 18)) this.wake(f);
    const up = this.foes.filter(f => f.awake);
    for (const p of prey) {
      if (this.land.shrines.some(([x, y]) => apart(p, { x, y }) < SHRINE)) p.life = Math.min(1, p.life + BLESS * dt);
      else if (!up.some(f => apart(f, p) < CALM)) p.life = Math.min(1, p.life + REST * dt);
    }
    for (const f of up) {
      const own = FOES[f.grade], near = prey.reduce((a, b) => (steps(f, a) + apart(f, a) / 1e5 <= steps(f, b) + apart(f, b) / 1e5 ? a : b)), far = apart(f, near), n = steps(f, near);
      // Nobody to be got at: back to sleep, where they stand.
      if (n === FAR) { f.awake = f.wind > 0; f.wind = Math.max(0, f.wind - dt); continue; }
      f.fx = (near.x - f.x) / (far || 1); f.fy = (near.y - f.y) / (far || 1);
      f.rest -= dt;
      if (f.wind > 0) { f.wind -= dt; continue; }
      if (far < own.reach && f.rest <= 0 && n * CELL < far + 150) this.aim(f, near);
      else if (far > own.size + 34) this.toward(f, near, this.ways.get(near.id), own.speed * dt);
    }
    this.apart(up);
    this.packs.forEach((pack, i) => {
      if (pack.clear || this.foes.some(f => f.pack === i)) return;
      pack.clear = true; this.left -= 1;
      for (const p of this.players.values()) p.potions = Math.min(5, p.potions + (this.left % 3 === 0 ? 1 : 0));
      this.raiseFallen();
      this.news.push({ e: 'hall', n: this.left, of: this.packs.length });
    });
    this.wave = this.packs.length - this.left;
    if (this.left) return;
    if (!this.risen) {
      this.risen = true; this.raiseFallen();
      this.foe('Guardian', 'boss', { x: 0, y: -90 }, -1);
      this.news.push({ e: 'wave', n: 1, of: 1 });
    } else if (!this.foes.length && (this.done += dt) > 2) this.finish([...this.players.keys()]);
  }

  // What one of them is told: all that is said to everybody, but only the creatures about them, and the way to go.
  about(view, id) {
    const me = this.players.get(id);
    if (!me) return view;
    const close = o => apart(o, me) < SEEN;
    let goal = null;
    if (this.left) for (const pack of this.packs) { if (!pack.clear && (!goal || apart(me, pack) < apart(me, goal))) goal = pack; }
    else goal = this.foes[0];
    // Whoever is left of a hall may have wandered from it.
    if (goal && this.left) { const i = this.packs.indexOf(goal); goal = this.foes.filter(f => f.pack === i).sort((a, b) => apart(a, me) - apart(b, me))[0] || goal; }
    return { ...view, m: view.m.filter(close), z: view.z.filter(close), left: this.left, all: this.packs.length, goal: goal ? [short(goal.x), short(goal.y)] : [] };
  }
}

module.exports = { Journey, LANDS, CELL };
