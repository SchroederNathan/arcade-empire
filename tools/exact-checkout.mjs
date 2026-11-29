import { existsSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
export const seedPath = '../expo/exact-arcade-empire';
const linked = resolve(root, '.exact/checkout');
const named = process.env.EXACT ?? process.env.EXACT2;
export const checkout = named ? resolve(root, named) : existsSync(linked) ? linked : resolve(root, seedPath);
