#!/usr/bin/env bun
// Generates crisp pixel-art UI icons (assets/ui/*.png) and item/floor/wall thumbnails
// (assets/thumbs/*.png) from items.json and art-src/. Pass --check to verify disk matches.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { Canvas } from './canvas.mjs';
import { decodePng, encodePng } from './png.mjs';
import { emblem, themeIds } from './themes.mjs';

const ROOT = resolve(import.meta.dir, '../..');
const UI_SIZE = 48;
const THUMB_SIZE = 64;

const PALETTE = {
  o: '#140d24',
  W: '#f8f5ff',
  S: '#cfc4ea',
  M: '#8f80b8',
  D: '#4a3a70',
  Y: '#ffd23f',
  L: '#fff3a8',
  O: '#d98a16',
  G: '#6bff95',
  g: '#2a9d5c',
  C: '#52e5ff',
  c: '#1d7fa8',
  P: '#b07aff',
  p: '#6d2ee6',
  R: '#ff5c7c',
  r: '#b82242',
  K: '#ff4fd8',
  k: '#b81d98',
  B: '#c98b52',
  b: '#7a4b24',
  A: '#ffc083',
  a: '#ef8050',
  H: '#843948',
  h: '#44214a',
  F: '#ff989e',
  f: '#ee3065',
  V: '#6352bb',
  v: '#394684',
  U: '#9ec4ff',
  u: '#628ae7',
  T: '#a8ffff',
  t: '#0daed7',
  E: '#caff95',
  e: '#0bda93',
  j: '#138375',
  d: '#0f4b64',
  I: '#bca7ff',
  i: '#8b76ea',
};

