<script lang="ts">
  /**
   * Self-test progress as a floor that a small cleaner sweeps. The yellow
   * strip is the real progress. Every few seconds the cleaner walks in from
   * the left and pulls a fresh, bright strip along to the progress edge,
   * then sweeps the dust off the part still to do.
   *
   * The sprite is drawn on a whole-pixel grid (like the logo) and shown at 3x.
   */
  let {
    progress,
    paused = false,
    label,
  }: { progress: number; paused?: boolean; label: string } = $props();

  const p = $derived(Math.max(0, Math.min(100, progress)));
</script>

<div
  class="sweep"
  class:paused
  style:--p={p}
  role="progressbar"
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={p}
  aria-label={label}
>
  <div class="floor">
    <div class="clean"></div>
    <div class="fresh"></div>
  </div>
  <div class="walker" aria-hidden="true">
    <svg width="54" height="48" viewBox="0 0 18 16" shape-rendering="crispEdges">
      <!-- cap -->
      <rect x="3" y="0" width="5" height="2" fill="var(--accent)" />
      <rect x="8" y="1" width="2" height="1" fill="var(--accent)" />
      <!-- head -->
      <rect x="3" y="2" width="5" height="4" fill="var(--text)" />
      <rect x="3" y="2" width="1" height="2" fill="var(--muted)" />
      <rect x="6" y="3" width="1" height="1" fill="var(--bg)" />
      <!-- body -->
      <rect x="3" y="6" width="5" height="5" fill="var(--muted)" />
      <rect x="4" y="6" width="1" height="2" fill="var(--text)" />
      <rect x="6" y="6" width="1" height="2" fill="var(--text)" />
      <!-- legs, two frames -->
      <g class="legs a">
        <rect x="3" y="11" width="2" height="4" fill="#4a443a" />
        <rect x="6" y="11" width="2" height="4" fill="#4a443a" />
        <rect x="3" y="15" width="2" height="1" fill="var(--text)" />
        <rect x="6" y="15" width="3" height="1" fill="var(--text)" />
      </g>
      <g class="legs b">
        <rect x="4" y="11" width="2" height="4" fill="#4a443a" />
        <rect x="5" y="11" width="2" height="3" fill="#4a443a" />
        <rect x="2" y="14" width="3" height="1" fill="#4a443a" />
        <rect x="2" y="15" width="2" height="1" fill="var(--text)" />
        <rect x="6" y="15" width="3" height="1" fill="var(--text)" />
      </g>
      <!-- broom, two frames: pulled back and pushed forward -->
      <g class="broom a">
        <rect x="7" y="8" width="2" height="1" fill="var(--text)" />
        <rect x="9" y="8" width="1" height="2" fill="var(--caution)" />
        <rect x="10" y="10" width="1" height="2" fill="var(--caution)" />
        <rect x="11" y="12" width="1" height="2" fill="var(--caution)" />
        <rect x="10" y="14" width="4" height="2" fill="var(--accent)" />
      </g>
      <g class="broom b">
        <rect x="7" y="8" width="3" height="1" fill="var(--text)" />
        <rect x="10" y="8" width="1" height="1" fill="var(--caution)" />
        <rect x="11" y="9" width="1" height="1" fill="var(--caution)" />
        <rect x="12" y="10" width="1" height="1" fill="var(--caution)" />
        <rect x="13" y="11" width="1" height="2" fill="var(--caution)" />
        <rect x="14" y="13" width="1" height="1" fill="var(--caution)" />
        <rect x="13" y="14" width="5" height="2" fill="var(--accent)" />
      </g>
    </svg>
    <span class="dust d1"></span>
    <span class="dust d2"></span>
    <span class="dust d3"></span>
  </div>
</div>

