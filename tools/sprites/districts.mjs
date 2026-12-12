#!/usr/bin/env bun
// The district crests are 32-pixel drawings, exported at the thumbnail scale.
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { Canvas } from './canvas.mjs';
import { Item, sheet } from './furnishings.mjs';
import { encodePng } from './png.mjs';

const colours = {
  o: '#140d24', h: '#44214a',
  W: '#fffbea', S: '#cfc4ea', I: '#9ec4ff', i: '#628ae7', v: '#394684',
  L: '#fff3a8', Y: '#ffd23f', O: '#ed8926',
  T: '#a8ffff', C: '#52e5ff', t: '#0daed7', c: '#1d7fa8', d: '#0f4b64',
  F: '#ffb3c6', R: '#ff5c7c', f: '#ee3065', r: '#b82242',
  K: '#ff4fd8', k: '#b81d98', P: '#b07aff', p: '#6d2ee6', V: '#4a249f',
  E: '#caff95', G: '#6bff95', g: '#138375',
};

// Each crest has a light, midtone and shadow for the enamel and a 24px motif.
const crests = [
  // Old Town. A coin-op cabinet with a red ball stick and a tiny invader.
  ['L', 'O', 'r', [
    '......ooooooooooooo.....',
    '.....oWWLLLLLLLLLYYoo...',
    '....oLWYYYYYYYYYYOOYYo..',
    '....oYOohhhhhohhhoOOOo..',
    '....oYoCYRYCYCYRCoORRo..',
    '....oYoohhhhhohhhoRfRo..',
    '....oRFFFFFFFFFFFRrfRo..',
    '.....oRoooooooooofrfRo..',
    '.....ooTttccccccoorfRo..',
    '.....ooCtdtCCdtcoorfRo..',
    '.....ooCddCTTCddoorfRo..',
    '.....ooddCWCCWCdoorfRo..',
    '....ooooCCCCCCCCoorfRo..',
    '...oFRRoddCddCddoorfRo..',
    '...oRfrooovvvvvvorffRo..',
    '....oWooSSSSSSSSfRRfRo..',
    '...oLoLLoooLoooLRRffRo..',
    '..oWYLYYffYYttYYRfffRo..',
    '..oYYYYYYYYYYYYYRfrrro..',
    '..oOOOOOOOOOOOOrfrrrro..',
    '...oRRrooooooRrfrrrro...',
    '...oFfroYooYorrrrrro....',
    '...oRfroOooOorrrroo.....',
    '....ooooooooooooo.......',
  ]],
  // Boardwalk. A plush bear tucked between the prongs of a crane.
  ['T', 'C', 'c', [
    '..........oooo..........',
    '..........oWio..........',
    '..........oWio..........',
    '........oooooooo........',
    '.......oWTTTTTCto.......',
    '......ooCCYYYYttoo......',
    '.....oWSotOYYOtoISo.....',
    '....oWioooccccoooISo....',
    '...oWio...oooo...oISo...',
    '..oWio.ooo....ooo.oISo..',
    '.oWio.oWFFooooFFRo.oISo.',
    '.oSooofFrrFFFFrrRfooovo.',
    '.oIiooFRfWWFFFFfRfooivo.',
    '.oIiooRFFFFFRRRRRfooivo.',
    '..oIioFFFFFRRRRRRfoivo..',
    '...oioFFWoRRRRWoRfoio...',
    '....ooRFooRWWRooRfoo....',
    '.....oFRRFWooWFRRfo.....',
    '.....ofFFWWWWWWFFro.....',
    '......ofRRWWWWRRro......',
    '.......offRRRRfro.......',
    '......oFRfoooorfRo......',
    '......oRffoYYofrro......',
    '.......oooooooooo.......',
  ]],
  // Downtown. A striped sunset behind the neon towers.
  ['F', 'K', 'k', [
    '...........oo...........',
    '..........oYYo..........',
    '..........oWYo..........',
    '......ooooWLLYoooo......',
    '......oWLLLLLLYYOo......',
    '.......oYLYYYYOOo.......',
    '........oYYYYOOo........',
    '......ooYYOOOYOooo......',
    '.....oLLYooOOooOLYo.....',
    '....oLYooYoYYYOooOOo....',
    '...oYYYYYoCoOOOOOOOOo...',
    '...oOOOOOoCoOOOOOOOOo...',
    '..ooffoootttooffffffoo..',
    '..oRRoKoCTTTCooRRRRRRo..',
    '.oofoPpoCtcdofoofooffoo.',
    '.oKKoPpoCTCdoKoCtoPpKKo.',
    '.oKKoKpoCvcdoKoCcoPpKKo.',
    '.oppoPpoCTCdoKoTcoKpKpo.',
    'oVVVoKpoCvcdoKoCcoPpVVVo',
    'oTCCoPpoCTCdopoItoKpCCCo',
    '.occovvoCvcdoVovvoVVcto.',
    '..ooPPPoCtcdoKKKKKppoo..',
    '....oooTCCCCCCtttooo....',
    '.......oooooooooo.......',
  ]],
  // Arena. Checkered flags and an open-wheel racer.
  ['E', 'G', 'g', [
    '........................',
    '..oooo............oooo..',
    '.oWWoooo........ooooWWo.',
    '.oWWooWWo......oWWooWWo.',
    '.oooWWooWo....oWooWWooo.',
    '..ooWWooWo....oWooWWoo..',
    '..oWWooWWo....oWWooWWo..',
    '..oWWooWWo....oWWooWWo..',
    '...ooooooIooooIoooooo...',
    '........oWWWWWWo........',
    '.......oWTCCCCito.......',
    '....ooooTCttttccoooo....',
    '...oFfffooCCCCooffffo...',
    '..oRFRRRffoYYoffRRffro..',
    '.oooooRRRoWLLYorRRooooo.',
    'oSSivoorfWLYYYOfrroSSivo',
    'oivvvoofroLYYYorrooivvvo',
    'ovvvvoRrroLYYOorrfovvvvo',
    'ovvvvofrooLYYOoorfovvvvo',
    'ovvvooooRfLYYOffoooovvvo',
    'oooooRFFFFFYYRRRRffooooo',
    '..oWFFFFFFFYYRRRRRRffo..',
    '..offffrrrrrrrrrrrrrro..',
    '...oooooooooooooooooo...',
  ]],
  // Skyline. A blue planet with a sweeping gold orbit.
  ['T', 'i', 'V', [
    '........................',
    '........................',
    '...........ooo..........',
    '.........ooWWToo........',
    '.......ooWTTTTCCoo......',
    '......oWTWTCCTCCtto.....',
    '.....oWWWTTCCCttctto....',
    '....oWTCCWCCtttttcttoooo',
    '....oTCCCTCtttiittccoLYo',
    '...oTCCtttttIiiiiccWLYOo',
    '...oCtttttIiiiiiiioLYOo.',
    '...oCtttiiIiippppWYYOo..',
    '..ootttiiiippppWLYYo....',
    '.oWOttiiipppWLLYYOpvo...',
    'oWYoctpppWWLLYYOopVvo...',
    'oLYOooWWLLYYOOopVVVvo...',
    'oLYWLLYYYOOoiippVVVo....',
    'oYYYYOOooiiiippVVVvo....',
    '.oooooippppppVVVVvo.....',
    '......oippppVVVVvo......',
    '.......ooiVVVVvoo.......',
    '.........oooooo.........',
    '........................',
    '........................',
  ]],
  // Grand Central. Headphones framing a pair of notes.
  ['F', 'P', 'V', [
    '........................',
    '.........oooooo.........',
    '......oooWWWWWWooo......',
    '.....oWWFFFKKKKPPPo.....',
    '....oWFFKKKkkkkkPPpo....',
    '...oWFKkooooooookPppo...',
    '..oWFKoo........oopppo..',
    '..oFKko.......ooo.okpo..',
    '.oWFko.....oooWYo..oppo.',
    '.oFKko..oooWLLYYo..oppo.',
    '.oKko...oWLLYYYYo...opo.',
    '.oKko...oLYYOOYYo...opo.',
    '.ooo....oYYoooYYo...ooo.',
    'oTCtoo..oYYo.oYYo.ooCcto',
    'oTCtCto.oYYo.oYYooCTCcto',
    'oTCtcto.oYYooWYYooCtctto',
    'oCCtcto.oYYoWLYYooCtctto',
    'oCCtctooWYYoLYYOooCtctto',
    'oCttcooWLYYooOOoooctccco',
    '.otccoWLLYYo.oo..oiccco.',
    '..oo.oLYYYOo.....oivoo..',
    '.....oYYOOo......ooo....',
    '......oooo..............',
    '........................',
  ]],
];

