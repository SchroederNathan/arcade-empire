// Late-game single-tile cabinets. All input is in machine-local coordinates.
import { hash2, mix, withAlpha } from './canvas.mjs';
import { Grid, CHROME, CLAW_OPEN, CLAW_SHUT, JOYSTICK, TROLLEY, WHEEL, highwayScreen, textWidth } from './bitmaps.mjs';

const ink = '#110b23', ivory = '#fff6d3', sun = '#ffd33b', sky = '#46edff', mint = '#75ffb6', hot = '#ff538b';
const night = '#231a48', ice = '#a6fcff', metal = '#8594b4', pearl = '#faeaff';
const shadow = (base) => mix(base, ink, 0.52);
const gloss = (base) => mix(base, '#ffffff', 0.6);

// A back panel, a deep coin door and underlighting tie the different bodies together.
function chassis(rig, body, trim, h = 21, d = 24) {
  rig.addBox({ x: 5, y: 5, w: 22, d: d - 2, h: 3, colour: night }, ({ walls }) => {
    for (const wall of walls) wall.fill(1, 1, wall.uSize - 1, 2, trim);
  });
  rig.addBox({ x: 4, y: 4, w: 24, d, z: 3, h: h - 3, colour: body }, ({ front, back, left, right, walls }) => {
    for (const wall of walls) {
      wall.fill(0, 0, wall.uSize, 2, wall.t(trim));
      wall.fill(0, h - 6, wall.uSize, h - 3, wall.t(shadow(body)));
    }
    for (const wall of [left, right]) {
      for (const shift of [0, 5]) {
        wall.poly([[2 + shift, h - 6], [5 + shift, h - 6], [d - 8 + shift, 2], [d - 11 + shift, 2]],
          wall.t(shift ? trim : gloss(body)));
      }
    }
    const bottom = h - 5;
    front.fill(5, 3, 19, bottom, ink).fill(6, 4, 18, bottom - 1, shadow(body));
    for (const x of [8, 13]) front.fill(x, 5, x + 3, 10, sun).fill(x + 1, 6, x + 2, 9, ink).px(x, 5, ivory);
    front.fill(8, 11, 16, 13, ink);
    for (let y = 4; y < bottom - 1; y += 2) back.fill(5, y, 19, y + 1, ink);
    back.px(2, 4, metal).px(21, 4, metal);
  });
}

function title(face, name, colour, y = 0) {
  const w = face.uSize;
  face.fill(0, y, w, y + 9, ink).fill(1, y + 1, w - 1, y + 8, colour);
  face.text(name, Math.floor((w - textWidth(name)) / 2), y + 2, ink);
}

function joystick(rig, p, active, frame, colour) {
  if (!rig.showsFront) return;
  rig.sprite(JOYSTICK[active ? [0, 1, 0, 2][frame] : 0],
    { W: ivory, R: colour, r: shadow(colour), S: CHROME.H }, p);
}

const jewel = ['..WWWTTTT..', '.WLTCCCTCC.', 'WLTCCCDCCCD', '.TCCCDCDCD.', '..TCCDCdD..', '...TCDCdo..', '....TCd....', '.....D.....'];
const aqua = { W: ivory, L: '#cfffef', T: ice, C: sky, D: '#326cea', d: '#5944cd', o: ink };
const facets = ['#ff5895', '#ffb83c', '#72ffe4', '#739bff', '#c872ff'];

