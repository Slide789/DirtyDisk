// Application state shared by all components.

import { api } from './api';
import { resolveLang, setLang, t } from './i18n/index.svelte';
import { noteStarted } from './selftestMemory';
import { defaultSettings, type AppInfo, type CmdError, type DriveReport, type ScanReport, type Settings, type UpdateInfo } from './types';

type Phase = 'loading' | 'ready' | 'error';

export const app = $state({
  phase: 'loading' as Phase,
  scanning: false,
  info: null as AppInfo | null,
  settings: defaultSettings(),
  report: null as ScanReport | null,
  selectedId: null as string | null,
  error: null as CmdError | null,
  lastScanAt: 0,
  /** Bumped after each scan so open charts reload. */
  scanCount: 0,
  dialog: null as null | 'settings' | 'about' | 'report' | 'update',
  /** A newer release, once the update check found one. */
  update: null as UpdateInfo | null,
  /** Which tab of the header is open. */
  view: 'health' as 'health' | 'optimize',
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

/**
 * Disks whose self-test this window started or saw running. Some drives
 * (seen on a WD5000AAKX) stop answering SMART reads during their self-test;
 * a scan must not swap their last good data for that empty answer.
 */
export interface SelfTestWatch {
  kind: string | null;
  /** Last progress the drive reported. */
  progress: number;
  /** Since when (ms) the drive has answered without SMART data. */
  silentSince: number | null;
}
export const selfTestWatch: Record<number, SelfTestWatch> = $state({});

/** The drive answered without any SMART data, or refused to hand it out. */
export function isSilent(d: DriveReport): boolean {
  return d.selfTest.busy || (!d.selfTest.supported && d.selfTest.protocol == null);
}

function apply(r: ScanReport) {
  const old = app.report?.drives ?? [];
  r.drives = r.drives.map((d) => {
    if (!selfTestWatch[d.diskNumber] || !isSilent(d)) return d;
    return old.find((o) => o.id === d.id) ?? d;
  });
  app.report = r;
  app.error = null;
  app.lastScanAt = Date.now();
  app.scanCount++;
  if (!app.selectedId || !r.drives.some((d) => d.id === app.selectedId)) {
    app.selectedId = r.drives[0]?.id ?? null;
  }
  app.phase = 'ready';
}

/** Replaces one drive in the current report (self-test progress). */
export function updateDrive(d: DriveReport) {
  const r = app.report;
  if (!r) return;
  const i = r.drives.findIndex((x) => x.diskNumber === d.diskNumber);
  if (i < 0) return;
  // Keep what only a full scan provides.
  r.drives[i] = { ...d, trends: r.drives[i].trends, forecast: r.drives[i].forecast, summary: { ...d.summary, temperatureMaxTodayC: r.drives[i].summary.temperatureMaxTodayC } };
}

const NATIVE_KEYS = [
  'tray.open', 'tray.rescan', 'tray.quit', 'tray.tooltip',
  'status.good', 'status.caution', 'status.bad', 'status.unknown',
  'notify.worse.title', 'notify.worse.body',
  'notify.pending.title', 'notify.pending.body',
  'notify.reallocated.title', 'notify.reallocated.body',
  'notify.mediaErrors.title', 'notify.mediaErrors.body',
  'notify.temperature.title', 'notify.temperature.body',
  'notify.update.title', 'notify.update.body',
  'notify.scheduled.short.title', 'notify.scheduled.short.body',
  'notify.scheduled.extended.title', 'notify.scheduled.extended.body',
  'notify.optimize.done.title', 'notify.optimize.done.body',
  'notify.optimize.failed.title', 'notify.optimize.failed.body',
];

/** Sends the texts the tray and the notifications need in the current language. */
export async function sendNativeStrings() {
  const strings: Record<string, string> = {};
  for (const k of NATIVE_KEYS) strings[k] = t(k);
  await (await api()).setNativeStrings(strings);
}

export async function scan() {
  if (app.scanning) return;
  app.scanning = true;
  try {
    const a = await api();
    const midnight = new Date();
    midnight.setHours(0, 0, 0, 0);
    const r = await a.scan(Math.floor(midnight.getTime() / 1000));
    apply(r);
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
  void sendNativeStrings();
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
  await sendNativeStrings().catch(() => {});
  await a.onReport((r) => apply(r)).catch(() => {});
  await a.onUpdate((u) => (app.update = u)).catch(() => {});
  // Planned self-tests: follow their progress like the ones started here.
  await a
    .onScheduledSelfTest((e) => {
      for (const d of e.drives) {
        noteStarted(d.identity, e.kind);
        selfTestWatch[d.diskNumber] = { kind: e.kind, progress: 0, silentSince: null };
      }
    })
    .catch(() => {});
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
