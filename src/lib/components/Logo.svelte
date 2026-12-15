<script lang="ts">
  // Sector map on a 16-unit grid: use multiples of 16 for `size` so the pixels stay sharp.
  let { size = 16 }: { size?: number } = $props();
  const cells = [1, 6, 11].flatMap((y) => [1, 6, 11].map((x) => ({ x, y })));
</script>

<span class="logo">
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    shape-rendering="crispEdges"
    aria-hidden="true"
  >
    <rect width="16" height="16" fill="var(--bg)" />
    {#each cells as c, i (i)}
      {#if i === 8}
        <rect x={c.x} y={c.y} width="4" height="4" fill="var(--accent)" />
      {:else if i === 5}
        <rect x={c.x + 0.5} y={c.y + 0.5} width="3" height="3" fill="none" stroke="#4a443a" />
      {:else}
        <rect x={c.x} y={c.y} width="4" height="4" fill="var(--text)" />
      {/if}
    {/each}
  </svg>
  <span class="word">DIRTYDISK</span>
</span>

<style>
  .logo {
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }
  svg {
    display: block;
    flex: none;
  }
  .word {
    font-family: var(--font);
    font-weight: 700;
    letter-spacing: 0.14em;
    font-size: 16px;
  }
</style>