function prism(rig, { mode, frame }) {
  const active = mode === 'active', phase = active ? frame : frame * 2;
  const body = '#6533bc';
  chassis(rig, body, sky);
  // Five jewel lanes. Each stone advances into a socket, then flashes on the beat.
  rig.addBox({ x: 4, y: 4, z: 21, w: 24, d: 15, h: 34, colour: body }, (f) => {
    for (const side of [f.left, f.right]) {
      facets.forEach((colour, i) => {
        const v = 9 + i * 4;
        side.poly([[0, v], [15, v - 7], [15, v - 4], [0, v + 3]], side.t(colour));
      });
      side.stamp(jewel, aqua, 2, 14);
      side.fill(0, 0, 15, 1, ivory);
    }
    f.back.fill(2, 2, 22, 32, shadow(body)).stamp(jewel, aqua, 7, 8);
    for (let v = 20; v < 28; v += 2) f.back.fill(6, v, 18, v + 1, ink);
    title(f.front, 'PRISM', active || frame ? sky : '#ae9bff');
    const g = new Grid(20, 22, '#120c32');
    for (let lane = 0; lane < 5; lane++) {
      const x = 4 * lane;
      const stone = (i, y) => {
        const colour = facets[i % 5];
        g.stamp(['.WW.', 'WCCc', '.Cc.', '..c.'], { W: gloss(colour), C: colour, c: mix(colour, ink, 0.23) }, x, y);
      };
      if (lane % 2 === 0) g.rect(x, 0, 3, 22, '#23205a');
      stone(lane, (lane * 6 + phase * 3) % 11);
      stone(lane + 2, 18);
      if (lane === 1 || lane === 4) stone(lane + 1, 14);
      if (active && frame === lane) g.rect(x, 21, 3, 1, ivory);
    }
    f.front.fill(0, 9, 24, 34, ink).grid(g, 2, 10);
    f.top.fill(2, 2, 22, 13, night).fill(3, 3, 21, 12, shadow(body));
  });
  rig.addBox({ x: 3, y: 19, z: 21, w: 26, d: 10, h: 4, colour: '#392379' }, ({ front, top }) => {
    front.fill(0, 1, 26, 3, sky);
    facets.forEach((colour, i) => top.fill(10 + i * 3, 3, 12 + i * 3, 7, colour));
    joystick(rig, [8, 25, 25], active, frame, hot);
  });
  rig.add({ x: 10, y: 6, z: 55, w: 12, d: 10, h: 12 }, () => {
    rig.disc([16, 11, 56], 6, sky);
    rig.disc([16, 11, 57], 5, night);
    rig.sprite(jewel, aqua, [16, 11, 58]);
  });
}

const shell = [
  '......PPPP......',
  '...PPPWFFWPPP...',
  '.PPWFFWFFWFFWPP.',
  'PWFWFFWFFWFFWFWP',
  'PFFWFFWFFWFFWFFP',
  '.PFFWFWFFWFWFFP.',
  '..PFFWWTTWWFFP..',
  '...PFWTTTTWFP...',
  '....PWTTCCWP....',
  '.....PWCCWP.....',
  '......PPPP......',
];
const pearlBall = ['.WW.', 'WTTP', 'WTCP', '.PP.'];

