// Mirrors the serde model in crates/dirtydisk-core/src/model.rs.

export type Health = 'unknown' | 'good' | 'caution' | 'bad';
export type Media = 'hdd' | 'ssd' | 'unknown';
export type Bus =
  | 'nvme' | 'sata' | 'ata' | 'usb' | 'scsi' | 'sas' | 'raid'
  | 'virtual' | 'spaces' | 'sd' | 'mmc' | 'other';
export type RowStatus = 'ok' | 'info' | 'caution' | 'bad';

export type Value =
  | { unit: 'count'; v: number }
  | { unit: 'hours'; v: number }
  | { unit: 'minutes'; v: number }
  | { unit: 'celsius'; v: number }
  | { unit: 'percent'; v: number }
  | { unit: 'bytes'; v: number }
  | { unit: 'raw'; v: number }
  | { unit: 'flags'; v: number };

export interface AtaDetail {
  current: number;
  worst: number;
  threshold: number | null;
  raw: number;
  rawHex: string;
  flags: number;
  prefailure: boolean;
}

export interface SmartRow {
  key: string;
  id: number | null;
  value: Value | null;
  status: RowStatus;
  ata: AtaDetail | null;
}

export type SmartState =
  | { state: 'available'; source: 'ata' | 'nvme' | 'wmi'; rows: SmartRow[] }
  | { state: 'unavailable'; reason: string };

export type Interface =
  | { kind: 'sata'; currentGbps: number | null; maxGbps: number | null }
  | { kind: 'pcie'; gen: number; width: number }
  | { kind: 'usb' }
  | { kind: 'other' };

export interface Summary {
  temperatureC: number | null;
  temperatureMaxC: number | null;
  temperatureLimitC: number;
  powerOnHours: number | null;
  powerCycles: number | null;
  unsafeShutdowns: number | null;
  bytesWritten: number | null;
  bytesRead: number | null;
  hostWritesRaw: number | null;
  wearUsed: number | null;
  wearSource: string | null;
  reallocated: number | null;
  pending: number | null;
  mediaErrors: number | null;
  temperatureMaxTodayC: number | null;
}

export interface Reason {
  key: string;
  severity: Health;
  params: Record<string, string | number>;
}

export interface Assessment {
  health: Health;
  percent: number | null;
  reasons: Reason[];
  temperature: { celsius: number; limit: number } | null;
}

export interface SelfTestEntry {
  kind: string;
  status: string;
  failed: boolean;
  powerOnHours: number;
  failingLba: number | null;
}

export interface SelfTestInfo {
  supported: boolean;
  protocol: 'ata' | 'nvme' | null;
  shortMinutes: number | null;
  extendedMinutes: number | null;
  running: { kind: string | null; progressPercent: number } | null;
  lastStatus: string | null;
  log: SelfTestEntry[];
  /** Self-tests work, but the drive refuses its self-test log. */
  logUnavailable: boolean;
  /** Answers SMART status but refuses SMART data, as some HDDs do mid-test. */
  busy: boolean;
}

export interface DriveReport {
  id: string;
  diskNumber: number;
  identity: string;
  model: string;
  serial: string;
  firmware: string;
  vendor: string | null;
  capacityBytes: number | null;
  bus: Bus;
  media: Media;
  rpm: number | null;
  formFactor: string | null;
  interface: Interface | null;
  letters: string[];
  features: string[];
  standards: string[];
  logicalSectorSize: number | null;
  physicalSectorSize: number | null;
  protocol: 'ata' | 'nvme' | null;
  transport: string | null;
  smart: SmartState;
  summary: Summary;
  assessment: Assessment;
  selfTest: SelfTestInfo;
  trends: Reason[];
  forecast: Forecast | null;
}

export interface Estimate {
  expected: number;
  earliest: number;
  latest: number | null;
}

export type Forecast =
  | { state: 'tooLittleData'; days: number }
  | {
      state: 'ready';
      days: number;
      wearPerMonth: number | null;
      writesPerDay: number | null;
      wearEnd: Estimate | null;
      tbwEnd: Estimate | null;
      tbwTb: number | null;
    };

export interface ScanReport {
  created: number;
  elevated: boolean;
  demo: boolean;
  drives: DriveReport[];
}

export interface AppInfo {
  version: string;
  demo: boolean;
  elevated: boolean;
  backend: string;
}