function sparkle(c, x, y, tone) {
  c.rect(x - 1, y, 3, 1, tone);
  c.rect(x, y - 1, 1, 3, tone);
  c.set(x, y, colours.W);
}

function badge([shine, enamel, shade, art]) {
  const c = new Canvas(32, 32);
  for (let x = 0; x < 32; x++) {
    const side = Math.min(x, 31 - x);
    if (side < 2) continue;
    const top = 5 + Math.max(0, 6 - side);
    const end = 30 - Math.floor((15 - side) * 0.62) - Math.max(0, 4 - side);
    const edge = side < 4 ? shine : enamel;
    c.rect(x, top, 1, end - top + 1, colours.o);
    c.rect(x, top + 1, 1, end - top - 1, colours[shade]);
    c.rect(x, top + 1, 1, end - top - 3, colours[edge]);
    if (side === 2) c.rect(x, top + 2, 1, 4, colours.W);
    if (side < 5) continue;
    c.rect(x, top + 3, 1, end - top - 6, colours.o);
    c.rect(x, top + 4, 1, end - top - 8, colours[shade]);
  }
  c.stamp(art, colours, 4, 1);
  sparkle(c, 3, 4, colours[shine]);
  sparkle(c, 28, 3, colours[enamel]);
  c.stamp(['...oo...', '..oLLo..', '.oWYYOo.', '..oOOo..', '...oo...'], colours, 12, 25);
  return c;
}

