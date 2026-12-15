// Remembers, per drive, when DirtyDisk started a self-test and whether the
// drive got stuck afterwards. Some hard drives (seen on a WD5000AAKX) refuse
// SMART reads after their self-test until the PC is switched off completely.
// Kept in the WebView's localStorage: losing it only loses a hint.

const PREFIX = 'dirtydisk.selftest.';

interface Entry {
  /** When DirtyDisk last started a test (ms). */
  startedAt?: number;
  kind?: 'short' | 'extended';
  /** The drive stayed busy far longer than its test should take. */
  hung?: boolean;
}

function read(identity: string): Entry {
  try {
    return JSON.parse(localStorage.getItem(PREFIX + identity) ?? '{}') as Entry;
  } catch {
    return {};
  }
}

function write(identity: string, e: Entry) {
  try {
    localStorage.setItem(PREFIX + identity, JSON.stringify(e));
  } catch {
    // Storage full or disabled: the hint is optional.
  }
}

export function noteStarted(identity: string, kind: 'short' | 'extended') {
  write(identity, { ...read(identity), startedAt: Date.now(), kind });
}

export function noteHung(identity: string) {
  const e = read(identity);
  if (!e.hung) write(identity, { ...e, hung: true });
}

export function hungBefore(identity: string): boolean {
  return read(identity).hung === true;
}

/** The test DirtyDisk last started on this drive, if any. */
export function lastStart(identity: string): { at: number; kind: 'short' | 'extended' } | null {
  const e = read(identity);
  return e.startedAt && e.kind ? { at: e.startedAt, kind: e.kind } : null;
}