function pearlDiver(rig, { mode, frame }) {
  const active = mode === 'active', body = '#057e9b', trim = '#73ffe1', coral = '#ff7198';
  const shellColours = { W: pearl, F: '#ffb4cb', P: '#d13a87', T: ice, C: '#7d9bfb' };
  chassis(rig, body, trim, 20);
  rig.addBox({ x: 7, y: 28, z: 5, w: 10, d: 1, h: 10, colour: body }, ({ front }) => {
    front.fill(1, 1, 9, 9, ink).fill(1, 2, 9, 5, '#234490').fill(2, 2, 7, 3, sky);
    if (active && frame === 0) front.stamp(pearlBall, shellColours, 3, 5);
  });
  rig.addBox({ x: 3, y: 4, w: 26, d: 25, z: 20, h: 4, colour: '#0b4776' }, (f) => {
    f.front.fill(1, 1, 23, 3, trim);
    f.top.fill(15, 20, 21, 24, active && frame === 1 ? ivory : coral);
  });
  rig.add({ x: 8, y: 24, z: 24, w: 4, d: 4, h: 7 }, () => {
    joystick(rig, [10, 26, 24], active, frame, sun);
  });
  const tank = { x: 4, y: 4, w: 24, d: 19, z: 24, h: 30 };
  rig.add(tank, () => {
    rig.canvas.glass({
      ...rig.bounds(tank), z: tank.z, h: tank.h, tint: '#64f9ff', back: '#093c74', through: 0.16,
      floor: '#ffb779', pillars: trim, streaks: 1, props: () => {
        for (const [x, y] of [[6, 11], [18, 7], [23, 18]]) {
          rig.sprite(['...R.', 'R..R.', 'R.R.R', 'RRR.R', '..RR.', '..R..', '..R..'], { R: coral }, [x, y, 25]);
        }
        for (let i = 0; i < 16; i++) {
          if (i !== 9 || !active || frame < 2) {
            const tones = i % 3 ? shellColours : { W: ivory, T: sun, C: coral, P: '#d24b7e' };
            rig.sprite(pearlBall, tones, [8 + i % 4 * 5, 7 + Math.floor(i / 4) * 4, 26 + i % 3]);
          }
          const z = 30 + (i * 7 + frame * 2) % 18;
          rig.dot([6 + hash2(i, 8) * 18, 7 + hash2(i, 5) * 13, z], ice);
        }
        const cx = active ? [13, 13, 13, 10][frame] : 9;
        const z = active ? [36, 28, 32, 37][frame] : 37;
        rig.line([6, 15, 47], [26, 15, 47], CHROME.M);
        rig.column([cx, 15, z + 5], 40 - z, CHROME.H);
        rig.sprite(TROLLEY, CHROME, [cx, 15, 45]);
        if (active && frame >= 2) rig.sprite(pearlBall, shellColours, [cx, 15, z + 1]);
        const claws = active && frame >= 2 ? CLAW_SHUT : CLAW_OPEN;
        rig.sprite(claws, { H: night, M: night, D: night }, [cx, 15, z - 1]);
        rig.sprite(claws, { H: ivory, M: sun, D: '#fe803b' }, [cx, 15, z]);
      },
    });
  });
  rig.addBox({ x: 3, y: 3, z: 54, w: 26, d: 21, h: 9, colour: body }, ({ front, left, right, top }) => {
    title(front, 'PEARL', trim);
    for (const side of [left, right]) {
      side.fill(0, 6, 21, 8, trim);
      for (let x = 2; x < 21; x += 4) side.fill(x, 2, x + 2, 4, (frame + x / 2) % 3 ? ivory : coral);
    }
    top.fill(2, 2, 24, 19, trim).fill(3, 3, 23, 18, body);
    rig.sprite(shell, shellColours, [16, 14, 64]);
  });
}

function levelMeter(w, h, frame, active, colours) {
  const g = new Grid(w, h, ink);
  for (let x = 1; x <= w - 2; x += 3) {
    const n = 1 + Math.floor(hash2(x, frame, 43) * (active ? h / 2 - 1 : h / 3));
    for (let j = 0; j < n; j++) g.rect(x, h - 2 - j * 2, 2, 1, colours[Math.floor(j / 2) % colours.length]);
  }
  return g;
}