const ICONS = {
  coin: [
    '................',
    '....oooooooo....',
    '..ooYYYYYYYYoo..',
    '.oYYLLLLLLLLYYo.',
    '.oYLooYYYYooLYo.',
    'oYLoYYLLLLYYoLYo',
    'oYLoYLWWWWLYoLYo',
    'oYLoYLWYYWLYoLYo',
    'oYLoYLWYYWLYoLYo',
    'oYLoYLWYYWLYoLYo',
    'oYLoYYOOOOYYoLYo',
    '.oYLooOOOOooLYo.',
    '.oYYOOOOOOOOYYo.',
    '..ooOOOOOOOOoo..',
    '....oooooooo....',
    '................',
  ],
  star: [
    '.......oo.......',
    '......oLLo......',
    '......oYYo......',
    '.....oYLLYo.....',
    '....oYYLLYYo....',
    '.oooYYYLLYYYooo.',
    'oLLLLYYYYYYLLYYo',
    '.oYYYYYYYYYYYYo.',
    '..ooYYYYYYYYoo..',
    '...oYYYYYYYYo...',
    '...oYYYOOYYYo...',
    '..oYYYOooOYYYo..',
    '..oYYOo..oOYYo..',
    '..oYOo....oOYo..',
    '..ooo......ooo..',
    '................',
  ],
  guest: [
    '................',
    '.....oooooo.....',
    '....oCCCCCCo....',
    '...oCCWWWWCCo...',
    '...oCWWCCWWCo...',
    '...oCCCCCCCCo...',
    '....oCCccCCo....',
    '.....oooooo.....',
    '...ooCCCCCCoo...',
    '..oCCWWWWWWCCo..',
    '.oCCWWWWWWWWCCo.',
    '.oCCccccccccCCo.',
    '.oCccccccccccCo.',
    '.oCccccccccccCo.',
    '..oooooooooooo..',
    '................',
  ],
  heart: [
    '................',
    '..oooo....oooo..',
    '.oRRRRo..oRRRRo.',
    'oRRWWRRooRRRRRRo',
    'oRWWWRRRRRRRRRRo',
    'oRWWRRRRRRRRRRRo',
    'oRRRRRRRRRRRRRRo',
    'oRRRRRRRRRRRRrRo',
    '.oRRRRRRRRRRrRo.',
    '..oRRRRRRRRrrRo.',
    '...oRRRRRRrrrRo.',
    '....oRRRRrrrRo..',
    '.....oRRrrrRo...',
    '......oRrrRo....',
    '.......oooo.....',
    '................',
  ],
  trophy: [
    '................',
    '..oooooooooooo..',
    '.oYLLLLLLLLLLYo.',
    'oYoYYYYYYYYYYoYo',
    'oYoYLWYYYYYYYoYo',
    'oYoYLWYYYYYYOoYo',
    '.ooYYYYYYYYOOoo.',
    '..oYYYYYYYYOOo..',
    '...ooYYYYOOoo...',
    '.....oYYOOo.....',
    '.....oYYOOo.....',
    '....oYYYYOOo....',
    '...oBBBBBBBBo...',
    '..oBBbbbbbbBBo..',
    '..oooooooooooo..',
    '................',
  ],
  nav_build: [
    '........................',
    '........oooooo..........',
    '.......oWWWWWWoo........',
    '......oWTTTTTTWWo...Y...',
    '.....oWUSSSSTTTTWo.YLY..',
    '.....oUuvvvUSSTTTWo.Y...',
    '......oo..oWUSSTTUo.....',
    '..........oWUSSTUoooo...',
    '...T......oUSSTUuoWWTo..',
    '..TWT....oWuUSUUuWTSUUo.',
    '...T....oWWSuUuuWTSUUuo.',
    '.......oWUSUuvvuTSUUuvo.',
    '......oLYUSuvooUSUUuvo..',
    '.....oLYYaUvo..ouuuvo...',
    '....oLYYaaHo....ovvo....',
    '...oLYYaaHo......oo.....',
    '..oLYYaaHo..............',
    '..oWUYaaHo..............',
    '.oLYUUYHo...............',
    '.oYYYuvo................',
    'oYaaHHo.................',
    'oaaHHo..................',
    '.oHHo...................',
    '..oo....................',
  ],
  nav_shop: [
    '........................',
    '...oooooooooooooooooo...',
    '..oFLWWWWWWWWWWWWWWLFo..',
    '..oRfffLLLRRRRLLLfffRo..',
    '..oRfffLLLRRRRLLLfffRo..',
    '.oRffrWWWWRfffWWWWRffro.',
    '.oRffrWWWWRfffWWWWRffro.',
    'oFFFFFWWWWFFFFWWWWFFFFFo',
    'oRfffRWWWWRfffWWWWRfffRo',
    'orfffrSSSSrffrSSSSrfffro',
    '.orrroooooorroooooorrro.',
    '..ohoHHHHoHHHHoHHHHoho..',
    '..oYoTTTTTTTToooooooYo..',
    '..oYoTTWWTTTCoTTTCCoYo..',
    '..oYoTWWTTCCtoTCCttoYo..',
    '..oYoWWTTCCttoCCttcoYo..',
    '..oYoCTCCtttcocttccoYo..',
    '..oYoCCCCccccoLYcccoYo..',
    '..oYooooooooooYOdddoYo..',
    '..oLLLLLLLLLLodddddoYo..',
    '..oAYYYYYYYYYodddddoAo..',
    '.oSSSSSSSSSSSSSSSSSSSSo.',
    '.oooooooooooooooooooooo.',
    '........................',
  ],
  nav_upgrades: [
    '...........oo...........',
    '..........oEEo..........',
    '.........oEWWEo.........',
    '........oEWTGGEo....Y...',
    '.......oEWTGGGGEo..YLY..',
    '...T..oEWTGGGGGGEo..Y...',
    '..TWToEWTGGGGGGeGEo.....',
    '...ToEWTGGGGGGeeeGEo....',
    '...oEWTGGGGGGeeeeeGEo...',
    '..oEWTGGGGGGeeeeeeeGEo..',
    '.oEWTGGGGGGeeeeeeeeeGeo.',
    '.oGGGGGGGGeeeeeeeeeeeeo.',
    '.ojjjjjTGeeeeeeejjjjjjo.',
    '..oooooTGeeeeeejoooooo..',
    '......oTGeeeeeejo.......',
    '......oTGeeeeeejo.......',
    '...Y..oTGeeeeejjo.......',
    '..YLY.oTGeeeejjjo.......',
    '...Y..oeeeejjjjjo...T...',
    '......ojjjjjjjjjo..TWT..',
    '.......ooooooooo....T...',
    '.......oGGGGGeeo........',
    '.......oeeeeejjo........',
    '........oooooo..........',
  ],
  nav_staff: [
    '........oooooooo........',
    '......ooWTTTTTTCoo......',
    '.....oWTTCCCCCCCCCoo....',
    '....oWTTCCCCCYYCCCcto...',
    '...oWTTCCCCYYYYYYCctto..',
    '...oWTCCCCCcYYYYCCctto..',
    '...oTCCCCCCCYOYOCCttco..',
    '...oCtttttoooooooooooo..',
    '...octttooTWWWWWWWWTTTo.',
    '...odoooCCCCCCCCCCttto..',
    '...ohHHHooooooooooooo...',
    '...ohHHaaaaaaAAaaaaho...',
    '..oohHhAAAoooAAoooAHo...',
    '.oAahHhAAAAAAAAAAAAhAo..',
    '.oAahhAAAAWoAAAAWoAAao..',
    '.oAahhAAAAooAAAAooAAao..',
    '..oAAhAAFFooAAAAooFFo...',
    '...oohAAFAAAAAAAAAFao...',
    '....ohAAAAAoooooAAAao...',
    '.....oAAAAAAfRfAAAao....',
    '......ooaaaaaaaHHoo.....',
    '.....oCTooooooooTCCo....',
    '....oTCtTTCYCCCTTttco...',
    '....ooooooooooooooooo...',
  ],
  nav_manage: [
    '.........oooooo.........',
    '........oWWWWWWo........',
    '....oo..oWSSSSIo..oo....',
    '...oWWoooWSSSSIoooWWo...',
    '..oWSSWWWWWWWWWWWWSSIo..',
    '.oWSSSSISSSSSSSSISSSIIo.',
    '.oISSSIISooooooISIISIio.',
    '..oiSIIooYYYYYYooIIIio..',
    '..oIISIoYLWWWWLYoIISIo..',
    '.ooWSSoYLWYYYYYYOoIIIoo.',
    'oWSSIIoLWYYOOYYYOoIISSIo',
    'oWSSIIoLYYOooOYYOoIISSIo',
    'oISSIIoLYYOooOYYOoIISSIo',
    'oIIIiioYYYYOOYYYOoIiiiIo',
    '.oViiiioOYYYYYOOoiiivvo.',
    '..oViiiioOOOOOOoiiiivo..',
    '..oViiiIiooooooiiIiivo..',
    '.oWWiIiiIIIIIIIIiIiiIio.',
    '.oIISIiiiiiiiiiiiiISIio.',
    '..oiiiivviiiiiivviiiVo..',
    '...oVvoooiiiiiiooovVo...',
    '....oo..oViiiiVo..oo....',
    '........oVVVVVVo........',
    '.........oooooo.........',
  ],
  tool_land: [
    '................',
    '..........oo....',
    '.........oCCo...',
    '.......ooCWWCoo.',
    '......oCCWWWWCCo',
    '.......ooCWWCoo.',
    '....ooGGGooCo...',
    '..ooGGgGGgGoo...',
    '.oGGGgGGGGgGGGo.',
    'oGGgGGGGGGGGgGGo',
    '.oGGgGGGGGGgGGo.',
    '..ooGGgGGgGGoo..',
    '....ooGGGGoo....',
    '......oooo......',
    '................',
    '................',
  ],
  tool_floor: [
    '................',
    '................',
    '.......oo.......',
    '.....ooPPoo.....',
    '...ooPPppPPoo...',
    '.ooPPppYYppPPoo.',
    'oPPppYYYYYYppPPo',
    'oppYYYYYYYYYYppo',
    'oPPppYYYYYYppPPo',
    '.ooPPppYYppPPoo.',
    '...ooPPppPPoo...',
    '.....ooPPoo.....',
    '.......oo.......',
    '................',
    '................',
    '................',
  ],
  tool_erase: [
    '................',
    '........oooo....',
    '.......oRRRRo...',
    '......oRRWWRRo..',
    '.....oRRWWRRRRo.',
    '....oRRRRRRRRRo.',
    '...oRRRRRRRRro..',
    '..oWWWWWRRRro...',
    '.oWWSSSSWRro....',
    '.oWSSSSSSro.....',
    '..oSSSSSro......',
    '...oSSSro.......',
    '....oooo........',
    '..oooooooooooo..',
    '................',
    '................',
  ],
  tool_wall: [
    '................',
    '................',
    '.oooooooooooooo.',
    'oPPPPoPPPPoPPPPo',
    'oPppPoPppPoPppPo',
    'oooooooooooooooo',
    'oPPoPPPPoPPPPoPo',
    'opPoPppPoPppPopo',
    'oooooooooooooooo',
    'oPPPPoPPPPoPPPPo',
    'oPppPoPppPoPppPo',
    'oooooooooooooooo',
    'oYYYYYYYYYYYYYYo',
    '.oooooooooooooo.',
    '................',
    '................',
  ],
  tool_door: [
    '................',
    '....oooooooo....',
    '...oBBBBBBBBo...',
    '..oBbbbbbbbbBo..',
    '..oBbCCCCCCbBo..',
    '..oBbCWWCCCbBo..',
    '..oBbCWCCCCbBo..',
    '..oBbCCCCCCbBo..',
    '..oBbCCCCYYbBo..',
    '..oBbCCCCYYbBo..',
    '..oBbCCCCCCbBo..',
    '..oBbCccccCbBo..',
    '..oBbCccccCbBo..',
    '.ooBbbbbbbbbBoo.',
    '.oooooooooooooo.',
    '................',
  ],
  act_rotate: [
    '................',
    '.....oooooo.....',
    '...ooCCCCCCoo...',
    '..oCCWWWWWWCCo..',
    '.oCCWooooooWCCo.',
    '.oCCo.....oWCCWo',
    '.oCCo......oCCWo',
    '.oCCo......oooo.',
    '.oCCo...........',
    '.oCCo......oo...',
    '..oCCoo..ooCCo..',
    '...ooCCCCCCWWo..',
    '.....ooooooo....',
    '................',
    '................',
    '................',
  ],
  act_move: [
    '.......oo.......',
    '......oWWo......',
    '.....oWWWWo.....',
    '....ooWCCWoo....',
    '......oCCo......',
    '...oo.oCCo.oo...',
    '..oWWooCCooWWo..',
    '.oWWCCCCCCCCWWo.',
    '..oWWooCCooWWo..',
    '...oo.oCCo.oo...',
    '......oCCo......',
    '....ooWCCWoo....',
    '.....oWWWWo.....',
    '......oWWo......',
    '.......oo.......',
    '................',
  ],
  act_repair: [
    '................',
    '........ooo.....',
    '.......oWWWo.oo.',
    '......oWWSSooWWo',
    '......oWWoooWWWo',
    '......oWWooSWWWo',
    '......oWWWWSSWo.',
    '.....oWWWWSSoo..',
    '....oWWSSSoo....',
    '...oWWSSSo......',
    '..oWWSSSo.......',
    '.oWWSSSo........',
    '.oWSSSo.........',
    '.oWSSo..........',
    '..ooo...........',
    '................',
  ],
  act_sell: [
    '................',
    '.......oo.......',
    '....oooYYooo....',
    '...oYYYYYYYYo...',
    '..oYYLooooLYYo..',
    '..oYYo....ooo...',
    '..oYYLoooo......',
    '...oYYYYYYYoo...',
    '....ooooYYYYYo..',
    '........ooYYYo..',
    '..ooo.....oYYo..',
    '..oYYLooooLYYo..',
    '...oYYYYYYYYo...',
    '....oooYYooo....',
    '.......oo.......',
    '................',
  ],
  act_undo: [
    '................',
    '.....oo.........',
    '....oWWo........',
    '...oWWWoooo.....',
    '..oWWCCCCCCoo...',
    '.oWWCCCCCCCCCo..',
    '..oWWoo..ooCCCo.',
    '...oWWo....oCCo.',
    '....oo......oCo.',
    '............oCo.',
    '...........oCCo.',
    '....oooooooCCo..',
    '....oCCCCCCCoo..',
    '.....ooooooo....',
    '................',
    '................',
  ],
  act_check: [
    '................',
    '................',
    '.............oo.',
    '............oGGo',
    '...........oGGGo',
    '..........oGGGgo',
    '..oo.....oGGGgo.',
    '.oGGo...oGGGgo..',
    'oGGGGo.oGGGgo...',
    '.oGGGGGGGGgo....',
    '..oGGGGGGgo.....',
    '...oGGGGgo......',
    '....oGGgo.......',
    '.....ooo........',
    '................',
    '................',
  ],
  act_close: [
    '................',
    '................',
    '..oo........oo..',
    '.oWWo......oWWo.',
    '.oWWWo....oWWWo.',
    '..oWWWo..oWWWo..',
    '...oWWWooWWWo...',
    '....oWWWWWWo....',
    '....oWWSSWWo....',
    '...oWWWooWWWo...',
    '..oWWWo..oWWWo..',
    '.oWWWo....oWWWo.',
    '.oWWo......oWWo.',
    '..oo........oo..',
    '................',
    '................',
  ],
  act_sound_on: [
    '................',
    '......oo........',
    '.....oWWo...oo..',
    '....oWWWo..oCCo.',
    '..ooWWWWo...oCo.',
    '.oWWWWWWo.oo.oCo',
    '.oWWSSSSo.oCo.o.',
    '.oWWSSSSo..oCoo.',
    '.oWWSSSSo..oCoo.',
    '.oWWSSSSo.oCo.o.',
    '.oWWWWWWo.oo.oCo',
    '..ooWWWWo...oCo.',
    '....oWWWo..oCCo.',
    '.....oWWo...oo..',
    '......oo........',
    '................',
  ],
  act_sound_off: [
    '................',
    '......oo........',
    '.....oWWo.......',
    '....oWWWo.......',
    '..ooWWWWo.oo..oo',
    '.oWWMMMMo.oRooRo',
    '.oWMMMMMo..oRRo.',
    '.oWMMMMMo..oRRo.',
    '.oWMMMMMo.oRooRo',
    '.oWWMMMMo.oo..oo',
    '..ooWWWWo.......',
    '....oWWWo.......',
    '.....oWWo.......',
    '......oo........',
    '................',
    '................',
  ],
  act_zoom_in: [
    '................',
    '....oooooo......',
    '..ooWWWWWWoo....',
    '.oWWCCCCCCWWo...',
    '.oWCCoWWoCCWo...',
    '.oWCCoWWoCCWo...',
    '.oWCoWWWWoCWo...',
    '.oWCCoWWoCCWo...',
    '.oWCCoWWoCCWo...',
    '.oWWCCCCCCWWo...',
    '..ooWWWWWWWoo...',
    '....oooooooWWo..',
    '..........oWWWo.',
    '...........oWWo.',
    '............oo..',
    '................',
  ],
  act_zoom_out: [
    '................',
    '....oooooo......',
    '..ooWWWWWWoo....',
    '.oWWCCCCCCWWo...',
    '.oWCCCCCCCCWo...',
    '.oWCCCCCCCCWo...',
    '.oWCoWWWWoCWo...',
    '.oWCCCCCCCCWo...',
    '.oWCCCCCCCCWo...',
    '.oWWCCCCCCWWo...',
    '..ooWWWWWWWoo...',
    '....oooooooWWo..',
    '..........oWWWo.',
    '...........oWWo.',
    '............oo..',
    '................',
  ],
  act_center: [
    '................',
    '.......oo.......',
    '......oWWo......',
    '....ooWCCWoo....',
    '...oCCoWWoCCo...',
    '..oCCo....oCCo..',
    '.oWWo..oo..oWWo.',
    '.oWCo.oYYo.oCWo.',
    '.oWCo.oYYo.oCWo.',
    '.oWWo..oo..oWWo.',
    '..oCCo....oCCo..',
    '...oCCoWWoCCo...',
    '....ooWCCWoo....',
    '......oWWo......',
    '.......oo.......',
    '................',
  ],
  lock: [
    '................',
    '.....oooooo.....',
    '....oSSSSSSo....',
    '...oSSooooSSo...',
    '...oSo....oSo...',
    '...oSo....oSo...',
    '..ooSoooooSoo...',
    '.oYYYYYYYYYYYYo.',
    '.oYLLLLLLLLLLYo.',
    '.oYYYYYooYYYYYo.',
    '.oYYYYoOOoYYYYo.',
    '.oYYYYYooYYYYYo.',
    '.oYYYYoOOoYYYYo.',
    '.oYYOOOOOOOOYYo.',
    '..oooooooooooo..',
    '................',
  ],
  ticket: [
    '................',
    '................',
    '.oooooooooooooo.',
    'oRRRRRRRRRRRRRRo',
    'oRYYYYYYYYYYYYRo',
    '.oYRRRRLLRRRRYo.',
    '.oYRRRLWWLRRRYo.',
    '.oYRRRLWWLRRRYo.',
    '.oYRRRRLLRRRRYo.',
    'oRYYYYYYYYYYYYRo',
    'oRrrrrrrrrrrrrRo',
    '.oooooooooooooo.',
    '................',
    '................',
    '................',
    '................',
  ],
  bolt: [
    '................',
    '.........oooo...',
    '........oYYYo...',
    '.......oYLYo....',
    '......oYLYo.....',
    '.....oYLYooooo..',
    '....oYLLYYYYYo..',
    '....oooooYLYo...',
    '........oYLYo...',
    '.......oYLYo....',
    '......oYLYo.....',
    '.....oYOYo......',
    '.....oOOo.......',
    '.....ooo........',
    '................',
    '................',
  ],
  sparkle: [
    '................',
    '.......oo.......',
    '......oWWo......',
    '......oWLo......',
    '.....oWWLLo.....',
    '.ooooWWWLLLoooo.',
    'oWWWWWWWLLLLLLLo',
    '.ooooWWLLLLoooo.',
    '.....oWLLLo.....',
    '......oLLo..oo..',
    '......oLLo.oCCo.',
    '.......oo.oCWCCo',
    '...........oCCo.',
    '............oo..',
    '................',
    '................',
  ],
  arrow_up: [
    '................',
    '.......oo.......',
    '......oGGo......',
    '.....oGGGGo.....',
    '....oGGGGGGo....',
    '...oGGGGGGGGo...',
    '..oGGGGGGGGGGo..',
    '..ooooGGGGoooo..',
    '.....oGGGGo.....',
    '.....oGGGGo.....',
    '.....oGGgGo.....',
    '.....oGGgGo.....',
    '.....oGggGo.....',
    '.....oggggo.....',
    '.....oooooo.....',
    '................',
  ],
  wrench_broken: [
    '................',
    '........ooo.....',
    '.......oWWWo.oo.',
    '......oWWSSooWWo',
    '......oWWoooWWWo',
    '......oWWooSWWWo',
    '......oWWWWSSWo.',
    '.....oWWWWSSoo..',
    '....oWWSSSoo....',
    '...oWWSSSooooo..',
    '..oWWSSSooRRRRo.',
    '.oWWSSSooRRWWRRo',
    '.oWSSSo.oRRWWRRo',
    '.oWSSo..oRRRRRRo',
    '..ooo...oRRWWRRo',
    '.........oooooo.',
  ],
  combo_link: [
    '................',
    '................',
    '................',
    '.oooooooo.......',
    'oCCCCCCCCo......',
    'oCoooooCCooooo..',
    'oCo...oCCYYYYYo.',
    'oCo...oCCooooYYo',
    'oCCCCCCCCo..oYYo',
    '.ooooooYYo..oYYo',
    '......oYYooooYYo',
    '......oYYYYYYYYo',
    '.......oooooooo.',
    '................',
    '................',
    '................',
  ],
  crown: [
    '................',
    '................',
    '..oo...oo...oo..',
    '.oRRo.oCCo.oRRo.',
    '.oYYo.oYYo.oYYo.',
    '.oYYYoYYYYoYYYo.',
    '.oYLYYYLLYYYLYo.',
    '.oYLLLLLLLLLLYo.',
    '.oYYYYYYYYYYYYo.',
    '.oYYRYYCCYYRYYo.',
    '.oOOOOOOOOOOOOo.',
    '..oooooooooooo..',
    '................',
    '................',
    '................',
    '................',
  ],
  joystick: [
    '.....oooooo.....',
    '....oKKWWKKo....',
    '...oKKWWKKKKo...',
    '...oKKKKKKKKo...',
    '...oKKKKKKkko...',
    '....oKKkkkko....',
    '.....ooSWoo.....',
    '......oSWo......',
    '......oSMo......',
    '..oooooDDooooo..',
    '.oCWWCoDDoCCCCo.',
    'oCWCCCCCCCCCCCCo',
    'oCCcccccccccccCo',
    'oCccccccccccccCo',
    '.oooooooooooooo.',
    '................',
  ],
  confetti_pop: [
    '........oo...oo.',
    '....oo.oCCo.oGGo',
    '...oKKo.oo...oo.',
    '....oo...oo..oo.',
    '........oLLooKKo',
    '...ooo...oo..oo.',
    '..oYLLo...oCCo..',
    '..oYLYLo...oo...',
    '..oYYLYLo..oo...',
    '.oYYOYYLYo.oGGo.',
    '.oYOOYYOYYo.oo..',
    '.oYOOYOOYYo.....',
    '.oYOOOOOOo......',
    '.oOOOOooo.......',
    '..oooo..........',
    '................',
  ],
  play_arrow: [
    '................',
    '...ooo..........',
    '...oDDoo........',
    '...oDDDDoo......',
    '...oDDoooooo....',
    '...oDDoooooooo..',
    '...oDDooooooooo.',
    '...oDDoooooooooo',
    '...oDDoooooooooo',
    '...oDDooooooooo.',
    '...ooooooooooo..',
    '...ooooooooo....',
    '...ooooooo......',
    '...ooooo........',
    '...ooo..........',
    '................',
  ],
};

