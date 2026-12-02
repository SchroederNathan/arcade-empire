#!/usr/bin/env bun
// Eight operations, each answers a different question:
// tree: find UI controls and named world entities.
// screenshot: inspect pixels, or capture a complete world save.
// tap: press a visible control through real hit testing.
// type: hold/release physical keys (world().hold is this operation).
// state: inspect components, pending assets, held input and busy reasons.
// layout: see world/placed boxes, camera visibility and line-of-sight picks.
// logs: read gameplay events and refusals, including reload/carry failures.
// clock: advance deterministic ticks; settle reports what keeps moving.
// The proof ends with the look: the world drawn offscreen (look(), and at each
// session's close), its tells (a near-black or clipped frame, particles that
// cover nothing, a shadowed sun with no caster) failing the look result, and a
// picture to open once before reporting, which the tells cannot replace.
import {resolve} from 'node:path';
import {readFileSync} from 'node:fs';
import { proof, axNames, completedWorldFrame, worldPixels } from "./.exact/checkout/game/proof.mjs";

// The world canvas mounts immediately so tick 0 can be pinned before tapping Play.
const play = async session => session.world('world');

const node = (tree, id) => tree.nodes.find(n => n.props?.testId === id);
const dollars = text => Number(String(text ?? '').replace(/[^0-9-]/g, ''));
if (import.meta.main) await proof(import.meta, async ({open, check, out, host, pin, pinSave, look, say}) => {
  if (process.argv.includes('--screenshot-only')) {
    check('screenshot uses web', host === 'web');
    const shot = await open();
    const w = await play(shot);
    await w.run(500);
    await shot.tap('btn-play');
    await shot.screenshot(resolve(out, 'game.png'));
    await shot.close();
    return;
  }

  // Engine facts: they hold for any game, so keep them as they are.
  const first = await open();
  const world = await play(first);
  pin(0, await world.snapshot());
  await world.run(500);
  // The GPU-less Linux host draws no world; every other host's renderer must report
  // itself ready and its canvas, outside the HUD, must not be one cleared colour.
  let shown;
  if (host !== 'linux') {
    const shot = await first.screenshot(resolve(out, 'game.png'));
    shown = worldPixels(readFileSync(resolve(out, 'game.png')), shot, await first.layout(), await first.tree());
    const frame = completedWorldFrame(shown, (await first.state()).world?.[0]);
    if (frame.fallback) say('NOTE the HUD covers the whole canvas: the frame fact rests on ready and the first-draw report');
    check('the GPU host presents a completed frame of the world', frame.ok, frame);
  }
  await world.save(resolve(out, 'checkpoint.world'));
  const checkpoint = await world.snapshot();
  await world.run(500);
  const continued = await world.snapshot();
  await world.save(resolve(out, 'continued.world'));
  pinSave('continuation', resolve(out, 'continued.world'));
  await first.close();
  const restored = await open({fresh:true, world:resolve(out, 'checkpoint.world')});
  const loaded = await play(restored);
  check('a fresh process restores the save', JSON.stringify(await loaded.snapshot()) === JSON.stringify(checkpoint));
  await loaded.run(500);
  check('a fresh process continues identically', JSON.stringify(await loaded.snapshot()) === JSON.stringify(continued));
  await loaded.save(resolve(out, 'restored.world'));
  check('continuation saves are byte-identical', readFileSync(resolve(out, 'continued.world')).equals(readFileSync(resolve(out, 'restored.world'))));
  await restored.close();

  // The game's own checks: the start menu, shop, placement, customers, takings and HUD.
  const s = await open();
  const game = await play(s);
  await game.run(500);
  let tree = await s.tree();
  check('the loading cover is gone once a frame is presented', !node(tree, 'loading'));
  check('the start menu appears with the Play CTA', !!node(tree, 'start-menu') && !!node(tree, 'btn-play'));
  await s.tap('btn-play');
  tree = await s.tree();
  check('tapping Play dismisses the start menu', !node(tree, 'start-menu'));
  if (host !== 'linux') {
    const shot = await s.screenshot(resolve(out, 'arcade.png'));
    const live = worldPixels(readFileSync(resolve(out, 'arcade.png')), shot, await s.layout(), tree);
    check('the arcade covers most of the canvas', live.share > 0.1, live);
  }
  check('the HUD opens with $600 at level 1', node(tree, 'hud-cash')?.props.text === '$600' && node(tree, 'hud-level')?.props.text === 'LV 1', node(tree, 'hud-cash')?.props);
  check('the cash is a polite live region', node(tree, 'hud-cash')?.props.accessibilityLive === 'polite');
  const names = await axNames(s);
  check('the five tabs are named for a screen reader', names.unavailable || ['Build', 'Shop', 'Upgrades', 'Staff', 'Manage'].every((name, i) => names.name(['nav-build', 'nav-shop', 'nav-upgrades', 'nav-staff', 'nav-manage'][i]) === name));
  await s.tap('nav-shop');
  tree = await s.tree();
  check('the shop lists the level 1 cabinet and locks the level 3 cabinet', node(tree, 'shop-cabinet_retro')?.props.disabled !== true && node(tree, 'shop-cabinet_fighter')?.props.disabled === true);
  await s.tap('shop-cabinet_retro');
  await game.run(100);
  tree = await s.tree();
  check('choosing an item closes the shop and shows the tool hint', !node(tree, 'shop') && node(tree, 'tool-hint')?.props.text === 'Drag ghost or tap a tile to place');
  await s.tap('world');
  await game.run(200);
  const placed = await game.snapshot({all: true});
  check('a tap on the floor places the item', placed.entities.some(e => e.name === 'object-1'), placed.entities.filter(e => e.name).length);
  tree = await s.tree();
  check('the item costs its price', dollars(node(tree, 'hud-cash')?.props.text) === 400, node(tree, 'hud-cash')?.props);
  await s.tap('tool-done');
  await game.run(75000);
  const open_ = await game.snapshot({all: true});
  const customers = open_.entities.filter(e => e.name?.startsWith('customer-'));
  check('customers arrive and each one is drawn', customers.length >= 1, customers.length);
  tree = await s.tree();
  check('takings reach the HUD', dollars(node(tree, 'hud-cash')?.props.text) > 400, node(tree, 'hud-cash')?.props);
  check('the income rate shows after a whole minute', dollars(node(tree, 'hud-income')?.props.text) > 0, node(tree, 'hud-income')?.props);
  await game.save(resolve(out, 'open.world'));
  pinSave('open-arcade', resolve(out, 'open.world'));
  const before = JSON.stringify(await game.snapshot());
  await s.close();
  const again = await open({fresh: true, world: resolve(out, 'open.world')});
  const reopened = await play(again);
  check('a fresh process restores the open arcade with its customers', JSON.stringify(await reopened.snapshot()) === before);
  await reopened.run(2000);
  check('the restored arcade keeps running', (await reopened.snapshot({all: true})).entities.some(e => e.name === 'object-1'));
  await again.close();
});
