// Application state shared by all components.

import { api } from './api';
import { resolveLang, setLang } from './i18n/index.svelte';
import type { AppInfo, CmdError, DriveReport, ScanReport, Settings } from './types';

type Phase = 'loading' | 'ready' | 'error';

export const app = $state({
  phase: 'loading' as Phase,
  scanning: false,
  info: null as AppInfo | null,
  settings: {
    language: 'auto',
    temperatureUnit: 'c',
    refreshSeconds: 60,
    usbNvmeBridges: false,
  } as Settings,
  report: null as ScanReport | null,
  selectedId: null as string | null,
  error: null as CmdError | null,
  lastScanAt: 0,
  /** Highest temperature seen today per drive identity (this session). */
  maxToday: {} as Record<string, { day: string; max: number }>,
  dialog: null as null | 'settings' | 'about',
});

export function selected(): DriveReport | null {
  const r = app.report;
  if (!r || r.drives.length === 0) return null;
  return r.drives.find((d) => d.id === app.selectedId) ?? r.drives[0];
}

function today(): string {
  const d = new Date();
  return `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`;
}

function trackTemps(r: ScanReport) {
  const day = today();
  for (const d of r.drives) {
    const t = d.summary.temperatureC;
    if (t == null) continue;
    const prev = app.maxToday[d.identity];
    if (!prev || prev.day !== day || t > prev.max) {
      app.maxToday[d.identity] = { day, max: prev && prev.day === day ? Math.max(prev.max, t) : t };
    }
  }
}

export function maxToday(identity: string): number | null {
  const m = app.maxToday[identity];
  return m && m.day === today() ? m.max : null;
}

function asError(e: unknown): CmdError {
  if (e && typeof e === 'object' && 'code' in e) return e as CmdError;
  return { code: 'internal', detail: String(e) };
}

export async function scan() {
  if (app.scanning) return;
  app.scanning = true;
  try {
    const a = await api();
    const r = await a.scan();
    trackTemps(r);
    app.report = r;
    app.error = null;
    app.lastScanAt = Date.now();
    if (!app.selectedId || !r.drives.some((d) => d.id === app.selectedId)) {
      app.selectedId = r.drives[0]?.id ?? null;
    }
    app.phase = 'ready';
  } catch (e) {
    app.error = asError(e);
    if (!app.report) app.phase = 'error';
  } finally {
    app.scanning = false;
  }
}

export async function saveSettings(s: Settings) {
  const a = await api();
  const saved = await a.setSettings(s);
  app.settings = saved;
  setLang(resolveLang(saved.language));
  restartTimer();
}

let timer: ReturnType<typeof setInterval> | null = null;

/** Auto refresh while the window is visible. */
export function restartTimer() {
  if (timer) clearInterval(timer);
  timer = null;
  const secs = app.settings.refreshSeconds;
  if (!secs) return;
  timer = setInterval(() => {
    if (document.visibilityState === 'visible' && app.dialog === null) void scan();
  }, secs * 1000);
}

export async function init() {
  const a = await api();
  const [info, settings] = await Promise.all([a.appInfo(), a.getSettings()]);
  app.info = info;
  app.settings = settings;
  setLang(resolveLang(settings.language));
  document.addEventListener('visibilitychange', () => {
    // Coming back after a long time: refresh right away.
    const secs = app.settings.refreshSeconds;
    if (document.visibilityState === 'visible' && secs && Date.now() - app.lastScanAt > secs * 1000) {
      void scan();
    }
  });
  restartTimer();
  await scan();
}