function renderIcon(rows) {
  // The larger navigation illustrations use a finer grid at the same export size.
  const grid = rows.length;
  if ((grid !== 16 && grid !== 24) || rows.some((r) => r.length !== grid)) {
    throw new Error('icon grid must be 16x16 or 24x24');
  }
  const scale = UI_SIZE / grid;
  const canvas = new Canvas(UI_SIZE, UI_SIZE);
  for (let y = 0; y < grid; y++) {
    for (let x = 0; x < grid; x++) {
      const ch = rows[y][x];
      if (ch === '.') continue;
      const colour = PALETTE[ch];
      if (!colour) throw new Error(`unknown icon palette key ${ch}`);
      canvas.rect(x * scale, y * scale, scale, scale, colour);
    }
  }
  return canvas.image();
}

function opaqueBounds(image) {
  let minX = image.width, minY = image.height, maxX = -1, maxY = -1;
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      if (image.pixels[(y * image.width + x) * 4 + 3] > 0) {
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
    }
  }
  if (maxX < minX) return { x: 0, y: 0, w: image.width, h: image.height };
  return { x: minX, y: minY, w: maxX - minX + 1, h: maxY - minY + 1 };
}

function composite(a, b) {
  const out = new Canvas(a.width, a.height);
  out.pixels.set(a.pixels);
  for (let y = 0; y < b.height; y++) {
    for (let x = 0; x < b.width; x++) {
      const at = (y * b.width + x) * 4;
      out.blend(x, y, [...b.pixels.subarray(at, at + 4)]);
    }
  }
  return out.image();
}

