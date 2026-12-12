// The release files name the same app in several places. These tests fail when the places disagree.
import { expect, test } from 'bun:test';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { seedPath } from './exact-checkout.mjs';

const root = resolve(import.meta.dir, '..');
const text = (path) => readFileSync(resolve(root, path), 'utf8');
const json = (path) => JSON.parse(text(path));

const game = json('app.json');
const expo = json('release/app.json').expo;
const eas = json('release/eas.json');

test('EAS and Exact name the same app', () => {
  expect(expo.ios.bundleIdentifier).toBe(game.app.id);
  expect(expo.name).toBe(game.app.name);
});

test('the version has three numeric parts, as App Store Connect requires', () => {
  expect(expo.version).toMatch(/^\d+\.\d+\.\d+$/);
});

test('the EAS project is linked', () => {
  expect(expo.extra.eas.projectId).toMatch(/^[0-9a-f-]{36}$/);
});

test('each build profile names build steps that exist', () => {
  const profiles = Object.entries(eas.build);
  expect(profiles.length).toBeGreaterThan(0);
  for (const [name, profile] of profiles) {
    const steps = resolve(root, 'release/.eas/build', profile.ios.config);
    if (!existsSync(steps)) throw new Error(`profile ${name}: no ${steps}`);
  }
});

test('the production profile signs for the store and lets EAS count the builds', () => {
  expect(eas.build.production.distribution).toBe('store');
  expect(eas.build.production.autoIncrement).toBe(true);
  expect(eas.build.production.withoutCredentials).toBeUndefined();
  expect(eas.cli.appVersionSource).toBe('remote');
});

test('the submit profile names the App Store Connect app, so a submit asks no questions', () => {
  expect(eas.submit.production.ios.ascAppId).toMatch(/^\d+$/);
});

test('the build steps call scripts that exist', () => {
  for (const steps of ['exact-ios-store.yml', 'exact-ios-unsigned.yml']) {
    const scripts = [...text(`release/.eas/build/${steps}`).matchAll(/bash \.\.\/(\.ci\/[\w.-]+)/g)].map((match) => match[1]);
    expect(scripts.length).toBeGreaterThan(0);
    for (const script of scripts) {
      if (!existsSync(resolve(root, script))) throw new Error(`${steps}: no ${script}`);
    }
  }
});

test('the worker clones Exact where exact.mjs looks for it, at the pinned commit', () => {
  const prepare = text('.ci/prepare-ios.sh');
  expect(prepare).toContain(`EXACT="$ROOT/${seedPath}"`);
  expect(prepare).toContain('"$ROOT/EXACT2_COMMIT"');
});

test('an EAS upload carries the icon, pixel UI assets, and no credentials', () => {
  const ignored = text('.easignore').split('\n');
  expect(ignored).toContain('!/assets/icon-1024.png');
  // eas-cli checks directory paths without a trailing slash in fs.cp before descending.
  expect(ignored).toContain('!/assets/brand');
  expect(ignored).toContain('!/assets/brand/**');
  expect(ignored).toContain('!/assets/ui');
  expect(ignored).toContain('!/assets/ui/**');
  expect(ignored).toContain('!/assets/thumbs');
  expect(ignored).toContain('!/assets/thumbs/**');
  expect(ignored).not.toContain('!/assets/brand/');
  expect(ignored).not.toContain('!/assets/ui/');
  expect(ignored).not.toContain('!/assets/thumbs/');
  for (const required of ['art/atlas.png', 'art/atlas2.png', 'art/textures/glow.png', 'combos.json', 'assets/brand/logo-wordmark.png', 'assets/brand/logo-marquee.png', 'assets/brand/arcade-night.png', 'assets/brand/Jersey10-Regular.ttf', 'assets/brand/Jersey10-OFL.txt']) {
    expect(existsSync(resolve(root, required))).toBe(true);
    expect(ignored).not.toContain(`/${required}`);
  }
  expect(ignored).not.toContain('/art/');
  expect(ignored).toContain('/release/credentials/');
  expect(ignored).toContain('/release/credentials.json');
});

test('git ignores the downloaded credentials', () => {
  const ignored = text('release/.gitignore').split('\n');
  expect(ignored).toContain('credentials/');
  expect(ignored).toContain('credentials.json');
});