function vinyl(rig, { mode, frame }) {
  const active = mode === 'active', lime = '#beff4a', tangerine = '#fe873a';
  chassis(rig, '#454169', lime);
  // Twin speaker stacks and one gold record.
  for (const x of [3, 21]) {
    rig.addBox({ x, y: 4, z: 21, w: 8, d: 9, h: 30, colour: '#36344e' }, ({ front, right, left, back, top }) => {
      const tower = new Grid(8, 30, ink);
      for (const y of [5, 14, 24]) {
        const hit = active && y % 4 === frame;
        tower.disc(4, y, 4, hit ? ivory : lime).disc(4, y, 3, '#373754').disc(4, y, 1.6, hit ? tangerine : metal);
      }
      front.grid(tower);
      for (let y = 6; y < 20; y += 3) back.fill(1, y, 7, y + 1, ink);
      for (const side of [left, right]) {
        side.fill(0, 0, 9, 2, lime).fill(0, 26, 9, 28, tangerine);
        for (let x = 2; x < 8; x += 2) side.fill(x, 5, x + 1, 23, night).fill(x, 6, x + 1, 8, lime);
      }
      top.fill(1, 1, 7, 8, ink).fill(2, 2, 6, 7, lime);
    });
  }
  rig.addBox({ x: 11, y: 4, w: 10, d: 8, z: 21, h: 20, colour: night }, (f) => {
    f.front.grid(levelMeter(10, 8, frame, active, [lime, sun, hot]), 0, 5).text('DJ', 1, 0, ivory);
    f.back.text('DJ', 1, 8, lime);
  });
  rig.add({ x: 10, y: 4, z: 41, w: 12, d: 8, h: 18 }, () => {
    const disc = new Grid(16, 16).disc(8, 8, 8, ink).disc(8, 8, 7, sun).ring(8, 8, 6, 1, tangerine);
    disc.line(4, 4, 12, 12, ivory).disc(8, 8, 3.7, ink).disc(8, 8, 2.6, tangerine).disc(8, 8, 1, ivory);
    const { bitmap, palette } = disc.toStamp();
    rig.sprite(bitmap, palette, [16, 10, 42]);
  });
  rig.addBox({ x: 3, y: 13, z: 21, w: 26, d: 16, h: 6, colour: night }, ({ top, front }) => {
    for (const [x, colour] of [[10, lime], [22, tangerine]]) {
      rig.disc([x, 20, 27], 5.5, metal);
      rig.disc([x, 20, 27], 4.5, ink);
      rig.disc([x, 20, 27], 2, colour);
      rig.ring([x, 20, 27], 3, (t) => (Math.floor(4 * t) + frame) % 4 ? night : ivory);
      rig.line([x + 4, 16, 28], [x + 2, 21, 28], CHROME.H);
    }
    for (let x = 2; x < 23; x += 3) top.fill(x, 13, x + 2, 15, x % 2 ? hot : sky);
    front.fill(1, 2, 25, 4, lime);
  });
}

function turbo(rig, { mode, frame }) {
  const active = mode === 'active', red = '#e52943', orange = '#ff8823';
  chassis(rig, red, orange, 20);
  // A spoiler spans the windscreen. The body has a sloping rally nose.
  rig.addBox({ x: 4, y: 5, w: 24, d: 10, z: 20, h: 39, colour: red }, (f) => {
    title(f.front, 'BOOST', ivory);
    f.front.fill(1, 9, 23, 28, ink).grid(highwayScreen(mode, frame), 2, 11);
    for (let x = 3; x < 21; x += 2) f.front.px(x, 25, x < (active ? 12 + 2 * frame : 7) ? mint : '#902c44');
    for (const side of [f.right, f.left]) {
      for (let i = 0; i < 3; i++) side.poly([[0, 7 + i * 7], [10, 3 + i * 7], [10, 6 + i * 7], [0, 10 + i * 7]], i % 2 ? ink : ivory);
    }
    f.back.fill(3, 3, 21, 28, ink).text('77', 8, 8, ivory);
    for (let v = 16; v < 27; v += 3) f.back.fill(6, v, 18, v + 1, metal);
  });
  for (const x of [5, 24]) rig.addBox({ x, y: 8, w: 3, d: 4, z: 59, h: 4, colour: ink });
  rig.addBox({ x: 2, y: 5, w: 28, d: 9, z: 63, h: 3, colour: red }, ({ top, front }) => {
    for (let j = 0; j < 3; j++) for (let i = 0; i < 9; i++) {
      top.fill(i * 3, j * 3, i * 3 + 3, j * 3 + 3, (i + j) % 2 ? ink : ivory);
    }
    front.fill(1, 1, 27, 2, sun);
  });
  rig.add({ x: 3, y: 15, w: 26, d: 15, z: 20, h: 11 }, () => {
    rig.prism([[3, 15, 20], [3, 30, 20], [3, 30, 25], [3, 15, 31]], [26, 0, 0], red);
    const hood = rig.patch([3, 15, 31], [26, 0, 0], [0, 15, -6], { vSize: 15 });
    for (const x of [8, 15]) hood.fill(x, 0, x + 3, 15, ivory);
    const front = rig.patch([3, 30, 25], [26, 0, 0], [0, 0, -5]);
    front.fill(7, 1, 19, 4, ink);
    for (const x of [1, 20]) front.fill(x, 1, x + 5, 4, active || frame ? ivory : orange);
    if (rig.showsFront) {
      rig.line([16, 19, 29], [16, 26, 31], CHROME.M);
      rig.sprite(WHEEL[active ? [1, 0, 2, 0][frame] : 0],
        { K: ink, L: metal, S: CHROME.M, H: sun, R: red }, [16, 26, 31], { ay: 0.5 });
    }
  });
  for (const x of [2, 28]) {
    rig.addBox({ x, y: 11, z: 3, w: 2, d: 14, h: 14, colour: ink }, ({ left, right }) => {
      const wheel = new Grid(14, 14).disc(7, 7, 7, night).ring(7, 7, 5, 1, ivory).disc(7, 7, 3, orange);
      wheel.disc(7, 7, 1.5, ink);
      (x === 2 ? left : right).grid(wheel);
    });
  }
}

