// What players may show to others: names, and what they write. Kept short on purpose; block and report do the rest.
'use strict';
const SWAP = { 0: 'o', 1: 'i', 3: 'e', 4: 'a', 5: 's', 7: 't', 8: 'b', '@': 'a', $: 's', '!': 'i', '|': 'i' };
const plain = s => String(s).normalize('NFKD').toLowerCase().replace(/[0134578@$!|]/g, c => SWAP[c]).replace(/[^a-z]/g, '');
const tight = s => s.replace(/(.)\1+/g, '$1');
// Anywhere in a word, however it is spelled; and those that are only bad as a word of their own.
const INSIDE = ['fuck', 'shit', 'cunt', 'nigger', 'nigga', 'faggot', 'whore', 'pussy', 'bitch', 'asshole', 'rapist', 'penis', 'vagina', 'porn', 'hitler', 'retard', 'pedo', 'dildo', 'slut'].map(tight);
const ALONE = new Set(['fag', 'cock', 'dick', 'cum', 'tits', 'rape', 'nazi', 'kkk', 'sex', 'ass', 'kys', 'twat', 'wank'].map(tight));
// Players are not to be sent off to strangers' pages or phones.
const AWAY = /(https?:|www\.|\b[a-z0-9-]+\.(com|net|org|gg|io|ru|xyz|link|me|tv)\b|\d[\d\s().-]{6,}\d)/i;

const foul = s => { const t = tight(plain(s)); return ALONE.has(t) || INSIDE.some(w => t.includes(w)); };
function name(v) {
  const s = String(v || '').replace(/[^\p{L}\p{N} '-]/gu, '').replace(/\s+/g, ' ').trim().slice(0, 16);
  return s && !foul(s) && !s.split(' ').some(foul) ? s : '';
}
function text(v) {
  const s = String(v || '').replace(/[\p{C}]/gu, '').replace(/\s+/g, ' ').trim().slice(0, 120);
  if (AWAY.test(s)) return '';
  return s.split(' ').map(w => foul(w) ? '****' : w).join(' ');
}
// A line over somebody's head, for everybody in the lobby.
const status = v => { const s = [...text(v)].slice(0, 18).join('').trim(); return foul(s) ? '' : s; };
module.exports = { name, text, status, foul };
