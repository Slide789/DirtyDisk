// Browser-only stand-in for the Tauri backend. It serves the demo scan that
// the Rust DemoBackend produces (see `npm run mock`), plus its invented
// history. History timestamps are stored relative to the scan (0 = now).

import type { Api } from '../api';
import type { AppInfo, DriveReport, Estimate, ScanReport, Settings, Snapshot, UpdateInfo, UpdateProgress } from '../types';
import demo from './demo.json';

const SETTINGS_KEY = 'dirtydisk.mock.settings';

/** Simulated self-tests, like the Rust DemoBackend: 20 s short, 90 s extended. */
const running = new Map<number, { kind: 'short' | 'extended'; started: number }>();
let autostart = false;
const tbw = new Map<string, number | null>();

/** Demo forecast dates are relative to 0 = now, like the history. */
function shiftForecast(d: DriveReport): DriveReport {
  const f = d.forecast;
  if (!f || f.state !== 'ready') return d;
  const now = Math.floor(Date.now() / 1000);
  const shift = (e: Estimate | null) =>
    e && { expected: e.expected + now, earliest: e.earliest + now, latest: e.latest == null ? null : e.latest + now };
  f.wearEnd = shift(f.wearEnd);
  f.tbwEnd = shift(f.tbwEnd);
  if (tbw.has(d.identity)) {
    f.tbwTb = tbw.get(d.identity) ?? null;
    if (f.tbwTb == null) f.tbwEnd = null;
  }
  return d;
}

function withSelfTest(d: DriveReport): DriveReport {
  // ?selftest=busy: the hard drive refuses SMART reads from the start.
  if (params().get('selftest') === 'busy' && d.media === 'hdd') return silentDrive(d);
  const r = running.get(d.diskNumber);
  if (!r) return d;
  const total = r.kind === 'short' ? 20_000 : 90_000;
  const done = Math.min(100, Math.floor(((Date.now() - r.started) / total) * 100));
  if (done >= 100) {
    running.delete(d.diskNumber);
    d.selfTest.lastStatus = 'ok';
    d.selfTest.log.unshift({
      kind: r.kind,
      status: 'ok',
      failed: false,
      powerOnHours: d.summary.powerOnHours ?? 0,
      failingLba: null,
    });
    return d;
  }
  // ?selftest=silent: the drive refuses SMART reads mid-test, like some
  // hard drives do.
  if (params().get('selftest') === 'silent' && done >= 10 && done < 70) return silentDrive(d);
  d.selfTest.running = { kind: r.kind, progressPercent: done };
  return d;
}

function silentDrive(d: DriveReport): DriveReport {
  const n = structuredClone((demo.scan as unknown as ScanReport).drives.find((x) => x.diskNumber === 4)!);
  return {
    ...d,
    assessment: { ...n.assessment, reasons: [{ key: 'no_smart', params: { why: 'busy' }, severity: 'unknown' }] },
    smart: { state: 'unavailable', reason: 'busy' } as DriveReport['smart'],
    selfTest: { ...n.selfTest, supported: true, protocol: 'ata', busy: true },
    summary: n.summary,
  };
}

function params(): URLSearchParams {
  return new URLSearchParams(window.location.search);
}

export class MockApi implements Api {
  async appInfo(): Promise<AppInfo> {
    const p = params();
    return {
      version: __APP_VERSION__,
      demo: true,
      elevated: p.get('state') !== 'noadmin',
      backend: 'mock',
    };
  }

  async scan(): Promise<ScanReport> {
    await new Promise((r) => setTimeout(r, 250));
    const report = structuredClone(demo.scan) as unknown as ScanReport;
    report.created = Math.floor(Date.now() / 1000);
    report.drives = report.drives.map(withSelfTest).map(shiftForecast);
    const state = params().get('state');
    if (state === 'empty') report.drives = [];
    if (state === 'noadmin') {
      report.elevated = false;
    }
    return report;
  }

