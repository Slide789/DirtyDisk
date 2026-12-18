<script lang="ts">
  // The "Optimize" view of one drive: its volumes, the block map of the
  // selected one, and defrag (hard drives) or retrim (SSDs). Windows does
  // the actual work; DirtyDisk checks the drive's health first.
  import ScanSearch from '@lucide/svelte/icons/scan-search';
  import Square from '@lucide/svelte/icons/square';
  import BlockMap from './BlockMap.svelte';
  import SweepMeter from './SweepMeter.svelte';
  import type { DriveReport, OptimizeAction, Volume, VolumeRun } from '../types';
  import { i18n, t } from '../i18n/index.svelte';
  import { bytes, driveLine } from '../format';
  import { selfTestWatch } from '../state.svelte';
  import { bench } from './BenchmarkPanel.svelte';
  import { analyze, cancel, loadVolumes, opt, optimize, volumesOf } from '../optimize.svelte';

  let { drive }: { drive: DriveReport } = $props();

  let selectedLetter = $state<string | null>(null);
  let consolidate = $state(true);
  let backupOk = $state(false);

  $effect(() => {
    void drive.diskNumber;
    void loadVolumes();
  });

  const vols = $derived(volumesOf(drive.diskNumber));
  const vol = $derived(vols.find((v) => v.letter === selectedLetter) ?? vols[0] ?? null);
  const analysis = $derived(vol ? (opt.analyses[vol.letter] ?? null) : null);
  const job = $derived(opt.job);
  const jobHere = $derived(job != null && vol != null && job.letter === vol.letter);
  const error = $derived(vol ? (opt.errors[vol.letter] ?? null) : null);
  const finished = $derived(vol ? (opt.finished[vol.letter] ?? null) : null);

  // A new volume needs its own backup tick.
  $effect(() => {
    void vol?.letter;
    backupOk = false;
  });

  const selfTestRunning = $derived(drive.selfTest.running != null || selfTestWatch[drive.diskNumber] != null);
  /** Why nothing can be started right now, if so. */
  const busy = $derived.by(() => {
    if (job && !jobHere) return t('optimize.busy.otherVolume', { v: job.letter });
    if (bench.disk != null) return t('optimize.busy.benchmark');
    if (selfTestRunning) return t('optimize.busy.self_test');
    return '';
  });

  const locale = $derived(i18n.lang === 'de' ? 'de-DE' : 'en-GB');
  const pct = (v: number) =>
    `${new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(v)} %`;
  const n = (v: number) => new Intl.NumberFormat(locale).format(v);
  function ago(ts: number): string {
    const days = Math.floor((Date.now() / 1000 - ts) / 86_400);
    if (days <= 0) return t('optimize.today');
    return t('optimize.daysAgo', { n: days });
  }
  function fragText(v: Volume): string {
    const a = opt.analyses[v.letter];
    if (a) return pct(a.fragmentedPercent);
    if (v.lastAnalysis?.fragmentedPercent != null) return pct(v.lastAnalysis.fragmentedPercent);
    return v.media === 'ssd' ? t('optimize.notForSsd') : '–';
  }
  function fragClass(v: Volume): string {
    const p = opt.analyses[v.letter]?.fragmentedPercent ?? v.lastAnalysis?.fragmentedPercent;
    if (p == null) return '';
    return p >= 10 ? 'bad' : p >= 3 ? 'caution' : 'good';
  }
  function lastRun(r: VolumeRun | null): string {
    if (!r) return t('optimize.never');
    return `${ago(r.ts)} · ${t(`optimize.kind.${r.kind}`)}`;
  }

  const action = $derived<OptimizeAction | null>(
    !vol ? null : vol.policy.defrag ? (consolidate ? 'defragConsolidate' : 'defrag') : vol.policy.retrim ? 'retrim' : null,
  );
  const needsBackup = $derived(vol?.policy.needsConfirm != null);
  const canStart = $derived(action != null && !job && !busy && (!needsBackup || backupOk));

  function errText(code: string, detail: string): string {
    if (code === 'cancelled') return t('optimize.cancelled');
    if (code === 'busy') return t(`optimize.busy.${detail}`);
    if (code === 'blocked') return t(`optimize.why.${detail}`);
    if (code === 'needsConfirm') return t('optimize.confirmBackup');
    if (code === 'notElevated') return t('screens.notElevated');
    return t('optimize.failed', { detail });
  }

  function start() {
    if (!vol || !action || !canStart) return;
    void optimize(vol.letter, action, backupOk);
  }

  const phaseText = $derived(job ? t(`optimize.phase.${job.phase}`) : '');
  const healthNote = $derived.by(() => {
    if (!vol) return null;
    if (vol.policy.blocked) return { cls: vol.policy.blocked === 'badHealth' ? 'bad' : 'info', text: t(`optimize.why.${vol.policy.blocked}`) };
    if (vol.policy.needsConfirm) return { cls: 'caution', text: t(`optimize.why.${vol.policy.needsConfirm}`) };
    if (vol.media === 'ssd') return { cls: 'info', text: t('optimize.ssdHint') };
    return null;
  });
