<script lang="ts" module>
  import { FRAMES, PALETTE, SPRITE_H, SPRITE_W } from './cleaner-sprite';
  import { spritePaths } from './spritePaths';
  import JumpScare from './JumpScare.svelte';

  /** One SVG path per colour and frame, built from the pixel rows once. */
  const frames = FRAMES.map((rows) => spritePaths(rows, PALETTE));
  const walkFrames = frames.slice(0, 4);
  const waitFrame = frames[4];

  /** Clicks on the cleaner that set off the easter egg. */
  const SCARE_CLICKS = 10;
  /** A pause longer than this between two clicks starts the count again. */
  const CLICK_GAP_MS = 2500;
</script>

<script lang="ts">
  /**
   * Self-test progress as a floor that a cleaner sweeps. The yellow strip is
   * the real progress. Every few seconds the cleaner (a chubby, bald caretaker
   * with a street broom) walks in from the left and pulls a fresh, bright
   * strip along to the progress edge, then sweeps the dust off the part still
   * to do.
   *
   * The sprite comes from scripts/cleaner-sprite.py and is shown at 2x on
   * whole pixels: four walk frames plus a waiting pose.
   */
  let {
    progress,
    paused = false,
    label,
  }: { progress: number; paused?: boolean; label: string } = $props();

  const p = $derived(Math.max(0, Math.min(100, progress)));

  // Easter egg: click the cleaner ten times and he has had enough.
  let clicks = $state(0);
  let lastClick = 0;
  let scared = $state(false);
  // From the 7th click on he gets twitchy, as a warning.
  const twitchy = $derived(clicks >= SCARE_CLICKS - 3);

  function poke() {
    const now = performance.now();
    clicks = now - lastClick > CLICK_GAP_MS ? 1 : clicks + 1;
    lastClick = now;
    if (clicks >= SCARE_CLICKS) {
      clicks = 0;
      scared = true;
    }
  }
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
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="walker" class:twitchy aria-hidden="true" onclick={poke}>
    <svg
      width={SPRITE_W * 2}
      height={SPRITE_H * 2}
      viewBox="0 0 {SPRITE_W} {SPRITE_H}"
      shape-rendering="crispEdges"
    >
      {#each walkFrames as frame, i (i)}
        <g class="frame walk f{i}">
          {#each frame as part (part.fill)}
            <path fill={part.fill} d={part.d} />
          {/each}
        </g>
      {/each}
      <g class="frame wait">
        {#each waitFrame as part (part.fill)}
          <path fill={part.fill} d={part.d} />
        {/each}
      </g>
    </svg>
    <span class="dust d1"></span>
    <span class="dust d2"></span>
    <span class="dust d3"></span>
  </div>
</div>

{#if scared}
  <JumpScare onclose={() => (scared = false)} />
{/if}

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
    /* The front of the broom sits 66px into the sprite. */
    --tip: 66px;
    position: relative;
    width: 100%;
    height: 78px;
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
    width: 72px;
    height: 68px;
    animation: appear 9s linear infinite;
  }
  .walker svg {
    display: block;
  }
  /* Only the cleaner himself takes clicks (the easter egg), not the dust around him. */
  .walker {
    pointer-events: none;
  }
  .walker svg {
    pointer-events: visiblePainted;
    cursor: pointer;
  }
  .twitchy svg {
    animation: twitch 0.18s steps(2) infinite;
  }
  @keyframes twitch {
    0% {
      transform: translate(-1px, 0);
    }
    100% {
      transform: translate(1px, -1px);
    }
  }

  /* Four walk frames, 0.15 s each; steps(1) keeps the change pixel-sharp. */
  .walk {
    visibility: hidden;
    animation: frame 0.6s steps(1) infinite;
  }
  .f0 {
    animation-delay: -0.6s;
  }
  .f1 {
    animation-delay: -0.45s;
  }
  .f2 {
    animation-delay: -0.3s;
  }
  .f3 {
    animation-delay: -0.15s;
  }
  .wait {
    visibility: hidden;
  }

  .dust {
    position: absolute;
    bottom: 0;
    left: 62px;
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
  @keyframes frame {
    0% {
      visibility: visible;
    }
    25%,
    100% {
      visibility: hidden;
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
  .paused .walk {
    visibility: hidden;
  }
  .paused .wait {
    visibility: visible;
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
    .walk {
      visibility: hidden;
    }
    .wait {
      visibility: visible;
    }
  }
</style>
