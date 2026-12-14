// Checks that Cargo.toml, package.json and tauri.conf.json carry the same
// version, and optionally that it matches a tag: node scripts/check-versions.mjs v0.1.0
import { readFileSync } from 'node:fs';

const cargo = readFileSync('Cargo.toml', 'utf8');
const section = cargo.split('[workspace.package]')[1] ?? '';
const cargoVersion = section.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const pkgVersion = JSON.parse(readFileSync('package.json', 'utf8')).version;
const tauriVersion = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;

const versions = { 'Cargo.toml': cargoVersion, 'package.json': pkgVersion, 'tauri.conf.json': tauriVersion };
console.log(versions);
const unique = new Set(Object.values(versions));
if (unique.size !== 1 || unique.has(undefined)) {
  console.error('Version mismatch');
  process.exit(1);
}
const tag = process.argv[2];
if (tag && tag !== `v${pkgVersion}`) {
  console.error(`Tag ${tag} does not match version ${pkgVersion}`);
  process.exit(1);
}