function orbit(rig, { mode, frame }) {
  const active = mode === 'active', blue = '#2e50bb', amber = '#ffa342';
  for (const x of [5, 24]) for (const y of [6, 25]) {
    rig.addBox({ x, y, w: 3, d: 3, h: 16, colour: metal }, ({ walls }) => {
      for (const wall of walls) wall.fill(0, 14, 3, 16, ink).fill(0, 4, 3, 6, sky);
    });
  }
  rig.add({ x: 4, y: 3, z: 16, w: 24, d: 27, h: 18 }, () => {
    rig.prism([[4, 3, 16], [4, 30, 16], [4, 30, 24], [4, 3, 34]], [24, 0, 0], blue);
    const field = rig.patch([4, 3, 34], [24, 0, 0], [0, 27, -10], { vSize: 27 });
    field.fill(0, 0, 24, 27, ice).fill(1, 1, 23, 26, '#292364').fill(20, 1, 21, 26, sky);
    for (const [x, y, colour] of [[6, 12, hot], [15, 12, sun], [10, 16, mint]]) {
      const spot = field.at(x, y);
      rig.disc(spot, 2.8, ink);
      rig.disc(spot, 2, colour);
      rig.disc(field.at(x, y, 1), 1, ivory);
    }
    const flip = active && frame === 0 ? -2 : 2;
    for (const [x, s] of [[4, 1], [17, -1]]) {
      field.poly([[x, 20], [x + s * 5, 20 + flip], [x + s * 5, 22 + flip], [x, 22]], hot);
    }
    const [x, y] = active ? [[10, 21], [7, 9], [16, 8], [12, 17]][frame] : [22, 22];
    rig.sprite(['.WW.', 'WWTi', 'CTii', '.ii.'], { W: ivory, T: ice, C: sky, i: metal }, field.at(x, y));
    field.poly([[3, 4], [5, 4], [16, 24], [14, 24]], withAlpha(ice, 60));
    const front = rig.patch([4, 30, 24], [24, 0, 0], [0, 0, -8]);
    front.fill(7, 1, 17, 7, night).fill(9, 3, 15, 5, amber).fill(19, 2, 22, 6, ivory);
    for (const side of [4, 28]) {
      rig.line([side, 3, 30], [side, 29, 21], sky);
      rig.line([side, 3, 28], [side, 29, 19], hot);
    }
  });
  rig.addBox({ x: 3, y: 3, w: 26, d: 6, z: 34, h: 24, colour: blue }, ({ front, back, top }) => {
    title(front, 'ORBIT', ice);
    const galaxy = new Grid(24, 14, ink);
    for (let i = 0; i < 26; i++) galaxy.px(i * 13 % 24, i * 3 % 14, (i + frame) % 4 ? metal : ivory);
    galaxy.disc(12, 7, 6, '#b4496e').disc(11, 6, 5, amber).disc(10, 5, 3, sun);
    galaxy.line(3, 11, 21, 3, sky).line(3, 10, 21, 2, ivory);
    front.grid(galaxy, 1, 9);
    back.fill(2, 2, 24, 22, night).text('SPACE', 3, 4, ice);
    for (let v = 12; v < 20; v += 2) back.fill(4, v, 22, v + 1, metal);
    top.fill(1, 1, 25, 5, night).fill(3, 2, 23, 4, sky);
  });
}

