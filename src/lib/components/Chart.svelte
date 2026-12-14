<script lang="ts" module>
  export interface Series {
    name: string;
    color: string;
    points: [number, number][];
  }
</script>

<script lang="ts">
  // Small SVG line chart: one y-axis, a time x-axis, a crosshair with a
  // tooltip on hover, and a direct label at the end of each line.

  let {
    series,
    from,
    to,
    format,
    step = false,
    zero = false,
    label,
    timeFormat,
  }: {
    series: Series[];
    from: number;
    to: number;
    format: (v: number) => string;
    /** Draw as steps (counters that only change at a sample). */
    step?: boolean;
    /** Start the y-axis at zero. */
    zero?: boolean;
    label: string;
    timeFormat: (ts: number, long: boolean) => string;
  } = $props();

  const H = 190;
  const PAD = { top: 12, right: 14, bottom: 24, left: 64 };
  let width = $state(600);
  let hoverX = $state<number | null>(null);

  const plotW = $derived(Math.max(50, width - PAD.left - PAD.right - labelRoom()));
  const plotH = H - PAD.top - PAD.bottom;

  function labelRoom(): number {
    return series.length > 1 ? 84 : 0;
  }

  const yDomain = $derived.by(() => {
    let lo = Infinity;
    let hi = -Infinity;
    for (const s of series)
      for (const [, v] of s.points) {
        if (v < lo) lo = v;
        if (v > hi) hi = v;
      }
    if (!isFinite(lo)) return { lo: 0, hi: 1, ticks: [0, 1] };
    if (zero) lo = Math.min(0, lo);
    if (hi === lo) {
      hi = hi + (hi === 0 ? 1 : Math.abs(hi) * 0.1 || 1);
      if (!zero) lo = lo - (hi - lo);
    }
    return nice(lo, hi);
  });

  function nice(lo: number, hi: number) {
    const raw = (hi - lo) / 4;
    const mag = Math.pow(10, Math.floor(Math.log10(raw)));
    const n = raw / mag;
    const stepV = (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * mag;
    const a = Math.floor(lo / stepV) * stepV;
    const b = Math.ceil(hi / stepV) * stepV;
    const ticks: number[] = [];
    for (let v = a; v <= b + stepV / 2; v += stepV) ticks.push(Number(v.toPrecision(12)));
    return { lo: a, hi: b, ticks };
  }

  const x = (ts: number) => PAD.left + ((ts - from) / Math.max(1, to - from)) * plotW;
  const y = (v: number) =>
    PAD.top + plotH - ((v - yDomain.lo) / Math.max(1e-9, yDomain.hi - yDomain.lo)) * plotH;

  function path(points: [number, number][]): string {
    let d = '';
    let prev: [number, number] | null = null;
    for (const p of points) {
      const px = x(p[0]).toFixed(1);
      const py = y(p[1]).toFixed(1);
      if (!prev) d += `M${px},${py}`;
      else if (step) d += `H${px}V${py}`;
      else d += `L${px},${py}`;
      prev = p;
    }
    return d;
  }

  const xTicks = $derived.by(() => {
    const n = Math.max(2, Math.min(6, Math.floor(plotW / 110)));
    return Array.from({ length: n + 1 }, (_, i) => from + ((to - from) * i) / n);
  });

  /** The sample closest to the pointer, per series. */
  const hover = $derived.by(() => {
    if (hoverX == null) return null;
    const ts = from + ((hoverX - PAD.left) / plotW) * (to - from);
    let best: number | null = null;
    for (const s of series)
      for (const [t] of s.points) if (best == null || Math.abs(t - ts) < Math.abs(best - ts)) best = t;
    if (best == null) return null;
    const at = best;
    const values = series.map((s) => {
      let v: number | null = null;
      for (const [t, val] of s.points) {
        if (t <= at) v = val;
        else break;
      }
      return { s, v };
    });
    return { ts: at, values };
  });

  function move(e: PointerEvent) {
    const r = (e.currentTarget as SVGElement).getBoundingClientRect();
    const px = e.clientX - r.left;
    hoverX = px >= PAD.left && px <= PAD.left + plotW ? px : null;
  }

  // End labels for multi-series charts, nudged apart so they do not overlap.
  const endLabels = $derived.by(() => {
    if (series.length < 2) return [];
    const items = series
      .filter((s) => s.points.length)
      .map((s) => ({ s, y: y(s.points[s.points.length - 1][1]) }))
      .sort((a, b) => a.y - b.y);
    for (let i = 1; i < items.length; i++)
      if (items[i].y - items[i - 1].y < 14) items[i].y = items[i - 1].y + 14;
    return items;
  });
</script>

<div class="chart" bind:clientWidth={width}>
  <svg
    {width}
    height={H}
    role="img"
    aria-label={label}
    onpointermove={move}
    onpointerleave={() => (hoverX = null)}
  >
    {#each yDomain.ticks as tv (tv)}
      <line class="grid" x1={PAD.left} x2={PAD.left + plotW} y1={y(tv)} y2={y(tv)} />
      <text class="tick" x={PAD.left - 8} y={y(tv)} dy="0.32em" text-anchor="end">{format(tv)}</text>
    {/each}
    {#each xTicks as tt, i (i)}
      <text
        class="tick"
        x={x(tt)}
        y={H - 6}
        text-anchor={i === 0 ? 'start' : i === xTicks.length - 1 ? 'end' : 'middle'}>{timeFormat(tt, false)}</text
      >
    {/each}
    <line class="axis" x1={PAD.left} x2={PAD.left + plotW} y1={PAD.top + plotH} y2={PAD.top + plotH} />

    {#each series as s (s.name)}
      <path d={path(s.points)} stroke={s.color} />
    {/each}

    {#each endLabels as l (l.s.name)}
      <line class="lead" x1={PAD.left + plotW + 4} x2={PAD.left + plotW + 12} y1={l.y} y2={l.y} stroke={l.s.color} />
      <text class="end" x={PAD.left + plotW + 16} y={l.y} dy="0.32em">{l.s.name}</text>
    {/each}

    {#if hover}
      <line class="cross" x1={x(hover.ts)} x2={x(hover.ts)} y1={PAD.top} y2={PAD.top + plotH} />
      {#each hover.values as hv (hv.s.name)}
        {#if hv.v != null}
          <circle cx={x(hover.ts)} cy={y(hv.v)} r="4" fill={hv.s.color} />
        {/if}
      {/each}
    {/if}
  </svg>
  {#if hover}
    <div
      class="tip mono"
      style:left="{Math.min(x(hover.ts) + 12, width - 190)}px"
      style:top="{PAD.top}px"
    >
      <div class="when">{timeFormat(hover.ts, true)}</div>
      {#each hover.values as hv (hv.s.name)}
        <div class="row">
          <span class="key" style:background={hv.s.color}></span>
          {#if series.length > 1}<span>{hv.s.name}</span>{/if}
          <b>{hv.v == null ? '–' : format(hv.v)}</b>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .chart {
    position: relative;
    width: 100%;
  }
  svg {
    display: block;
    touch-action: none;
  }
  path {
    fill: none;
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .grid {
    stroke: var(--line);
    stroke-width: 1;
  }
  .axis {
    stroke: var(--muted);
    stroke-width: 1;
    opacity: 0.6;
  }
  .tick {
    fill: var(--muted);
    font-family: var(--mono);
    font-size: 11px;
  }
  .end {
    fill: var(--table);
    font-family: var(--mono);
    font-size: 11px;
  }
  .lead {
    stroke-width: 2;
  }
  .cross {
    stroke: var(--muted);
    stroke-width: 1;
  }
  circle {
    stroke: var(--surface);
    stroke-width: 2;
  }
  .tip {
    position: absolute;
    pointer-events: none;
    background: var(--bg);
    border: 1px solid var(--line);
    padding: 6px 8px;
    font-size: 12px;
    min-width: 150px;
    color: var(--text);
  }
  .when {
    color: var(--muted);
    margin-bottom: 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .row b {
    margin-left: auto;
    font-weight: 500;
  }
  .key {
    width: 10px;
    height: 2px;
    display: inline-block;
  }
</style>
