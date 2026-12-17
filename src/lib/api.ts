// One interface, two implementations: the Tauri commands, or a mock that
// serves the demo data when the UI runs in a normal browser.

import type {
  Analysis,
  AppInfo,
  BenchProgress,
  BenchResult,
  DriveReport,
  ScanReport,
  ScheduledSelfTest,
  Settings,
  Snapshot,
  UpdateInfo,
  UpdateProgress,
  Volume,
  VolumeJob,
  OptimizeAction,
} from './types';

export interface Api {
  appInfo(): Promise<AppInfo>;
  /** `dayStart`: local midnight in Unix seconds, for today's maximum temperature. */
  scan(dayStart: number): Promise<ScanReport>;
  history(identity: string, since: number): Promise<Snapshot[]>;
  getSettings(): Promise<Settings>;
  setSettings(s: Settings): Promise<Settings>;
  exportRaw(mask: boolean): Promise<string | null>;
  readDrive(diskNumber: number): Promise<DriveReport>;
  selfTestStart(diskNumber: number, kind: 'short' | 'extended'): Promise<void>;
  selfTestAbort(diskNumber: number): Promise<void>;
  /** Translated texts for the tray menu and notifications. */
  setNativeStrings(strings: Record<string, string>): Promise<void>;
  setTbw(identity: string, tbwTb: number | null): Promise<void>;
  /** Asks where to save and writes the file. Returns the path or null. */
  saveReport(fileName: string, content: string): Promise<string | null>;
  getAutostart(): Promise<boolean>;
  setAutostart(enabled: boolean): Promise<boolean>;
  /** Scans the background monitor made on its own. */
  onReport(cb: (r: ScanReport) => void): Promise<void>;
  /** Asks GitHub for a newer release; null when up to date. */
  checkUpdate(): Promise<UpdateInfo | null>;
  /** Downloads, verifies and runs the installer. DirtyDisk closes on success. */
  installUpdate(): Promise<void>;
  openReleasePage(): Promise<void>;
  /** Found by the daily check in the background. */
  onUpdate(cb: (u: UpdateInfo) => void): Promise<void>;
  onUpdateProgress(cb: (p: UpdateProgress) => void): Promise<void>;
  /** Self-tests DirtyDisk started on its own, from the plans in the settings. */
  onScheduledSelfTest(cb: (e: ScheduledSelfTest) => void): Promise<void>;
  /** Runs the read test (reads only) and stores the result. */
  benchmarkRun(diskNumber: number, identity: string, model: string): Promise<BenchResult>;
  benchmarkCancel(): Promise<void>;
  /** All read tests of a drive, oldest first. */
  benchmarks(identity: string): Promise<BenchResult[]>;
  /** Returns a function that stops listening. */
  onBenchmarkProgress(cb: (p: BenchProgress) => void): Promise<() => void>;
  /** Volumes with a drive letter, with what the safety rules allow. */
  volumes(): Promise<Volume[]>;
  /** Whether Windows' own weekly optimization is on (null: unknown). */
  optimizeSchedule(): Promise<boolean | null>;
  /** The running analysis or optimization, if any. */
  volumeJob(): Promise<VolumeJob | null>;
  /** The last analysis of a volume in this session. */
  volumeAnalysis(letter: string): Promise<Analysis | null>;
  /** Analyses a volume (reads only). */
  volumeAnalyze(letter: string): Promise<Analysis>;
  /** Lets Windows defragment or retrim a volume. */
  volumeOptimize(letter: string, action: OptimizeAction, confirmed: boolean): Promise<void>;
  volumeCancel(): Promise<void>;
  onVolumeProgress(cb: (j: VolumeJob) => void): Promise<() => void>;
}

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

class TauriApi implements Api {
  private async call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }
  appInfo() {
    return this.call<AppInfo>('app_info');
  }
  scan(dayStart: number) {
    return this.call<ScanReport>('scan', { dayStart });
  }
  history(identity: string, since: number) {
    return this.call<Snapshot[]>('history', { identity, since });
  }
  getSettings() {
    return this.call<Settings>('get_settings');
  }
  setSettings(settings: Settings) {
    return this.call<Settings>('set_settings', { settings });
  }
  exportRaw(mask: boolean) {
    return this.call<string | null>('export_raw', { mask });
  }
  readDrive(diskNumber: number) {
    return this.call<DriveReport>('read_drive', { diskNumber });
  }
  selfTestStart(diskNumber: number, kind: 'short' | 'extended') {
    return this.call<void>('self_test_start', { diskNumber, kind });
  }
  selfTestAbort(diskNumber: number) {
    return this.call<void>('self_test_abort', { diskNumber });
  }
  setNativeStrings(strings: Record<string, string>) {
    return this.call<void>('set_native_strings', { strings });
  }
  setTbw(identity: string, tbwTb: number | null) {
    return this.call<void>('set_tbw', { identity, tbwTb });
  }
  saveReport(fileName: string, content: string) {
    return this.call<string | null>('save_report', { fileName, content });
  }
  getAutostart() {
    return this.call<boolean>('get_autostart');
  }
  setAutostart(enabled: boolean) {
    return this.call<boolean>('set_autostart', { enabled });
  }
  async onReport(cb: (r: ScanReport) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    await listen<ScanReport>('report', (e) => cb(e.payload));
  }
  checkUpdate() {
    return this.call<UpdateInfo | null>('check_update');
  }
  installUpdate() {
    return this.call<void>('install_update');
  }
  openReleasePage() {
    return this.call<void>('open_release_page');
  }
  async onUpdate(cb: (u: UpdateInfo) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    await listen<UpdateInfo>('update', (e) => cb(e.payload));
  }
  async onUpdateProgress(cb: (p: UpdateProgress) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    await listen<UpdateProgress>('update-progress', (e) => cb(e.payload));
  }
  async onScheduledSelfTest(cb: (e: ScheduledSelfTest) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    await listen<ScheduledSelfTest>('scheduled-selftest', (e) => cb(e.payload));
  }
  benchmarkRun(diskNumber: number, identity: string, model: string) {
    return this.call<BenchResult>('benchmark_run', { diskNumber, identity, model });
  }
  benchmarkCancel() {
    return this.call<void>('benchmark_cancel');
  }
  benchmarks(identity: string) {
    return this.call<BenchResult[]>('benchmarks', { identity });
  }
  async onBenchmarkProgress(cb: (p: BenchProgress) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<BenchProgress>('benchmark-progress', (e) => cb(e.payload));
  }
  volumes() {
    return this.call<Volume[]>('volumes');
  }
  optimizeSchedule() {
    return this.call<boolean | null>('optimize_schedule');
  }
  volumeJob() {
    return this.call<VolumeJob | null>('volume_job');
  }
  volumeAnalysis(letter: string) {
    return this.call<Analysis | null>('volume_analysis', { letter });
  }
  volumeAnalyze(letter: string) {
    return this.call<Analysis>('volume_analyze', { letter });
  }
  volumeOptimize(letter: string, action: OptimizeAction, confirmed: boolean) {
    return this.call<void>('volume_optimize', { letter, action, confirmed });
  }
  volumeCancel() {
    return this.call<void>('volume_cancel');
  }
  async onVolumeProgress(cb: (j: VolumeJob) => void) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<VolumeJob>('volume-progress', (e) => cb(e.payload));
  }
}

let instance: Api | null = null;

export async function api(): Promise<Api> {
  if (instance) return instance;
  if (isTauri()) {
    instance = new TauriApi();
  } else {
    const { MockApi } = await import('./mock/mock');
    instance = new MockApi();
  }
  return instance;
}
