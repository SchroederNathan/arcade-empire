// One pixel emblem per theme. The menu, wall banners and welcome mat all use the same art.
import { Canvas, mix } from './canvas.mjs';
import { sheet } from './furnishings.mjs';
import { IsoCanvas } from './iso.mjs';

const designs = {
  retro: ['#ff934a', '#ce3150', '#40edc4', [
    '....ooooo.......',
    '...oWaaaao......',
    '...oWaabao......',
    '...oaaabbo......',
    '....obbbo.......',
    '.....oWo........',
    '.....oWo........',
    '.....oco..ooo...',
    '..oooooooobbbo..',
    '.ocWWcccccccco..',
    'oacccccccccccao.',
    'oaaaaaaaaaaaaao.',
    'obbbbbbbWoobbbo.',
    '.ooooooooooooo..',
  ]],
  neon: ['#38e8ff', '#2562fa', '#fe48d9', [
    '......ooaaaaao..',
    '.....oWaaaabo...',
    '..c..oWaaabo....',
    '.ccc.oWaaao..c..',
    '..c.oWaaao......',
    '...oWaaaaaaaao..',
    '...oaaaaaaabo...',
    '...ooooWaabo....',
    '......oWaao..c..',
    '...c.oWabo..ccc.',
    '.....oaao....c..',
    '....oabo........',
    '....obo.........',
    '....oo..........',
  ]],
  plush: ['#ff86b9', '#c93573', '#ffcf8e', [
    '..ooo......ooo..',
    '.oWaaoooo.oaaao.',
    'oWbaaWWaaaaabbao',
    'oabaaWaaaaaaabao',
    '.oaaaaaaaaaaaao.',
    '..oaaaaaaaaaao..',
    '..oaaoaaaaoaao..',
    '..oaaoaccaoaao..',
    '..oabaccoocbao..',
    '..oaacccocccao..',
    '..obaaaccaaabo..',
    '...obbaaaabbo...',
    '....oobbbboo....',
    '......oooo......',
  ]],
  sports: ['#7eff82', '#209269', '#ff9140', [
    '.....oooooo.....',
    '...ooaaocccoo...',
    '..oWoaaocccboo..',
    '.oWWaoaoccboco..',
    '.oaaaobocbocco..',
    'oaaaaaoboococcco',
    'oooooooooooooooo',
    'oaaaaaoaobocccco',
    'oaaaaoaaocboccco',
    '.oaaoaaaoccboco.',
    '.obaoaabocccbo..',
    '..oobaaboccboo..',
    '...oobbbobboo...',
    '.....oooooo.....',
  ]],
  rhythm: ['#bd88ff', '#7537df', '#ff62c9', [
    '...........oooo.',
    '.......ooooWWao.',
    '....oooaWWaaaao.',
    '....oWWaaaabbbo.',
    '....oaabbbooobo.',
    '....oaboooo.oao.',
    '....oao.....oao.',
    '....oao...oooao.',
    '....oao..oWccco.',
    '..oooao.oWcccco.',
    '.oWaabo.occbbo..',
    'oWaaaao..oooo...',
    'oaabbo..........',
    '.oooo...........',
  ]],
  luxury: ['#ffdc62', '#e18b22', '#ff7547', [
    '..W..........W..',
    '.WWWooooooooWWW.',
    '..WooaWaaWaooW..',
    '..oaoWaaaWaobo..',
    '.oaaWaaaaaaabbo.',
    'oWWWWWWWWWWWaaao',
    '.oaaWaaaaWaabbo.',
    '..oabaaaababbo..',
    '...obbaaaabbo...',
    '....obbaabco....',
    '.....obabco.....',
    '......obco......',
    '.......oo.......',
    '................',
  ]],
};

export const themeIds = Object.keys(designs);

export function emblem(id) {
  const [a, b, c, rows] = designs[id];
  const icon = new Canvas(16, 14);
  icon.stamp(rows, { o: '#17102b', a, b, c, W: '#fffbec' }, 0, 0);
  return icon;
}

export function generateThemes(write) {
  for (const id of themeIds) {
    const [accent, shade, trim] = designs[id];
    const panel = new Canvas(22, 22);
    panel.rect(0, 0, 22, 22, '#150d29');
    panel.rect(1, 1, 20, 20, shade);
    panel.rect(1, 1, 19, 19, accent);
    panel.rect(2, 2, 18, 18, mix('#150d29', shade, 0.32));
    panel.rect(1, 1, 7, 1, '#fffbec');
    for (const x of [2, 17]) {
      panel.rect(x, 2, 3, 1, trim);
      panel.rect(x, 19, 3, 1, trim);
    }
    panel.stamp(...sheet(emblem(id)), 3, 4);
    const [bitmap, palette] = sheet(panel);
    const north = new IsoCanvas([1, 1], 80);
    const west = new IsoCanvas([1, 1], 80);
    north.stampLeft(bitmap, palette, [5 / 32, 27 / 32], 0.11, [48, 74]);
    west.stampRight(bitmap, palette, 0.11, [5 / 32, 27 / 32], [48, 74]);
    const rug = new IsoCanvas([1, 1], 0);
    rug.stampTop(bitmap, palette, [0.04, 0.04, 0.96, 0.96], 0);
    write(`themes/${id}/banner_n`, north);
    write(`themes/${id}/banner_w`, west);
    write(`themes/${id}/rug`, rug);
  }
}