  async history(identity: string, since: number): Promise<Snapshot[]> {
    const all = (demo.history as unknown as Record<string, Snapshot[]>)[identity] ?? [];
    const now = Math.floor(Date.now() / 1000);
    return all.map((p) => ({ ...p, ts: p.ts + now })).filter((p) => p.ts >= since);
  }

  async readDrive(diskNumber: number): Promise<DriveReport> {
    const d = (demo.scan as unknown as ScanReport).drives.find((x) => x.diskNumber === diskNumber);
    if (!d) throw { code: 'notFound', detail: String(diskNumber) };
    return withSelfTest(structuredClone(d));
  }

  async selfTestStart(diskNumber: number, kind: 'short' | 'extended'): Promise<void> {
    running.set(diskNumber, { kind, started: Date.now() });
  }

  async selfTestAbort(diskNumber: number): Promise<void> {
    running.delete(diskNumber);
  }

  async setNativeStrings(): Promise<void> {}

  async setTbw(identity: string, tbwTb: number | null): Promise<void> {
    tbw.set(identity, tbwTb);
  }

  async saveReport(fileName: string, content: string): Promise<string | null> {
    // In the browser preview: download instead of a save dialog.
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([content]));
    a.download = fileName;
    a.click();
    URL.revokeObjectURL(a.href);
    return fileName;
  }

  async getAutostart(): Promise<boolean> {
    return autostart;
  }

  async setAutostart(enabled: boolean): Promise<boolean> {
    autostart = enabled;
    return autostart;
  }

  async onReport(): Promise<void> {}

  // ?update=1 announces a new version, ?update=portable the same for the
  // portable exe, ?update=fail lets the install fail halfway.
  private mockUpdate(): UpdateInfo | null {
    const u = params().get('update');
    if (!u) return null;
    return {
      version: '9.9.9',
      current: __APP_VERSION__,
      notes: '## Neu\n\n- Ein Update, das es nur in der Vorschau gibt.\n- Der Hausmeister hat einen neuen Besen.',
      portable: u === 'portable',
    };
  }

  private progressCb: ((p: UpdateProgress) => void) | null = null;

  async checkUpdate(): Promise<UpdateInfo | null> {
    await new Promise((r) => setTimeout(r, 600));
    return this.mockUpdate();
  }

  async installUpdate(): Promise<void> {
    const total = 9_400_000;
    for (let done = 0; done <= total; done += 470_000) {
      await new Promise((r) => setTimeout(r, 120));
      this.progressCb?.({ downloaded: done, total });
      if (params().get('update') === 'fail' && done > total / 2) {
        throw { code: 'update', detail: 'signature mismatch (mock)' };
      }
    }
  }

  async openReleasePage(): Promise<void> {
    window.open('https://github.com/Slide789/DirtyDisk/releases/latest', '_blank');
  }

  async onUpdate(cb: (u: UpdateInfo) => void): Promise<void> {
    const u = this.mockUpdate();
    if (u) setTimeout(() => cb(u), 1500);
  }

  async onUpdateProgress(cb: (p: UpdateProgress) => void): Promise<void> {
    this.progressCb = cb;
  }

  async getSettings(): Promise<Settings> {
    const stored = localStorage.getItem(SETTINGS_KEY);
    const base: Settings = {
      language: 'auto',
      temperatureUnit: 'c',
      refreshSeconds: 60,
      usbNvmeBridges: false,
      closeToTray: true,
      monitorMinutes: 10,
      notifications: true,
      updateCheck: true,
    };
    const lang = params().get('lang');
    const s = stored ? { ...base, ...JSON.parse(stored) } : base;
    if (lang === 'de' || lang === 'en') s.language = lang;
    return s;
  }

  async setSettings(s: Settings): Promise<Settings> {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(s));
    return s;
  }

  async exportRaw(): Promise<string | null> {
    return null;
  }
}
