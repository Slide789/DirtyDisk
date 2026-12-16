<script lang="ts" module>
  import { CHARGE_FRAMES, CHARGE_H, CHARGE_W, PALETTE } from './cleaner-sprite';
  import { spritePaths } from './spritePaths';

  const frames = CHARGE_FRAMES.map((rows) => spritePaths(rows, PALETTE));

  /** Timeline in seconds: the run up, the hit, then the fade out. */
  const RUN = 1.5;
  const STRIDE = 0.13;
  const TOTAL = 2.75;

  /** Moves the overlay to <body>, so no transformed parent clips the fixed position. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  /** Footsteps that get louder, then a scream. Made on the spot, no sound files. */
  function playSound(): AudioContext | null {
    const Ctx = window.AudioContext;
    if (!Ctx) return null;
    const ac = new Ctx();
    const out = ac.createGain();
    out.gain.value = 0.6;
    out.connect(ac.destination);
    const t0 = ac.currentTime + 0.05;

    const steps = Math.floor(RUN / STRIDE);
    for (let i = 0; i < steps; i++) {
      const t = t0 + i * STRIDE;
      const o = ac.createOscillator();
      const g = ac.createGain();
      o.frequency.setValueAtTime(110, t);
      o.frequency.exponentialRampToValueAtTime(38, t + 0.11);
      const v = 0.08 + 0.6 * (i / steps) ** 2;
      g.gain.setValueAtTime(v, t);
      g.gain.exponentialRampToValueAtTime(0.001, t + 0.12);
      o.connect(g).connect(out);
      o.start(t);
      o.stop(t + 0.13);
    }

    const hit = t0 + RUN;
    // the scream: two detuned saws with a fast wobble
    for (const [base, detune] of [
      [540, 0],
      [810, 14],
    ]) {
      const o = ac.createOscillator();
      o.type = 'sawtooth';
      o.detune.value = detune;
      o.frequency.setValueAtTime(base * 0.7, hit);
      o.frequency.exponentialRampToValueAtTime(base, hit + 0.08);
      o.frequency.exponentialRampToValueAtTime(base * 0.55, hit + 0.8);
      const lfo = ac.createOscillator();
      const depth = ac.createGain();
      lfo.frequency.value = 23;
      depth.gain.value = base * 0.06;
      lfo.connect(depth).connect(o.frequency);
      const g = ac.createGain();
      g.gain.setValueAtTime(0.0001, hit);
      g.gain.exponentialRampToValueAtTime(0.16, hit + 0.03);
      g.gain.setValueAtTime(0.16, hit + 0.45);
      g.gain.exponentialRampToValueAtTime(0.001, hit + 0.85);
      o.connect(g).connect(out);
      o.start(hit);
      lfo.start(hit);
      o.stop(hit + 0.9);
      lfo.stop(hit + 0.9);
    }
    // a burst of noise and a thud for the hit itself
    const len = Math.floor(ac.sampleRate * 0.5);
    const buf = ac.createBuffer(1, len, ac.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < len; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / len) ** 2;
    const noise = ac.createBufferSource();
    noise.buffer = buf;
    const bp = ac.createBiquadFilter();
    bp.type = 'bandpass';
    bp.frequency.value = 1800;
    const ng = ac.createGain();
    ng.gain.value = 0.5;
    noise.connect(bp).connect(ng).connect(out);
    noise.start(hit);
    const thud = ac.createOscillator();
    const tg = ac.createGain();
    thud.frequency.setValueAtTime(70, hit);
    thud.frequency.exponentialRampToValueAtTime(30, hit + 0.3);
    tg.gain.setValueAtTime(0.9, hit);
    tg.gain.exponentialRampToValueAtTime(0.001, hit + 0.35);
    thud.connect(tg).connect(out);
    thud.start(hit);
    thud.stop(hit + 0.4);
    return ac;
  }
</script>

