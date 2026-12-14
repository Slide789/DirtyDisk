// Takes screenshots of the UI in demo mode (browser mock backend).
// Usage: npm run build && node scripts/screenshots.mjs [outDir]
// Starts `vite preview` itself and needs Playwright with Chromium.

import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

const out = process.argv[2] ?? 'docs/screenshots';
mkdirSync(out, { recursive: true });
const port = 4317;
const server = spawn('npx', ['vite', 'preview', '--port', String(port), '--strictPort'], {
  stdio: 'ignore',
});

async function waitForServer() {
  for (let i = 0; i < 50; i++) {
    try {
      const r = await fetch(`http://localhost:${port}/`);
      if (r.ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error('preview server did not start');
}

const shots = [
  { name: 'overview-de', lang: 'de', select: 0 },
  { name: 'hdd-caution-de', lang: 'de', select: 1 },
  { name: 'ssd-bad-details-de', lang: 'de', select: 2, details: true },
  { name: 'overview-en', lang: 'en', select: 0 },
  { name: 'no-smart-en', lang: 'en', select: 4 },
  { name: 'settings-de', lang: 'de', select: 0, settings: true },
  { name: 'history-sectors-de', lang: 'de', select: 2, history: { metric: 'Sektoren', range: '30 T' } },
  { name: 'selftest-running-de', lang: 'de', select: 1, selftest: 'Kurztest' },
  { name: 'history-temperature-en', lang: 'en', select: 0, history: { metric: 'Temperature', range: '7 d' } },
];

try {
  await waitForServer();
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1200, height: 820 }, deviceScaleFactor: 2 });
  for (const s of shots) {
    await page.goto(`http://localhost:${port}/?lang=${s.lang}`);
    await page.waitForSelector('.card');
    await page.locator('aside .card').nth(s.select).click();
    if (s.details) await page.locator('button.toggle').click();
    if (s.settings) await page.locator('header button.icon').click();
    if (s.selftest) {
      const p = page.locator('section.selftest');
      await p.getByRole('button', { name: s.selftest }).click();
      await page.waitForTimeout(5600);
      await p.evaluate((el) => el.scrollIntoView({ block: 'end' }));
    }
    if (s.history) {
      const h = page.locator('section.history');
      await h.getByRole('button', { name: s.history.metric, exact: true }).click();
      await h.getByRole('button', { name: s.history.range, exact: true }).click();
      await h.locator('svg').waitFor();
      await h.evaluate((el) => el.scrollIntoView({ block: 'end' }));
      const box = await h.locator('svg').boundingBox();
      if (box) await page.mouse.move(box.x + box.width * 0.62, box.y + box.height / 2);
    }
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(150);
    await page.screenshot({ path: `${out}/${s.name}.png` });
    console.log(`${out}/${s.name}.png`);
  }
  await browser.close();
} finally {
  server.kill();
}