function crown() {
  const c = new Canvas(32, 32);
  c.stamp([
    '...............oo...............',
    '..............oLLo..............',
    '.............oWYYOo.............',
    '..............oOOo..............',
    '.......oo.....oYYo.....oo.......',
    '......oKKo...oWLLYo...oKKo......',
    '......oRRo...oLLYYo...oRRo......',
    '..oo...oYo..oWLYYYOo..oYo...oo..',
    '.oWYo..oLYooWLYYYYOYooLYo..oWYo.',
    '.oYOo..oWLYYYYYOOYYYYYLYo..oYOo.',
    '..oYYo.oYLrooOOOOOOoorLYo.oYYo..',
    '..oWLYoOrrroooWTTWooorrroLYYYo..',
    '...oLLYOOorooTCCCCtooroOOYYYo...',
    '...oLYYYYOooTCWWCCctooOYYYYOo...',
    '....oLLYYOooTTCCttccooYYYOOo....',
    '....oLYYYYOOoTtttcdoOYYYYOOo....',
    '.....oYYOOYOooccddooYOYYOOo.....',
    '.....oLYYYYOOYooooYYYYYYOOo.....',
    '......oWLLYYYYYOOYYYYYOOYo......',
    '......oLLLWWWWLLLLLYYYYYOo......',
    '.....oWLKKkYYoFRfoYYKKkYYOo.....',
    '.....oLYKkkYYoRfroYYKkkYYOo.....',
    '......oOOOOOOooooooOOOOOOo......',
    '.......ooovOOOOOOOOOOvooo.......',
    '..........ooLYYYYYOOoo..........',
    '.............oWLYYo.............',
    '...........oooWLYYooo...........',
    '..........oWWLLLYYYYoo..........',
    '.........oWYOOOOOOOOOOo.........',
    '.........oooooooooooooo.........',
  ], colours, 0, 1);
  sparkle(c, 4, 5, colours.C);
  sparkle(c, 26, 20, colours.Y);
  return c;
}

