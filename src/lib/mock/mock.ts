// Browser-only stand-in for the Tauri backend. It serves the demo scan that
// the Rust DemoBackend produces (see `npm run mock`), plus its invented
// history. History timestamps are stored relative to the scan (0 = now).

import type { Api } from '../api';
import type {
  Analysis,
  AppInfo,
  BenchProgress,
  BenchResult,
  DriveReport,
  Estimate,
  ScanReport,
  Settings,
  Snapshot,
  UpdateInfo,
  UpdateProgress,
  Volume,
  VolumeJob,
  OptimizeAction,
  OptimizePhase,
} from '../types';
import { defaultSettings } from '../types';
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

/** Invented read speeds like the Rust demo: start, end (MB/s), access (ms). */
const BENCH_SPEEDS: Record<number, [number, number, number]> = {
  0: [2900, 2900, 0.07],
  1: [185, 92, 13.5],
  2: [480, 470, 0.11],
  3: [390, 390, 0.18],
  4: [28, 28, 0.9],
};

function benchResult(disk: number, ts: number, slower = 1, jitter = 0): BenchResult {
  const [a, b, ms] = BENCH_SPEEDS[disk] ?? BENCH_SPEEDS[4];
  const zones = [0, 25, 50, 75, 100].map((position) => ({
    position,
    mbps: Math.round(((a + ((b - a) * position) / 100) / slower) * (1 + jitter) * 10) / 10,
  }));
  const lat = ms * slower * (1 - jitter);
  return {
    ts,
    seqMbps: Math.round((zones.reduce((s, z) => s + z.mbps, 0) / zones.length) * 10) / 10,
    seqMinMbps: Math.min(...zones.map((z) => z.mbps)),
    zones,
    randomIops: Math.round((1000 / lat) * 10) / 10,
    randomLatencyMs: Math.round(lat * 100) / 100,
    randomMaxMs: Math.round(lat * 4 * 100) / 100,
  };
}

/** Demo read test history: the hard drive gets slower, the NVMe SSD does not. */
function demoBenchmarks(disk: number): BenchResult[] {
  const now = Math.floor(Date.now() / 1000);
  const day = 86_400;
  if (disk === 1)
    return [
      benchResult(1, now - 150 * day, 1, 0.01),
      benchResult(1, now - 120 * day, 1.02, -0.01),
      benchResult(1, now - 90 * day, 1.04, 0.0),
      benchResult(1, now - 60 * day, 1.1, 0.01),
      benchResult(1, now - 30 * day, 1.19, -0.01),
      benchResult(1, now - 3 * day, 1.31, 0.0),
    ];
  if (disk === 0)
    return [
      benchResult(0, now - 80 * day, 1, 0.01),
      benchResult(0, now - 40 * day, 1, -0.02),
      benchResult(0, now - 5 * day, 1, 0.0),
    ];
  return [];
}

const benchRuns = new Map<string, BenchResult[]>();
const benchListeners = new Set<(p: BenchProgress) => void>();
let benchCancel = false;

function driveByIdentity(identity: string): DriveReport | undefined {
  return (demo.scan as unknown as ScanReport).drives.find((d) => d.identity === identity);
}

// Optimizing, simulated like the Rust DemoBackend.
const tidy = new Set<string>();
const analyses = new Map<string, Analysis>();
const volumeListeners = new Set<(j: VolumeJob) => void>();
let volumeJob: VolumeJob | null = null;
let volumeCancel = false;
const optimized = new Map<string, number>();

function demoAnalysis(letter: string): Analysis | null {
  const a = (demo as unknown as { analyses: Record<string, { before: Analysis; after: Analysis }> }).analyses[letter];
  if (!a) return null;
  const r = structuredClone(tidy.has(letter) ? a.after : a.before);
  r.ts = Math.floor(Date.now() / 1000);
  return r;
}

function setJob(j: VolumeJob | null) {
  volumeJob = j;
  if (j) for (const cb of volumeListeners) cb({ ...j });
}