<style>
  @property --p {
    syntax: '<number>';
    inherits: true;
    initial-value: 0;
  }
  @property --walk {
    syntax: '<number>';
    inherits: true;
    initial-value: 1;
  }

  .sweep {
    --edge: calc(var(--p) * 1%);
    /* The walker's broom tip sits 51px into the sprite. */
    --tip: 51px;
    position: relative;
    width: 100%;
    height: 58px;
    /* A new reading walks the cleaner over instead of teleporting him. */
    transition: --p 2.4s linear;
    animation: walk 9s linear infinite;
  }

  .floor {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 10px;
    border: 1px solid var(--line);
    /* Not yet cleaned: dust specks on the dark floor. */
    background-color: var(--bg);
    background-image:
      radial-gradient(circle, #5a5246 0.9px, transparent 1.3px),
      radial-gradient(circle, #3e392f 1.2px, transparent 1.7px);
    background-size:
      9px 5px,
      13px 8px;
    background-position:
      0 0,
      5px 3px;
    overflow: hidden;
  }
  .clean,
  .fresh {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
  }
  .clean {
    width: var(--edge);
    background: color-mix(in srgb, var(--accent) 55%, var(--bg));
  }
  .fresh {
    width: calc(var(--edge) * var(--walk));
    background: linear-gradient(to bottom, #fbe08a 0 2px, var(--accent) 2px);
    animation: fresh 9s linear infinite;
  }

  .walker {
    position: absolute;
    bottom: 9px;
    left: max(0px, calc(var(--edge) * var(--walk) - var(--tip)));
    width: 54px;
    height: 48px;
    animation: appear 9s linear infinite;
  }
  .walker svg {
    display: block;
  }

  /* Legs shuffle and the broom swishes all the time; steps() keeps it pixel-like. */
  .legs.b,
  .broom.b {
    visibility: hidden;
  }
  .legs.a {
    animation: frame-a 0.36s steps(1) infinite;
  }
  .legs.b {
    animation: frame-b 0.36s steps(1) infinite;
  }
  .broom.a {
    animation: frame-a 0.5s steps(1) infinite;
  }
  .broom.b {
    animation: frame-b 0.5s steps(1) infinite;
  }

  .dust {
    position: absolute;
    bottom: 0;
    left: 50px;
    width: 3px;
    height: 3px;
    background: var(--muted);
    opacity: 0;
    animation: dust 1s ease-out infinite;
  }
  .d2 {
    width: 2px;
    height: 2px;
    animation-delay: 0.33s;
  }
  .d3 {
    background: #5a5246;
    animation-delay: 0.66s;
  }

  /* Walk in from the left (0 → 40 %), sweep at the edge, then vanish. */
  @keyframes walk {
    0% {
      --walk: 0;
    }
    40% {
      --walk: 1;
    }
    100% {
      --walk: 1;
    }
  }
  @keyframes appear {
    0% {
      opacity: 0;
    }
    5%,
    88% {
      opacity: 1;
    }
    95%,
    100% {
      opacity: 0;
    }
  }
  /* The freshly pulled strip settles back into the plain progress colour. */
  @keyframes fresh {
    0%,
    86% {
      opacity: 1;
    }
    100% {
      opacity: 0;
    }
  }
  @keyframes frame-a {
    0% {
      visibility: visible;
    }
    50% {
      visibility: hidden;
    }
  }
  @keyframes frame-b {
    0% {
      visibility: hidden;
    }
    50% {
      visibility: visible;
    }
  }
  @keyframes dust {
    0% {
      opacity: 0.9;
      transform: translate(0, 0);
    }
    100% {
      opacity: 0;
      transform: translate(18px, -16px);
    }
  }
  .d2 {
    animation-name: dust-low;
  }
  @keyframes dust-low {
    0% {
      opacity: 0.9;
      transform: translate(0, 0);
    }
    100% {
      opacity: 0;
      transform: translate(24px, -6px);
    }
  }

  /* The drive is not answering: the cleaner waits at the edge, leaning on the broom. */
  .paused,
  .paused * {
    animation: none !important;
  }
  .paused .fresh {
    opacity: 0;
  }
  .paused .dust {
    display: none;
  }

  @media (prefers-reduced-motion: reduce) {
    .sweep,
    .sweep * {
      animation: none !important;
      transition: none !important;
    }
    .fresh {
      opacity: 0;
    }
    .dust {
      display: none;
    }
  }
</style>