/** When one kind of self-test runs (src-tauri/src/schedule.rs). */
export interface TestPlan {
  every: 'off' | 'daily' | 'weekly' | 'monthly';
  /** For weekly: 0 = Monday to 6 = Sunday. */
  weekday: number;
  /** For monthly: 1 to 28. */
  day: number;
  /** Local hour, 0 to 23. */
  hour: number;
  /** Local minute, 0 to 59. */
  minute: number;
}

/** Same defaults as src-tauri/src/settings.rs: planned self-tests off. */
export function defaultSettings(): Settings {
  const off = (): TestPlan => ({ every: 'off', weekday: 6, day: 1, hour: 12, minute: 0 });
  return {
    language: 'auto',
    temperatureUnit: 'c',
    refreshSeconds: 60,
    usbNvmeBridges: false,
    closeToTray: true,
    monitorMinutes: 10,
    notifications: true,
    updateCheck: true,
    shortTest: off(),
    extendedTest: off(),
    selfTestSkip: [],
  };
}

/** Sent when DirtyDisk started planned self-tests on its own. */
export interface ScheduledSelfTest {
  kind: 'short' | 'extended';
  drives: { diskNumber: number; identity: string }[];
}

export interface Settings {
  language: 'auto' | 'de' | 'en';
  temperatureUnit: 'c' | 'f';
  refreshSeconds: number;
  usbNvmeBridges: boolean;
  closeToTray: boolean;
  monitorMinutes: number;
  notifications: boolean;
  updateCheck: boolean;
  shortTest: TestPlan;
  extendedTest: TestPlan;
  /** Drive identities the planned self-tests leave out. */
  selfTestSkip: string[];
}

/** A newer release, found by the update check. */
export interface UpdateInfo {
  version: string;
  current: string;
  notes: string | null;
  /** The portable exe cannot update itself; offer the download page. */
  portable: boolean;
}

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export interface CmdError {
  code: string;
  detail: string;
}

/** One point in a drive's history (crates/dirtydisk-core/src/trend.rs). */
export interface Snapshot {
  ts: number;
  health: Health;
  percent: number | null;
  temperature: number | null;
  wear: number | null;
  reallocated: number | null;
  pending: number | null;
  uncorrectable: number | null;
  mediaErrors: number | null;
  bytesWritten: number | null;
  powerOnHours: number | null;
}

/** One read speed test (crates/dirtydisk-core/src/benchmark.rs). */
export interface BenchResult {
  ts: number;
  /** MB/s, average over the five places. */
  seqMbps: number;
  seqMinMbps: number;
  zones: { position: number; mbps: number }[];
  randomIops: number;
  randomLatencyMs: number;
  randomMaxMs: number;
}

export interface BenchProgress {
  diskNumber: number;
  phase: 'sequential' | 'random';
  percent: number;
}

/** Optimizing volumes (crates/dirtydisk-core/src/optimize.rs). */
export interface VolumeRun {
  ts: number;
  /** `analyze` or an OptimizeAction. */
  kind: string;
  fragmentedPercent: number | null;
  seconds: number;
  outcome: 'ok' | 'cancelled' | 'failed';
}

export interface OptimizePolicy {
  analyze: boolean;
  defrag: boolean;
  retrim: boolean;
  /** fileSystem, badHealth, unknownMedia, multiDisk */
  blocked: string | null;
  /** cautionHealth: allowed after the user confirmed a backup. */
  needsConfirm: string | null;
}

export interface Volume {
  letter: string;
  label: string;
  fileSystem: string;
  sizeBytes: number;
  freeBytes: number;
  serial: string;
  diskNumbers: number[];
  media: Media;
  health: Health;
  policy: OptimizePolicy;
  lastAnalysis: VolumeRun | null;
  lastOptimized: VolumeRun | null;
}

export interface FragFile {
  path: string;
  sizeBytes: number;
  fragments: number;
}

export interface Analysis {
  ts: number;
  letter: string;
  clusterBytes: number;
  totalClusters: number;
  freeClusters: number;
  files: number;
  fragmentedFiles: number;
  fragments: number;
  fragmentedBytes: number;
  fragmentedPercent: number;
  skipped: number;
  /** One character per cell: 0 free, 1 used, 2 fragmented, 3 system. */
  map: string;
  worst: FragFile[];
  seconds: number;
}

export type OptimizeAction = 'defrag' | 'defragConsolidate' | 'retrim';
export type OptimizePhase = 'analyze' | 'defrag' | 'consolidate' | 'retrim' | 'other';

/** The running analysis or optimization (one at a time). */
export interface VolumeJob {
  letter: string;
  /** `analyze` or an OptimizeAction. */
  kind: string;
  phase: OptimizePhase;
  percent: number;
}
