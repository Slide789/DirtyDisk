// Takes screenshots of the UI in demo mode (browser mock backend).
// Usage: npm run build && node scripts/screenshots.mjs [outDir]
// Starts `vite preview` itself and needs Playwright with Chromium.

import { spawn } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { chromium } = require('playwright');

import { resolve } from 'node:path';
const out = resolve(process.argv[2] ?? 'docs/screenshots');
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
  { name: 'forecast-de', lang: 'de', select: 0, scrollTo: 'section.forecast' },
  { name: 'report-de', lang: 'de', select: 0, report: true },
  { name: 'history-temperature-en', lang: 'en', select: 0, history: { metric: 'Temperature', range: '7 d' } },
  { name: 'optimize-hdd-de', lang: 'de', select: 1, optimize: 'analyze' },
  { name: 'optimize-done-de', lang: 'de', select: 1, optimize: 'defrag' },
  { name: 'optimize-ssd-en', lang: 'en', select: 0, optimize: 'view' },
];

try {
  await waitForServer();
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1200, height: 820 }, deviceScaleFactor: 2 });
  for (const s of shots) {
    await page.goto(`http://localhost:${port}/?lang=${s.lang}${s.optimize ? '&fast' : ''}`);
    await page.waitForSelector('.card');
    await page.locator('aside .card').nth(s.select).click();
    if (s.details) await page.locator('button.toggle').click();
    if (s.optimize) {
      await page.locator('header nav.tabs button').nth(1).click();
      if (s.optimize !== 'view') {
        await page.locator('section.panel button.btn').first().click();
        await page.locator('section.panel .grid').waitFor({ timeout: 30000 });
      }
      if (s.optimize === 'defrag') {
        await page.locator('label.backup input').check();
        await page.locator('section.panel button.primary').click();
        await page.locator('section.panel .note.good').waitFor({ timeout: 30000 });
        await page.locator('section.panel .grid').waitFor();
      }
      await page.mouse.move(0, 0);
    }
    if (s.settings) await page.locator('header button.icon').last().click();
    if (s.selftest) {
      const p = page.locator('section.selftest');
      await p.getByRole('button', { name: s.selftest }).click();
      await page.waitForTimeout(5600);
      await p.evaluate((el) => el.scrollIntoView({ block: 'end' }));
    }
    if (s.scrollTo) {
      await page.locator(s.scrollTo).evaluate((el) => el.scrollIntoView({ block: 'center' }));
    }
    if (s.report) {
      await page.getByRole('button', { name: 'Bericht exportieren' }).click();
      await page.getByRole('radio', { name: 'Forum-Text' }).click();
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
  // The exported HTML report, rendered on its own.
  const dlPage = await browser.newPage({ viewport: { width: 1200, height: 820 }, acceptDownloads: true });
  await dlPage.goto(`http://localhost:${port}/?lang=de`);
  await dlPage.waitForSelector('.card');
  await dlPage.getByRole('button', { name: 'Bericht exportieren' }).click();
  const [dl] = await Promise.all([
    dlPage.waitForEvent('download'),
    dlPage.getByRole('button', { name: 'Speichern …' }).click(),
  ]);
  const htmlPath = `${out}/report-sample.html`;
  await dl.saveAs(htmlPath);
  const rp = await browser.newPage({ viewport: { width: 1000, height: 1300 }, deviceScaleFactor: 2 });
  await rp.goto(pathToFileURL(htmlPath).href);
  await rp.screenshot({ path: `${out}/report-html-de.png` });
  console.log(`${out}/report-html-de.png`);
  rmSync(htmlPath);
  await browser.close();
} finally {
  server.kill();
}