</script>

<article class="view">
  <div class="head">
    <div class="title">
      <p class="line mono">{driveLine(drive)}</p>
      <h1>{drive.model}</h1>
    </div>
    {#if opt.schedule != null}
      <p class="sched mono">{t(opt.schedule ? 'optimize.scheduleOn' : 'optimize.scheduleOff')}</p>
    {/if}
  </div>

  {#if !opt.loaded}
    <p class="muted">{t('optimize.loading')}</p>
  {:else if vols.length === 0 && opt.errors['*']}
    <p class="note bad">{errText(opt.errors['*'].code, opt.errors['*'].detail)}</p>
  {:else if vols.length === 0}
    <p class="muted">{t('optimize.noVolumes')}</p>
  {:else}
    {#if healthNote}
      <p class="note {healthNote.cls}">{healthNote.text}</p>
    {/if}

    <table class="vols mono">
      <thead>
        <tr>
          <th scope="col">{t('optimize.col.volume')}</th>
          <th scope="col">{t('optimize.col.fs')}</th>
          <th scope="col" class="num">{t('optimize.col.size')}</th>
          <th scope="col" class="num">{t('optimize.col.free')}</th>
          <th scope="col" class="num">{t('optimize.col.fragmented')}</th>
          <th scope="col">{t('optimize.col.last')}</th>
        </tr>
      </thead>
      <tbody>
        {#each vols as v (v.letter)}
          <tr class:sel={v.letter === vol?.letter}>
            <td>
              <button class="pick" onclick={() => (selectedLetter = v.letter)} aria-pressed={v.letter === vol?.letter}>
                <span class="letter">{v.letter}</span> {v.label || t('optimize.noLabel')}
              </button>
            </td>
            <td>{v.fileSystem}</td>
            <td class="num">{bytes(v.sizeBytes)}</td>
            <td class="num">{bytes(v.freeBytes)}</td>
            <td class="num {fragClass(v)}">{fragText(v)}</td>
            <td>{lastRun(v.lastOptimized)}</td>
          </tr>
        {/each}
      </tbody>
    </table>

    {#if vol && (jobHere || finished || error || vol.policy.analyze || action)}
      <section class="panel" aria-label={t('optimize.panel', { v: vol.letter })}>
        {#if jobHere && job}
          <div class="running" role="status">
            <div class="rline">
              <span>{job.kind === 'analyze' ? t('optimize.analyzing') : phaseText}</span>
              <span class="mono">{job.percent} %</span>
            </div>
            <SweepMeter progress={job.percent} label={t('optimize.progress')} />
            <p class="muted">{t(job.kind === 'analyze' ? 'optimize.analyzeHint' : 'optimize.runningHint')}</p>
            <button class="btn mono" onclick={cancel}>
              <Square size={13} aria-hidden="true" />
              {t(job.kind === 'analyze' ? 'optimize.stop' : 'optimize.cancel')}
            </button>
          </div>
        {/if}

        {#if finished && !jobHere}
          {#if finished.ok && finished.action === 'retrim'}
            <p class="note good">{t('optimize.retrimDone')}</p>
          {:else if finished.ok && opt.before[vol.letter] != null && analysis}
            <p class="note good">
              {t('optimize.doneBeforeAfter', { before: pct(opt.before[vol.letter]), after: pct(analysis.fragmentedPercent) })}
            </p>
          {:else if finished.ok}
            <p class="note good">{t('optimize.done')}</p>
          {/if}
        {/if}
        {#if error && !jobHere}
          <p class="note {error.code === 'cancelled' ? 'info' : 'bad'}">{errText(error.code, error.detail)}</p>
        {/if}

        {#if vol.policy.analyze}
          {#if analysis}
            <div class="tiles">
              <div class="tile">
                <h3 class="label">{t('optimize.fragmented')}</h3>
                <p class="val mono {analysis.fragmentedPercent >= 10 ? 'bad' : analysis.fragmentedPercent >= 3 ? 'caution' : 'good'}">
                  {pct(analysis.fragmentedPercent)}
                </p>
              </div>
              <div class="tile">
                <h3 class="label">{t('optimize.fragmentedFiles')}</h3>
                <p class="val mono">{n(analysis.fragmentedFiles)} <span class="of">/ {n(analysis.files)}</span></p>
              </div>
              <div class="tile">
                <h3 class="label">{t('optimize.fragments')}</h3>
                <p class="val mono">{n(analysis.fragments)}</p>
              </div>
              <div class="tile">
                <h3 class="label">{t('optimize.free')}</h3>
                <p class="val mono">{bytes(analysis.freeClusters * analysis.clusterBytes)}</p>
              </div>
            </div>
            <p class="muted small">
              {t(`optimize.recommend.${analysis.fragmentedPercent >= 10 ? 'defrag' : analysis.fragmentedPercent >= 3 ? 'optional' : 'fine'}`)}
              {t('optimize.analyzedAt', { when: new Date(analysis.ts * 1000).toLocaleString(locale, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' }) })}
            </p>
            <BlockMap map={analysis.map} label={t('optimize.mapLabel', { v: vol.letter, pct: pct(analysis.fragmentedPercent) })} />
            {#if analysis.worst.length}
              <details class="worst">
                <summary>{t('optimize.worstTitle')}</summary>
                <ul>
                  {#each analysis.worst.slice(0, 10) as f (f.path)}
                    <li>
                      <span class="path mono" title={f.path}>{f.path}</span>
                      <span class="mono cnt">{t('optimize.pieces', { n: n(f.fragments) })}</span>
                    </li>
                  {/each}
                </ul>
                {#if analysis.skipped > 0}
                  <p class="muted small">{t('optimize.skippedHint', { n: n(analysis.skipped) })}</p>
                {/if}
              </details>
            {/if}
          {:else if !jobHere}
            <p class="muted">{t('optimize.notAnalyzed')}</p>
          {/if}
        {/if}

        {#if !jobHere && (vol.policy.analyze || action)}
          {#if needsBackup && action}
            <label class="check backup">
              <input type="checkbox" bind:checked={backupOk} />
              {t('optimize.confirmBackup')}
            </label>
          {/if}
          <div class="actions">
            {#if vol.policy.analyze}
              <button class="btn mono" onclick={() => vol && analyze(vol.letter)} disabled={!!job || !!busy}>
                <ScanSearch size={14} aria-hidden="true" />
                {analysis ? t('optimize.reanalyze') : t('optimize.analyze')}
              </button>
            {/if}
            {#if action}
              <button class="primary mono" onclick={start} disabled={!canStart}>
                {t(action === 'retrim' ? 'optimize.retrim' : 'optimize.defrag')}
              </button>
            {/if}
            {#if vol.policy.defrag}
              <label class="check">
                <input type="checkbox" bind:checked={consolidate} />
                {t('optimize.consolidate')}
              </label>
            {/if}
          </div>
          {#if busy}
            <p class="muted small">{busy}</p>
          {/if}
        {/if}
      </section>
    {/if}
  {/if}
</article>

<style>
  .view {
    padding: 20px 24px 28px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 1400px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    gap: 24px;
    align-items: flex-end;
  }
  .title {
    min-width: 0;
  }
  .line {
    margin: 0 0 4px;
    color: var(--muted);
    font-size: 12px;
    letter-spacing: 0.04em;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    line-height: 1.1;
    font-weight: 700;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    overflow-wrap: anywhere;
  }
  .sched {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
    text-align: right;
  }
  .muted {
    color: var(--muted);
    font-size: 13.5px;
    margin: 0;
    max-width: 90ch;
  }
  .small {
    font-size: 12.5px;
  }
  .note {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    font-size: 14px;
    max-width: 110ch;
  }
  .note.caution {
    border-color: var(--caution);
  }
  .note.bad {
    border-color: var(--bad);
  }
  .note.good {
    border-color: var(--good);
  }
  .vols {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  .vols th {
    text-align: left;
    font-weight: 400;
    font-size: 11px;
    letter-spacing: 0.08em;
    color: var(--muted);
    padding: 6px 10px;
  }
  .vols td {
    padding: 0 10px;
    height: 40px;
    border-top: 1px solid var(--line);
    color: var(--table);
  }
  .vols tr.sel td {
    background: var(--selected);
    color: var(--text);
  }
  .num {
    text-align: right !important;
  }
  .pick {
    border: none;
    color: inherit;
    font: inherit;
    min-height: 36px;
    text-align: left;
  }
  .pick:hover {
    color: var(--accent);
  }
  .letter {
    color: var(--accent);
    font-weight: 700;
  }
  td.bad,
  .val.bad {
    color: var(--bad);
  }
  td.caution,
  .val.caution {
    color: var(--caution);
  }
  td.good,
  .val.good {
    color: var(--good);
  }
  .panel {
    background: var(--surface);
    border: 1px solid var(--line);
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .running {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .rline {
    display: flex;
    justify-content: space-between;
    width: 100%;
    font-size: 14px;
  }
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .tile {
    border: 1px solid var(--line);
    background: var(--bg);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  h3 {
    margin: 0;
    font-weight: 500;
  }
  .val {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .of {
    font-size: 13px;
    font-weight: 400;
    color: var(--muted);
  }
  .worst summary {
    cursor: pointer;
    font-size: 13.5px;
    color: var(--table);
  }
  .worst ul {
    list-style: none;
    margin: 8px 0;
    padding: 0;
  }
  .worst li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 14px;
    padding: 5px 0;
    border-top: 1px solid var(--line);
    font-size: 12.5px;
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cnt {
    color: var(--bad);
  }
  .actions {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    letter-spacing: 0.04em;
    padding: 0 14px;
    height: 36px;
    background: var(--bg);
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .primary {
    height: 36px;
    padding: 0 18px;
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-chip);
    font-weight: 700;
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .primary:hover:not(:disabled) {
    background: #f6d055;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 14px;
  }
  .check.backup {
    color: var(--text);
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 16px;
    height: 16px;
  }
</style>
