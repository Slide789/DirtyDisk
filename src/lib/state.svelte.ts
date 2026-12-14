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
  /** Bumped after each scan so open charts reload. */
  scanCount: 0,
  dialog: null as null | 'settings' | 'about',
});

export function selected(): DriveReport | null {
  const r = app.report;
  if (!r || r.drives.length === 0) return null;
  return r.drives.find((d) => d.id === app.selectedId) ?? r.drives[0];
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
    const midnight = new Date();
    midnight.setHours(0, 0, 0, 0);
    const r = await a.scan(Math.floor(midnight.getTime() / 1000));
    app.report = r;
    app.error = null;
    app.lastScanAt = Date.now();
    app.scanCount++;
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
