<script lang="ts" module>
  // One read test at a time, across all drives, so the state lives here
  // and survives switching drives.
  export const bench = $state({
    disk: null as number | null,
    phase: 'sequential' as 'sequential' | 'random',
    percent: 0,
  });
</script>

<script lang="ts">
  import Gauge from '@lucide/svelte/icons/gauge';
  import Square from '@lucide/svelte/icons/square';
  import Chart from './Chart.svelte';
  import type { BenchResult, DriveReport } from '../types';
  import { t, i18n } from '../i18n/index.svelte';
  import { api } from '../api';
  import { selfTestWatch } from '../state.svelte';

  let { drive }: { drive: DriveReport } = $props();

  type Metric = 'seq' | 'latency';
  const ACCENT = '#F2C230';
  /** Sequential this much slower, or access time this much longer, is worth a note. */
  const SLOW_SEQ = 20;
  const SLOW_LAT = 50;

  let runs = $state<BenchResult[]>([]);
  let loadedFor = $state('');
  let error = $state('');
  let metric = $state<Metric>('seq');

  $effect(() => {
    const identity = drive.identity;
    let cancelled = false;
    error = '';
    void api()
      .then((a) => a.benchmarks(identity))
      .then((r) => {
        if (cancelled) return;
        runs = r;
        loadedFor = identity;
      })
      .catch(() => {
        if (!cancelled) runs = [];
      });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void api()
      .then((a) =>
        a.onBenchmarkProgress((p) => {
          if (bench.disk !== p.diskNumber) return;
          bench.phase = p.phase;
          bench.percent = p.percent;
        }),
      )
      .then((f) => {
        if (gone) f();
        else stop = f;
      });
    return () => {
      gone = true;
      stop?.();
    };
  });

  const runningHere = $derived(bench.disk === drive.diskNumber);
  const selfTestRunning = $derived(drive.selfTest.running != null || selfTestWatch[drive.diskNumber] != null);
  const blocked = $derived(
    selfTestRunning ? t('bench.busySelfTest') : bench.disk != null && !runningHere ? t('bench.busyOther') : '',
  );

  function errText(e: unknown): string {
    const code = (e as { code?: string })?.code;
    const detail = String((e as { detail?: string })?.detail ?? e);
    if (code === 'cancelled') return t('bench.cancelled');
    if (code === 'busy') return detail === 'self_test' ? t('bench.busySelfTest') : t('bench.busyOther');
    if (code === 'notElevated') return t('screens.notElevated');
    if (code === 'unsupported' && detail.includes('too_small')) return t('bench.tooSmall');
    return t('bench.failed', { detail });
  }

  async function start() {
    if (bench.disk != null) return;
    const d = drive;
    error = '';
    bench.disk = d.diskNumber;
    bench.phase = 'sequential';
    bench.percent = 0;
    try {
      const r = await (await api()).benchmarkRun(d.diskNumber, d.identity, d.model);
      if (drive.identity === d.identity) runs = [...runs, r];
    } catch (e) {
      if (drive.identity === d.identity) error = errText(e);
    } finally {
      bench.disk = null;
    }
  }

  async function cancel() {
    await (await api()).benchmarkCancel();
  }

  const nf = (digits: number) =>
    new Intl.NumberFormat(i18n.lang === 'de' ? 'de-DE' : 'en-US', {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    });
  const mbps = (v: number) => `${nf(v >= 100 ? 0 : 1).format(v)} MB/s`;
  const ms = (v: number) => `${nf(v >= 10 ? 1 : 2).format(v)} ms`;
  const iops = (v: number) => t('bench.iopsUnit', { n: nf(0).format(v) });

  function date(ts: number, time = false): string {
    const locale = i18n.lang === 'de' ? 'de-DE' : 'en-GB';
    const d = new Date(ts * 1000);
    return time
      ? d.toLocaleString(locale, { day: '2-digit', month: '2-digit', year: 'numeric', hour: '2-digit', minute: '2-digit' })
      : d.toLocaleDateString(locale, { day: '2-digit', month: '2-digit', year: 'numeric' });
  }

  const latest = $derived(loadedFor === drive.identity ? (runs[runs.length - 1] ?? null) : null);
  const zoneMax = $derived(latest ? Math.max(...latest.zones.map((z) => z.mbps), 1) : 1);

  function median(v: number[]): number {
    const s = [...v].sort((a, b) => a - b);
    const m = Math.floor(s.length / 2);
    return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
  }

  /** Latest run against the median of the first three earlier ones. */
  const compare = $derived.by(() => {
    if (!latest || runs.length < 2) return null;
    const base = runs.slice(0, Math.min(3, runs.length - 1));
    const seq = median(base.map((r) => r.seqMbps));
    const lat = median(base.map((r) => r.randomLatencyMs));
    if (seq <= 0 || lat <= 0) return null;
    const seqPct = Math.round((latest.seqMbps / seq - 1) * 100);
    const latPct = Math.round((latest.randomLatencyMs / lat - 1) * 100);
    return {
      since: base[0].ts,
      seqPct,
      latPct,
      same: Math.abs(seqPct) < 10 && Math.abs(latPct) < 10,
      slow: seqPct <= -SLOW_SEQ || latPct >= SLOW_LAT,
    };
  });

  function change(key: 'seqChange' | 'latChange', pct: number): string {
    const dir =
      key === 'seqChange'
        ? t(pct < 0 ? 'bench.slower' : 'bench.faster')
        : t(pct > 0 ? 'bench.longer' : 'bench.shorter');
    return t(`bench.${key}`, { pct: Math.abs(pct), dir });
  }

  const chart = $derived.by(() => {
    if (runs.length < 2) return null;
    if (metric === 'seq')
      return {
        series: [{ name: t('bench.chartSeq'), color: ACCENT, points: runs.map((r) => [r.ts, r.seqMbps] as [number, number]) }],
        format: (v: number) => (v >= 1000 ? `${nf(1).format(v / 1000)} GB/s` : `${nf(0).format(v)} MB/s`),
      };
    return {
      series: [
        { name: t('bench.chartLatency'), color: ACCENT, points: runs.map((r) => [r.ts, r.randomLatencyMs] as [number, number]) },
      ],
      format: ms,
    };
  });

  const from = $derived.by(() => {
    const first = runs[0]?.ts ?? 0;
    const last = runs[runs.length - 1]?.ts ?? first;
    return first - Math.max(3600, (last - first) * 0.04);
  });
  const to = $derived.by(() => {
    const last = runs[runs.length - 1]?.ts ?? 0;
    return Math.max(last + 3600, Math.floor(Date.now() / 1000));
  });

  function timeFormat(ts: number, long: boolean): string {
    return date(ts, long);
  }