// One-tile street prop. The tile center projects to (32,64) in the 64×80 sprite.
function trophy(icon, [shine, enamel, shade]) {
  const stand = new Item([1, 1], 48);
  const c = stand.canvas;
  const slab = (width, z, h, left, right, top) => {
    const inset = (1 - width) / 2;
    c.box({ x: inset, y: inset, w: width, d: width, z, h, left, right, top });
  };
  // Two bands of glowing glass around the dark stone plinth.
  slab(0.75, 0, 3, '#40376d', '#251c49', '#7263b2');
  slab(0.75, 3, 2, colours[enamel], colours[shade], colours[shine]);
  slab(0.625, 5, 10, '#493878', '#271b56', '#8665bd');
  const plaque = (inset, height, paint) => {
    const span = [inset, 1 - inset];
    c.left(span, 0.8125, height, paint);
    c.right(0.8125, span, height, paint);
  };
  plaque(8 / 32, [7, 13], colours.o);
  plaque(9 / 32, [8, 12], colours.O);
  plaque(10 / 32, [9, 12], colours.Y);
  plaque(11 / 32, [10, 11], colours.L);
  slab(0.6875, 15, 2, colours[shine], colours[enamel], colours[shade]);
  slab(0.5, 17, 1, '#393071', '#201b49', '#271b56');
  stand.lathe(0.5, 0.5, 18, 21, () => 0.22, '#ffb32b', { top: colours.L });
  stand.lathe(0.5, 0.5, 21, 33, (t) => 0.065 + (t - 0.4) ** 2 * 0.43, '#ffb626');
  stand.lathe(0.5, 0.5, 25, 26, () => 0.095, colours[enamel], { top: colours[shine] });

  // Gilded wings flare out behind the enamel medallion.
  const wing = [
    'W.............',
    'LLY...........',
    'WLLYYOO.......',
    '.WLLOOOOYY....',
    '..YYOOOBBOOO..',
    '...OOOBBBOOOO.',
    '.WLLLOOOOOOYYO',
    '..LLYYOOBBOOOO',
    '....YYOOBOOOOY',
    '......OOBOOOYY',
    '....LLLYYOOOYY',
    '.....WLLYYOOYY',
    '.......YYYOOYY',
    '.........OOOYY',
    '............OO',
  ];
  const gold = { ...colours, B: '#b44920' };
  for (const flipX of [false, true]) c.stamp(wing, gold, flipX ? 45 : 5, 20, { flipX });
  stand.stand(...sheet(icon), 0.5, 0.5, 30);
  sparkle(c, 11, 13, colours[shine]);
  sparkle(c, 52, 13, colours[enamel]);
  return stand.finish();
}

export function districtSprites() {
  const files = new Map();
  const icons = crests.map((crest, i) => [String(i), badge(crest), crest]);
  icons.push(['crown', crown(), ['L', 'Y', 'O']]);
  for (const [id, icon, tones] of icons) {
    const thumb = new Canvas(64, 64);
    for (let y = 0; y < icon.height; y++) {
      for (let x = 0; x < icon.width; x++) {
        thumb.rect(2 * x, 2 * y, 2, 2, icon.get(x, y));
      }
    }
    files.set(`assets/districts/${id}.png`, encodePng(thumb.image()));
    files.set(`art-src/trophies/${id}.png`, encodePng(trophy(icon, tones).image()));
  }
  return files;
}

if (import.meta.main) {
  const root = resolve(import.meta.dir, '../..');
  for (const dir of ['assets/districts', 'art-src/trophies']) mkdirSync(resolve(root, dir), { recursive: true });
  for (const [name, png] of districtSprites()) writeFileSync(resolve(root, name), png);
}