async function steps(letter: string, kind: string, phases: [OptimizePhase, number][], ms: number) {
  for (const [phase, n] of phases) {
    for (let i = 0; i <= n; i++) {
      if (volumeCancel) throw { code: 'cancelled', detail: '' };
      setJob({ letter, kind, phase, percent: Math.round((i / n) * 100) });
      await new Promise((r) => setTimeout(r, ms));
    }
  }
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

  async onScheduledSelfTest(): Promise<void> {}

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

  async benchmarks(identity: string): Promise<BenchResult[]> {
    if (!benchRuns.has(identity)) {
      const d = driveByIdentity(identity);
      benchRuns.set(identity, d ? demoBenchmarks(d.diskNumber) : []);
    }
    return structuredClone(benchRuns.get(identity) ?? []);
  }

  async benchmarkRun(diskNumber: number, identity: string): Promise<BenchResult> {
    if (running.has(diskNumber)) throw { code: 'busy', detail: 'self_test' };
    benchCancel = false;
    const steps = 30;
    for (let i = 1; i <= steps; i++) {
      await new Promise((r) => setTimeout(r, 200));
      if (benchCancel) throw { code: 'cancelled', detail: '' };
      const percent = Math.round((i / steps) * 100);
      for (const cb of benchListeners)
        cb({ diskNumber, phase: percent <= 70 ? 'sequential' : 'random', percent });
    }
    const prev = await this.benchmarks(identity);
    const slower = diskNumber === 1 ? 1.33 : 1;
    const r = benchResult(diskNumber, Math.floor(Date.now() / 1000), slower, (Math.random() - 0.5) * 0.04);
    benchRuns.set(identity, [...prev, r]);
    return r;
  }

  async benchmarkCancel(): Promise<void> {
    benchCancel = true;
  }

  async onBenchmarkProgress(cb: (p: BenchProgress) => void): Promise<() => void> {
    benchListeners.add(cb);
    return () => benchListeners.delete(cb);
  }

  async volumes(): Promise<Volume[]> {
    const vols = structuredClone((demo as unknown as { volumes: Volume[] }).volumes);
    const now = Math.floor(Date.now() / 1000);
    for (const v of vols) {
      const a = analyses.get(v.letter);
      if (a) v.lastAnalysis = { ts: a.ts, kind: 'analyze', fragmentedPercent: a.fragmentedPercent, seconds: a.seconds, outcome: 'ok' };
      const o = optimized.get(v.letter);
      if (o) v.lastOptimized = { ts: o, kind: v.media === 'ssd' ? 'retrim' : 'defrag', fragmentedPercent: null, seconds: 60, outcome: 'ok' };
      else if (v.letter === 'C:') v.lastOptimized = { ts: now - 3 * 86_400, kind: 'retrim', fragmentedPercent: null, seconds: 38, outcome: 'ok' };
      else if (v.letter === 'H:') v.lastOptimized = { ts: now - 41 * 86_400, kind: 'defrag', fragmentedPercent: null, seconds: 3000, outcome: 'ok' };
    }
    return vols;
  }

  async optimizeSchedule(): Promise<boolean | null> {
    return params().get('schedule') === 'off' ? false : true;
  }

  async volumeJob(): Promise<VolumeJob | null> {
    return volumeJob ? { ...volumeJob } : null;
  }

  async volumeAnalysis(letter: string): Promise<Analysis | null> {
    return structuredClone(analyses.get(letter) ?? null);
  }

  async volumeAnalyze(letter: string): Promise<Analysis> {
    if (volumeJob) throw { code: 'busy', detail: 'volume' };
    const a = demoAnalysis(letter);
    if (!a) throw { code: 'blocked', detail: 'fileSystem' };
    volumeCancel = false;
    try {
      await steps(letter, 'analyze', [['analyze', 20]], 60);
    } finally {
      volumeJob = null;
    }
    analyses.set(letter, a);
    return structuredClone(a);
  }

  async volumeOptimize(letter: string, action: OptimizeAction, confirmed: boolean): Promise<void> {
    if (volumeJob) throw { code: 'busy', detail: 'volume' };
    const v = (await this.volumes()).find((x) => x.letter === letter);
    if (!v) throw { code: 'notFound', detail: letter };
    const allowed = action === 'retrim' ? v.policy.retrim : v.policy.defrag;
    if (!allowed) throw { code: 'blocked', detail: v.policy.blocked ?? action };
    if (v.policy.needsConfirm && !confirmed) throw { code: 'needsConfirm', detail: 'backup' };
    volumeCancel = false;
    const phases: [OptimizePhase, number][] =
      action === 'retrim'
        ? [['retrim', 25]]
        : action === 'defrag'
          ? [['analyze', 10], ['defrag', 60]]
          : [['analyze', 10], ['defrag', 60], ['consolidate', 30]];
    try {
      await steps(letter, action, phases, params().get('fast') ? 20 : 150);
    } finally {
      volumeJob = null;
    }
    if (action !== 'retrim') tidy.add(letter);
    optimized.set(letter, Math.floor(Date.now() / 1000));
  }

  async volumeCancel(): Promise<void> {
    volumeCancel = true;
  }

  async onVolumeProgress(cb: (j: VolumeJob) => void): Promise<() => void> {
    volumeListeners.add(cb);
    return () => volumeListeners.delete(cb);
  }

  async getSettings(): Promise<Settings> {
    const stored = localStorage.getItem(SETTINGS_KEY);
    const base: Settings = defaultSettings();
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