<script lang="ts">
  /**
   * Easter egg: the cleaner from the self-test bar has been clicked once too
   * often. He turns around and runs straight at the screen, broom raised.
   * A click or Esc ends it early; it also ends by itself after a few seconds.
   */
  let { onclose }: { onclose: () => void } = $props();

  const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  $effect(() => {
    const ac = calm ? null : playSound();
    const timer = setTimeout(onclose, (calm ? 1.6 : TOTAL) * 1000);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onclose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('keydown', onKey);
      ac?.close();
    };
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="scare"
  class:calm
  use:portal
  onclick={onclose}
  aria-hidden="true"
  style:--run="{RUN}s"
  style:--stride="{STRIDE}s"
  style:--total="{TOTAL}s"
>
  <div class="runner">
    <svg
      viewBox="0 0 {CHARGE_W} {CHARGE_H}"
      shape-rendering="crispEdges"
      preserveAspectRatio="xMidYMid meet"
    >
      {#each frames as frame, i (i)}
        <g class="stride s{i}">
          {#each frame as part (part.fill)}
            <path fill={part.fill} d={part.d} />
          {/each}
        </g>
      {/each}
    </svg>
  </div>
  <div class="flash"></div>
</div>

<style>
  .scare {
    position: fixed;
    inset: 0;
    z-index: 10000;
    overflow: hidden;
    cursor: pointer;
    background: radial-gradient(ellipse at 50% 45%, #1c1812 0%, #050403 70%);
    animation:
      dark 0.15s ease-out both,
      shake 0.08s linear var(--run) 5,
      out 0.3s ease-in calc(var(--total) - 0.3s) forwards;
  }

  /* The face (about a third down the sprite) ends up in the middle of the screen. */
  .runner {
    position: absolute;
    left: 50%;
    top: 50%;
    height: 200vh;
    aspect-ratio: 44 / 54;
    transform-origin: 50% 32%;
    translate: -50% -32%;
    animation:
      approach var(--run) cubic-bezier(0.7, 0, 0.95, 0.5) both,
      sway calc(var(--stride) * 2) steps(1) infinite;
  }
  .runner svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .stride {
    visibility: hidden;
    animation: stride calc(var(--stride) * 2) steps(1) infinite;
  }
  .s1 {
    animation-delay: calc(var(--stride) * -1);
  }

  .flash {
    position: absolute;
    inset: 0;
    background: #c0201a;
    mix-blend-mode: multiply;
    opacity: 0;
    animation: flash 0.5s ease-out var(--run) forwards;
  }

  @keyframes dark {
    from {
      opacity: 0;
    }
  }
  @keyframes out {
    to {
      opacity: 0;
    }
  }
  @keyframes approach {
    0% {
      scale: 0.035;
      filter: brightness(0.35);
    }
    60% {
      filter: brightness(0.8);
    }
    100% {
      scale: 1;
      filter: brightness(1);
    }
  }
  /* Steps: left, right, left... and the camera follows a little. */
  @keyframes sway {
    0% {
      rotate: -1.5deg;
    }
    50% {
      rotate: 1.5deg;
    }
  }
  @keyframes stride {
    0% {
      visibility: visible;
    }
    50%,
    100% {
      visibility: hidden;
    }
  }
  @keyframes shake {
    0% {
      transform: translate(0, 0);
    }
    25% {
      transform: translate(-14px, 9px);
    }
    50% {
      transform: translate(12px, -11px);
    }
    75% {
      transform: translate(-9px, -6px);
    }
    100% {
      transform: translate(0, 0);
    }
  }
  @keyframes flash {
    0% {
      opacity: 0.95;
    }
    100% {
      opacity: 0;
    }
  }

  /* Reduced motion: no run, no shake, no flash, no sound. He just stands there, close. */
  .calm,
  .calm * {
    animation: none !important;
  }
  .calm {
    animation: out 0.3s ease-in 1.3s forwards !important;
  }
  .calm .runner {
    height: 140vh;
  }
  .calm .s0 {
    visibility: visible;
  }
</style>