</script>

<section class="bench" aria-labelledby="bench-title">
  <div class="bar">
    <h2 id="bench-title" class="label">{t('bench.title')}</h2>
    {#if latest}<span class="when mono">{t('bench.measured', { date: date(latest.ts, true) })}</span>{/if}
  </div>
  <div class="body">
    {#if runningHere}
      <div class="running" role="status">
        <div class="line">
          <span>{t(`bench.phase.${bench.phase}`)}</span>
          <span class="mono">{bench.percent} %</span>
        </div>
        <div
          class="meter"
          role="progressbar"
          aria-label={t('bench.progress')}
          aria-valuemin="0"
          aria-valuemax="100"
          aria-valuenow={bench.percent}
        >
          <span style:width="{bench.percent}%"></span>
        </div>
        <button class="btn mono" onclick={cancel}>
          <Square size={13} aria-hidden="true" />
          {t('bench.cancel')}
        </button>
      </div>
    {:else}
      {#if !latest}<p class="muted">{t('bench.intro')}</p>{/if}
      <div class="actions">
        <button class="btn mono" onclick={start} disabled={!!blocked} title={blocked || undefined}>
          <Gauge size={13} aria-hidden="true" />
          {latest ? t('bench.again') : t('bench.start')}
        </button>
        {#if blocked}<span class="muted small">{blocked}</span>{/if}
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if latest}
      <div class="tiles">
        <div class="tile">
          <h3 class="label">{t('bench.seq')}</h3>
          <p class="val mono">{mbps(latest.seqMbps)}</p>
        </div>
        <div class="tile">
          <h3 class="label">{t('bench.seqMin')}</h3>
          <p class="val mono">{mbps(latest.seqMinMbps)}</p>
        </div>
        <div class="tile">
          <h3 class="label">{t('bench.iops')}</h3>
          <p class="val mono">{iops(latest.randomIops)}</p>
        </div>
        <div class="tile">
          <h3 class="label">{t('bench.latency')}</h3>
          <p class="val mono">{ms(latest.randomLatencyMs)}</p>
        </div>
      </div>

      <div class="zones">
        <h3 class="label">{t('bench.zones')}</h3>
        <ul>
          {#each latest.zones as z (z.position)}
            <li>
              <span class="zname mono">{t(`bench.zone.${z.position}`)}</span>
              <span class="track"><span class="fill" style:width="{(z.mbps / zoneMax) * 100}%"></span></span>
              <span class="zval mono">{mbps(z.mbps)}</span>
            </li>
          {/each}
        </ul>
      </div>

      {#if compare}
        {#if compare.same}
          <p class="note">{t('bench.same', { date: date(compare.since) })}</p>
        {:else}
          <p class="note" class:warn={compare.slow}>
            {t('bench.compareBase', { date: date(compare.since) })}
            {change('seqChange', compare.seqPct)}, {change('latChange', compare.latPct)}.
            {#if compare.slow}<br />{t('bench.slowWarn')}{/if}
          </p>
        {/if}
      {/if}

      <div class="hist">
        <div class="hbar">
          <h3 class="label">{t('bench.chart')}</h3>
          <span class="muted small mono">{t('bench.runs', { n: runs.length })}</span>
          {#if chart}
            <div class="seg" role="group" aria-label={t('history.metric')}>
              <button class="mono" aria-pressed={metric === 'seq'} onclick={() => (metric = 'seq')}>
                {t('bench.chartSeq')}
              </button>
              <button class="mono" aria-pressed={metric === 'latency'} onclick={() => (metric = 'latency')}>
                {t('bench.chartLatency')}
              </button>
            </div>
          {/if}
        </div>
        {#if chart}
          <Chart
            series={chart.series}
            {from}
            {to}
            format={chart.format}
            zero={true}
            label={t('bench.chartLabel', { metric: chart.series[0].name })}
            {timeFormat}
          />
        {:else}
          <p class="muted">{t('bench.needTwo')}</p>
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .bench {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .bar {
    display: flex;
    align-items: baseline;
    gap: 12px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0 auto 0 0;
    font-weight: 500;
  }
  .when {
    font-size: 11.5px;
    color: var(--muted);
  }
  .body {
    padding: 12px 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .muted {
    color: var(--muted);
    font-size: 13.5px;
    margin: 0;
    max-width: 90ch;
  }
  .small {
    font-size: 12px;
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
    padding: 6px 12px;
    background: var(--bg);
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .running {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .line {
    display: flex;
    justify-content: space-between;
    width: 100%;
    font-size: 14px;
  }
  .meter {
    width: 100%;
    height: 10px;
    background: var(--bg);
    border: 1px solid var(--line);
  }
  .meter span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 0.2s linear;
  }
  .error {
    margin: 0;
    color: var(--bad);
    font-size: 13.5px;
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
  .zones ul {
    list-style: none;
    margin: 6px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .zones li {
    display: grid;
    grid-template-columns: 70px minmax(0, 1fr) 90px;
    gap: 10px;
    align-items: center;
    font-size: 12px;
  }
  .zname {
    color: var(--muted);
  }
  .zval {
    text-align: right;
    color: var(--table);
  }
  .track {
    height: 8px;
    background: var(--bg);
    border: 1px solid var(--line);
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .note {
    margin: 0;
    font-size: 13.5px;
    color: var(--table);
    max-width: 90ch;
  }
  .note.warn {
    padding: 10px 12px;
    border: 1px solid var(--caution);
    color: var(--text);
  }
  .hbar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-bottom: 4px;
  }
  .hbar h3 {
    margin-right: auto;
  }
  .seg {
    display: flex;
  }
  .seg button {
    font-size: 11.5px;
    padding: 3px 9px;
    color: var(--muted);
  }
  .seg button + button {
    border-left: none;
  }
  .seg button:hover {
    color: var(--text);
  }
  .seg button[aria-pressed='true'] {
    background: var(--selected);
    color: var(--text);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
</style>