function encore(rig, { mode, frame }) {
  const active = mode === 'active', pink = '#f543c2', indigo = '#372072', gold = '#ffa345';
  const lights = [sky, '#a97dff', pink, gold];
  chassis(rig, indigo, pink);
  // Organ pipes and the city skyline pulse to the same beat.
  for (const [x, z] of [[3, 59], [7, 64], [11, 67], [15, 71], [19, 66], [23, 62], [27, 56]]) {
    rig.addBox({ x, y: 4, z: 21, w: 3, d: 5, h: z - 21, colour: '#874dec' }, ({ front, back, top }) => {
      for (const side of [front, back]) side.fill(1, 1, 2, z - 25, pink).fill(0, 3, 3, 5, ivory);
      top.fill(0, 0, 3, 5, sky);
    });
  }
  rig.addBox({ x: 3, y: 9, w: 26, d: 7, z: 21, h: 36, colour: indigo }, ({ front, left, right, top }) => {
    title(front, 'ENCORE', '#ffaad8');
    const g = new Grid(24, 16, '#4f2d9b').disc(12, 9, 8, pink).disc(12, 8, 6, gold);
    for (let i = 0; i < 8; i++) {
      const x = 3 * i, y = [5, 1, 7, 10, 9, 6, 4, 9][i];
      g.rect(x, y, 3, 16 - y, ink);
      for (let j = y + 1; j < 16; j += 3) g.rect(x + 1, j, 1, 2, lights[(i + j + frame) % 4]);
    }
    front.fill(0, 9, 26, 36, ink).grid(g, 1, 10).grid(levelMeter(24, 9, frame, active, lights), 1, 26);
    top.fill(0, 1, 26, 3, pink);
    for (const side of [left, right]) {
      side.fill(0, 0, 2, 36, sky);
      for (let v = 2; v < 34; v += 6) side.fill(3, v, 6, v + 3, pink);
    }
  });
  rig.addBox({ x: 2, y: 16, z: 21, w: 28, d: 14, h: 7, colour: indigo }, ({ top, front }) => {
    for (let i = 0; i < 13; i++) {
      const x = 1 + 2 * i;
      const key = active && i % 4 === frame ? lights[frame] : ivory;
      top.fill(x, 4, x + 2, 13, key).fill(x, 4, x + 1, 13, shadow(key));
      if (![2, 6].includes(i % 7)) top.fill(x + 1, 4, x + 2, 9, ink);
    }
    for (let x = 2; x < 26; x += 3) top.fill(x, 1, x + 2, 3, lights[x % 4]);
    front.fill(1, 1, 27, 3, pink).fill(1, 4, 27, 5, sky);
  });
}

export const headliners = [
  { id: 'prism', tall: 66, build: prism },
  { id: 'pearl', tall: 76, build: pearlDiver },
  { id: 'vinyl', tall: 60, build: vinyl },
  { id: 'turbo', tall: 66, build: turbo },
  { id: 'orbit', tall: 58, build: orbit },
  { id: 'encore', tall: 72, build: encore },
].map((spec) => ({ ...spec, footprint: [1, 1] }));
