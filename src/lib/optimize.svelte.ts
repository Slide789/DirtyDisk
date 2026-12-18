// State of the "Optimize" view. Only one analysis or optimization runs at a
// time across all volumes, so it lives here and survives switching drives
// and views.

import { api } from './api';
import type { Analysis, CmdError, OptimizeAction, Volume, VolumeJob } from './types';

export const opt = $state({
  volumes: [] as Volume[],
  loaded: false,
  /** Windows' own weekly optimization: on, off or unknown. */
  schedule: null as boolean | null,
  job: null as VolumeJob | null,
  /** Analyses of this session, by letter. */
  analyses: {} as Record<string, Analysis>,
  /** Fragmented share before the last defrag, by letter, for "before → after". */
  before: {} as Record<string, number>,
  /** Last error or note, by letter. */
  errors: {} as Record<string, CmdError>,
  /** Last finished optimization of this session, by letter. */
  finished: {} as Record<string, { action: OptimizeAction; ok: boolean }>,
});

function asError(e: unknown): CmdError {
  if (e && typeof e === 'object' && 'code' in e) return e as CmdError;
  return { code: 'internal', detail: String(e) };
}

let listening = false;

/** Loads volumes, the Windows schedule and a running job. */
export async function loadVolumes() {
  const a = await api();
  if (!listening) {
    listening = true;
    await a.onVolumeProgress((j) => {
      opt.job = j;
    });
    opt.job = await a.volumeJob().catch(() => null);
    void a
      .optimizeSchedule()
      .then((s) => (opt.schedule = s))
      .catch(() => {});
  }
  try {
    opt.volumes = await a.volumes();
    delete opt.errors['*'];
    for (const v of opt.volumes) {
      if (opt.analyses[v.letter]) continue;
      const known = await a.volumeAnalysis(v.letter).catch(() => null);
      if (known) opt.analyses[v.letter] = known;
    }
  } catch (e) {
    opt.errors['*'] = asError(e);
  } finally {
    opt.loaded = true;
  }
}

export function volumesOf(diskNumber: number): Volume[] {
  return opt.volumes.filter((v) => v.diskNumbers.includes(diskNumber));
}

export async function analyze(letter: string) {
  if (opt.job) return;
  delete opt.errors[letter];
  opt.job = { letter, kind: 'analyze', phase: 'analyze', percent: 0 };
  try {
    opt.analyses[letter] = await (await api()).volumeAnalyze(letter);
  } catch (e) {
    opt.errors[letter] = asError(e);
  } finally {
    opt.job = null;
  }
  await loadVolumes();
}

export async function optimize(letter: string, action: OptimizeAction, confirmed: boolean) {
  if (opt.job) return;
  delete opt.errors[letter];
  delete opt.finished[letter];
  const before = opt.analyses[letter]?.fragmentedPercent;
  opt.job = { letter, kind: action, phase: action === 'retrim' ? 'retrim' : 'analyze', percent: 0 };
  let ok = false;
  try {
    await (await api()).volumeOptimize(letter, action, confirmed);
    ok = true;
  } catch (e) {
    opt.errors[letter] = asError(e);
  } finally {
    opt.job = null;
  }
  opt.finished[letter] = { action, ok };
  await loadVolumes();
  // After a defrag, show how it looks now.
  if (ok && action !== 'retrim') {
    if (before != null) opt.before[letter] = before;
    await analyze(letter);
  }
}

export async function cancel() {
  await (await api()).volumeCancel();
}
