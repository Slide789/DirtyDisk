<script lang="ts">
  import Chart, { type Series } from './Chart.svelte';
  import type { DriveReport, Snapshot } from '../types';
  import { t, i18n } from '../i18n/index.svelte';
  import { api } from '../api';
  import { bytes, num, temp } from '../format';
  import { app } from '../state.svelte';

  let { drive }: { drive: DriveReport } = $props();

  type Metric = 'temperature' | 'wear' | 'sectors' | 'written';
  type Range = 'day' | 'week' | 'month' | 'all';
  const ACCENT = '#F2C230';
  const RANGES: Record<Range, number> = { day: 86_400, week: 7 * 86_400, month: 30 * 86_400, all: 0 };

  let metric = $state<Metric>('temperature');
  let range = $state<Range>('week');
  let points = $state<Snapshot[]>([]);
  let loadedFor = $state('');

  // Reload when the drive, the range or the scan changes.
  $effect(() => {
    const identity = drive.identity;
    const r = range;
    void app.scanCount;
    const now = Math.floor(Date.now() / 1000);
    const since = r === 'all' ? 0 : now - RANGES[r];
    let cancelled = false;
    void api()
      .then((a) => a.history(identity, since))
      .then((p) => {
        if (cancelled) return;
        points = p;
        loadedFor = identity;
      })
      .catch(() => {
        if (!cancelled) points = [];
      });
    return () => {
      cancelled = true;
    };
  });

  const has = (f: (s: Snapshot) => number | null) => points.some((p) => f(p) != null);

  const metrics = $derived.by(() => {
    const m: Metric[] = [];
    if (has((p) => p.temperature)) m.push('temperature');
    if (drive.media === 'ssd' && has((p) => p.wear)) m.push('wear');
    if (has((p) => p.reallocated) || has((p) => p.pending)) m.push('sectors');
    if (has((p) => p.bytesWritten)) m.push('written');
    return m;
  });

  const active = $derived(metrics.includes(metric) ? metric : (metrics[0] ?? null));

  function pick(f: (s: Snapshot) => number | null): [number, number][] {
    const out: [number, number][] = [];
    for (const p of points) {
      const v = f(p);
      if (v != null) out.push([p.ts, v]);
    }
    return out;
  }

  const unit = $derived(app.settings.temperatureUnit);

  const chart = $derived.by(() => {
    switch (active) {
      case 'temperature':
        return {
          series: [{ name: t('history.temperature'), color: ACCENT, points: pick((p) => p.temperature) }],
          format: (v: number) => temp(Math.round(v), unit),
          step: false,
          zero: false,
        };
      case 'wear':
        return {
          series: [{ name: t('history.wear'), color: ACCENT, points: pick((p) => p.wear) }],
          format: (v: number) => `${num(v)} %`,
          step: true,
          zero: true,
        };
      case 'sectors':
        return {
          series: [
            { name: t('history.reallocated'), color: '#C08E16', points: pick((p) => p.reallocated) },
            { name: t('history.pending'), color: '#4FA3D9', points: pick((p) => p.pending) },
          ].filter((s) => s.points.length) as Series[],
          format: (v: number) => num(v),
          step: true,
          zero: true,
        };
      case 'written':
        return {
          series: [{ name: t('history.written'), color: ACCENT, points: pick((p) => p.bytesWritten) }],
          format: (v: number) => bytes(v),
          step: false,
          zero: false,
        };
      default:
        return null;
    }
  });

  const now = $derived(Math.floor((app.lastScanAt || Date.now()) / 1000));
  const from = $derived.by(() => {
    if (range !== 'all') return now - RANGES[range];
    const first = points[0]?.ts;
    return first != null && first < now - 3600 ? first : now - 86_400;
  });

  function timeFormat(ts: number, long: boolean): string {
    const locale = i18n.lang === 'de' ? 'de-DE' : 'en-GB';
    const d = new Date(ts * 1000);
    if (long)
      return d.toLocaleString(locale, { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
    if (range === 'day') return d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    return d.toLocaleDateString(locale, { day: '2-digit', month: '2-digit' });
  }

  /** Plain summary for screen readers: first, lowest, highest and latest value. */
  const summary = $derived.by(() => {
    if (!chart) return '';
    return chart.series
      .map((s) => {
        const vs = s.points.map((p) => p[1]);
        if (!vs.length) return '';
        return t('history.srSummary', {
          name: s.name,
          first: chart.format(vs[0]),
          min: chart.format(Math.min(...vs)),
          max: chart.format(Math.max(...vs)),
          last: chart.format(vs[vs.length - 1]),
        });
      })
      .join(' ');
  });

  const enough = $derived(chart != null && chart.series.some((s) => s.points.length >= 2));
</script>

<section class="history" aria-labelledby="history-title">
  <div class="bar">
    <h2 id="history-title" class="label">{t('history.title')}</h2>
    {#if metrics.length}
      <div class="seg" role="group" aria-label={t('history.metric')}>
        {#each metrics as m (m)}
          <button class="mono" aria-pressed={active === m} onclick={() => (metric = m)}>{t(`history.${m}`)}</button>
        {/each}
      </div>
    {/if}
    <div class="seg" role="group" aria-label={t('history.range')}>
      {#each Object.keys(RANGES) as r (r)}
        <button class="mono" aria-pressed={range === r} onclick={() => (range = r as Range)}>
          {t(`history.ranges.${r}`)}
        </button>
      {/each}
    </div>
  </div>
  <div class="body">
    {#if chart && enough && loadedFor === drive.identity}
      {#if chart.series.length > 1}
        <ul class="legend mono" aria-hidden="true">
          {#each chart.series as s (s.name)}
            <li><span class="key" style:background={s.color}></span>{s.name}</li>
          {/each}
        </ul>
      {/if}
      <Chart
        series={chart.series}
        {from}
        to={now}
        format={chart.format}
        step={chart.step}
        zero={chart.zero}
        label={t('history.chartLabel', { metric: t(`history.${active}`), range: t(`history.ranges.${range}`) })}
        {timeFormat}
      />
      <p class="sr-only">{summary}</p>
    {:else}
      <p class="empty">{t('history.empty')}</p>
    {/if}
  </div>
</section>

<style>
  .history {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0 auto 0 0;
    font-weight: 500;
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
  .body {
    padding: 10px 14px 8px;
  }
  .legend {
    list-style: none;
    margin: 0 0 4px;
    padding: 0;
    display: flex;
    gap: 16px;
    font-size: 11.5px;
    color: var(--table);
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .key {
    width: 14px;
    height: 2px;
    display: inline-block;
  }
  .empty {
    color: var(--muted);
    font-size: 13px;
    margin: 18px 0;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