function fitThumbnail(image, size = THUMB_SIZE, pad = 4) {
  const box = opaqueBounds(image);
  const maxSpan = size - pad * 2;
  const scale = Math.min(maxSpan / box.w, maxSpan / box.h);
  const dstW = Math.max(1, Math.round(box.w * scale));
  const dstH = Math.max(1, Math.round(box.h * scale));
  const offX = Math.floor((size - dstW) / 2);
  const offY = Math.floor((size - dstH) / 2);
  const out = new Uint8Array(size * size * 4);
  for (let dy = 0; dy < dstH; dy++) {
    const sy = box.y + Math.min(box.h - 1, Math.floor((dy * box.h) / dstH));
    for (let dx = 0; dx < dstW; dx++) {
      const sx = box.x + Math.min(box.w - 1, Math.floor((dx * box.w) / dstW));
      const si = (sy * image.width + sx) * 4;
      const di = ((offY + dy) * size + (offX + dx)) * 4;
      out[di] = image.pixels[si];
      out[di + 1] = image.pixels[si + 1];
      out[di + 2] = image.pixels[si + 2];
      out[di + 3] = image.pixels[si + 3];
    }
  }
  return { width: size, height: size, pixels: out };
}

export function buildAll(root = ROOT) {
  const catalog = JSON.parse(readFileSync(resolve(root, 'items.json'), 'utf8'));
  const files = new Map();

  for (const [name, rows] of Object.entries(ICONS)) {
    files.set(`assets/ui/${name}.png`, encodePng(renderIcon(rows)));
  }

  for (const id of themeIds) {
    files.set(`assets/thumbs/theme_${id}.png`, encodePng(fitThumbnail(emblem(id).image())));
  }

  for (const item of catalog.items) {
    const lit = resolve(root, 'art-src', `${item.sprite}/active.0.0.png`);
    const src = decodePng(readFileSync(existsSync(lit) ? lit : resolve(root, 'art-src', `${item.sprite}/idle.0.0.png`)));
    files.set(`assets/thumbs/${item.id}.png`, encodePng(fitThumbnail(src)));
  }

  const { perks } = JSON.parse(readFileSync(resolve(root, 'perks.json'), 'utf8'));
  for (const { id, kind } of perks) {
    if (kind !== 'staff') continue;
    const src = decodePng(readFileSync(resolve(root, 'art-src/people', id, 'idle.0.0.png')));
    files.set(`assets/thumbs/staff_${id}.png`, encodePng(fitThumbnail(src)));
  }

  for (const floor of catalog.floors) {
    const src = decodePng(readFileSync(resolve(root, 'art-src', `${floor.sprite}.png`)));
    files.set(`assets/thumbs/floor_${floor.id}.png`, encodePng(fitThumbnail(src)));
  }

  for (const wall of catalog.walls) {
    const backW = decodePng(readFileSync(resolve(root, 'art-src', `${wall.sprite}/back_w.png`)));
    const backN = decodePng(readFileSync(resolve(root, 'art-src', `${wall.sprite}/back_n.png`)));
    files.set(`assets/thumbs/wall_${wall.id}.png`, encodePng(fitThumbnail(composite(backW, backN))));
  }

  return files;
}

