// Checks that every command the app registers is also in the build.rs
// command list and allowed in the window's capability. Tauri refuses
// commands that are missing there, and the window then only sees errors.
import { readFileSync } from 'node:fs';

const lib = readFileSync('src-tauri/src/lib.rs', 'utf8');
const handler = lib.match(/generate_handler!\[([\s\S]*?)\]/)?.[1] ?? '';
const registered = handler
  .split(',')
  .map((s) => s.trim().split('::').pop())
  .filter(Boolean);

const build = readFileSync('src-tauri/build.rs', 'utf8');
const listed = [...(build.match(/commands\(&\[([\s\S]*?)\]\)/)?.[1] ?? '').matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);

const cap = JSON.parse(readFileSync('src-tauri/capabilities/default.json', 'utf8'));
const allowed = new Set(cap.permissions.filter((p) => typeof p === 'string' && p.startsWith('allow-')).map((p) => p.slice(6)));

const problems = [];
if (registered.length === 0) problems.push('no commands found in generate_handler!');
for (const c of registered) {
  if (!listed.includes(c)) problems.push(`${c}: missing in src-tauri/build.rs`);
  if (!allowed.has(c.replaceAll('_', '-'))) problems.push(`${c}: missing in capabilities/default.json`);
}
for (const c of listed) if (!registered.includes(c)) problems.push(`${c}: in build.rs but not registered`);

if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
console.log(`${registered.length} commands registered, listed and allowed`);
