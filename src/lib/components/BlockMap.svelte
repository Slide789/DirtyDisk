<script lang="ts">
  // The block map: the volume from start (top left) to end (bottom right),
  // one cell per slice of clusters, coloured by what lies there.
  import { t } from '../i18n/index.svelte';

  let { map, label }: { map: string; label: string } = $props();

  const KINDS = ['free', 'used', 'fragmented', 'system'] as const;
  const cells = $derived(Array.from(map, (c) => KINDS[Number(c)] ?? 'free'));
</script>

<div class="wrap">
  <div class="grid" role="img" aria-label={label}>
    {#each cells as kind, i (i)}
      <i class={kind}></i>
    {/each}
  </div>
  <ul class="legend mono">
    {#each KINDS as kind (kind)}
      <li><i class={kind} aria-hidden="true"></i>{t(`optimize.legend.${kind}`)}</li>
    {/each}
  </ul>
</div>

<style>
  .wrap {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, 10px);
    gap: 2px;
  }
  i {
    display: block;
    width: 10px;
    height: 10px;
  }
  .free {
    background: var(--map-free);
  }
  .used {
    background: var(--map-used);
  }
  .fragmented {
    background: var(--bad);
  }
  .system {
    background: var(--map-system);
  }
  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    font-size: 12px;
    color: var(--table);
  }
  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .legend .free {
    outline: 1px solid var(--line);
  }
</style>