function listExisting(dir, prefix) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith('.png'))
    .map((f) => `${prefix}/${f}`);
}

export function checkAll(root = ROOT) {
  const expected = buildAll(root);
  const existing = new Set([
    ...listExisting(resolve(root, 'assets/ui'), 'assets/ui'),
    ...listExisting(resolve(root, 'assets/thumbs'), 'assets/thumbs'),
  ]);
  const mismatches = [];
  for (const [rel, bytes] of expected) {
    const full = resolve(root, rel);
    if (!existsSync(full) || !Buffer.from(readFileSync(full)).equals(bytes)) {
      mismatches.push(rel);
    }
    existing.delete(rel);
  }
  for (const extra of existing) mismatches.push(`extra:${extra}`);
  return mismatches;
}

if (import.meta.main) {
  const check = process.argv.includes('--check');
  if (check) {
    const mismatches = checkAll();
    if (mismatches.length > 0) {
      console.error(`ui-icons: out of date (${mismatches.join(', ')}); run bun tools/sprites/ui-icons.mjs`);
      process.exit(1);
    }
    console.log('ui-icons: up to date');
  } else {
    const files = buildAll();
    rmSync(resolve(ROOT, 'assets/ui'), { recursive: true, force: true });
    rmSync(resolve(ROOT, 'assets/thumbs'), { recursive: true, force: true });
    for (const [rel, bytes] of files) {
      const full = resolve(ROOT, rel);
      mkdirSync(dirname(full), { recursive: true });
      writeFileSync(full, bytes);
    }
    console.log(`ui-icons: wrote ${files.size} pixel icons and thumbnails`);
  }
}
