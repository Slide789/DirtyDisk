<script lang="ts">
  import StatusChip from './StatusChip.svelte';
  import { app, selected } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
  import { temp } from '../format';

  const drives = $derived(app.report?.drives ?? []);
  const current = $derived(selected());

  let now = $state(Date.now());
  $effect(() => {
    const id = setInterval(() => (now = Date.now()), 15_000);
    return () => clearInterval(id);
  });
  const ago = $derived(app.lastScanAt ? Math.max(0, Math.floor((now - app.lastScanAt) / 60_000)) : -1);

  function keydown(e: KeyboardEvent, index: number) {
    let next = -1;
    if (e.key === 'ArrowDown') next = Math.min(drives.length - 1, index + 1);
    if (e.key === 'ArrowUp') next = Math.max(0, index - 1);
    if (e.key === 'Home') next = 0;
    if (e.key === 'End') next = drives.length - 1;
    if (next >= 0) {
      e.preventDefault();
      app.selectedId = drives[next].id;
      document.getElementById(`card-${drives[next].id}`)?.focus();
    }
  }
</script>

<aside>
  <h2 class="label head">{t('app.drives')} · {drives.length}</h2>
  <div class="list" role="listbox" aria-label={t('app.drives')}>
    {#each drives as d, i (d.id)}
      {@const sel = current?.id === d.id}
      <button
        id="card-{d.id}"
        class="card"
        class:sel
        role="option"
        aria-selected={sel}
        tabindex={sel ? 0 : -1}
        onclick={() => (app.selectedId = d.id)}
        onkeydown={(e) => keydown(e, i)}
      >
        <span class="row1">
          <span class="letter mono">{d.letters[0] ?? '—'}</span>
          <span class="model">{d.model}</span>
        </span>
        <span class="row2 mono">
          <span>{t(`bus.${d.bus}`)}{d.media !== 'unknown' ? ` · ${t(`media.${d.media}`)}` : ''}</span>
          {#if d.summary.temperatureC != null}
            <span>{temp(d.summary.temperatureC, app.settings.temperatureUnit)}</span>
          {/if}
        </span>
        <span class="row3">
          <StatusChip health={d.assessment.health} percent={d.assessment.percent} />
        </span>
      </button>
    {/each}
  </div>
  <div class="foot">
    <div class="stripe band" aria-hidden="true"></div>
    <p class="mono last" aria-live="polite">
      {ago < 0 ? t('app.lastScanNever') : ago === 0 ? t('app.lastScanNow') : t('app.lastScan', { n: ago })}
    </p>
  </div>
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--line);
    min-height: 0;
    background: var(--bg);
  }
  .head {
    margin: 0;
    padding: 14px 16px 10px;
    font-weight: 500;
  }
  .list {
    flex: 1;
    overflow: auto;
    padding: 0 12px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    text-align: left;
    padding: 10px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .card:hover {
    background: var(--selected);
  }
  .card.sel {
    background: var(--selected);
    border-color: var(--accent);
  }
  .row1 {
    display: flex;
    gap: 10px;
    align-items: baseline;
    min-width: 0;
  }
  .letter {
    color: var(--accent);
    font-weight: 700;
    font-size: 14px;
    flex: none;
  }
  .model {
    font-weight: 600;
    font-size: 14px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .row2 {
    display: flex;
    justify-content: space-between;
    font-size: 11.5px;
    color: var(--muted);
  }
  .foot {
    border-top: 1px solid var(--line);
  }
  .band {
    height: 10px;
  }
  .last {
    margin: 0;
    padding: 10px 16px 12px;
    font-size: 11.5px;
    color: var(--muted);
  }
</style>
