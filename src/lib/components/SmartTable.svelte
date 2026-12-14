<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down';
  import type { SmartRow } from '../types';
  import { t, attrText } from '../i18n/index.svelte';
  import { value } from '../format';
  import { app } from '../state.svelte';

  let { rows, source }: { rows: SmartRow[]; source: string } = $props();
  let details = $state(false);
  const ata = $derived(source === 'ata');

  function name(r: SmartRow): string {
    if (r.key === 'nvme.tempSensor' && r.id != null) return t('table.sensor', { n: r.id });
    return attrText(r.key).name;
  }
</script>

<section class="smart" aria-labelledby="smart-title">
  <div class="bar">
    <h2 id="smart-title" class="label">{t('table.title')}</h2>
    {#if ata}
      <button class="toggle mono" onclick={() => (details = !details)} aria-expanded={details} aria-controls="smart-table">
        {details ? t('table.hideDetails') : t('table.details')}
        <ChevronDown size={14} aria-hidden="true" style={details ? 'transform: rotate(180deg)' : ''} />
      </button>
    {/if}
  </div>
  <div class="scroll">
    <table id="smart-table" class:details>
      <thead>
        <tr>
          {#if ata && details}<th class="num">{t('table.id')}</th>{/if}
          <th>{t('table.attribute')}</th>
          <th class="num">{t('table.value')}</th>
          {#if ata && details}
            <th class="num">{t('table.current')}</th>
            <th class="num">{t('table.worst')}</th>
            <th class="num">{t('table.threshold')}</th>
            <th class="num">{t('table.raw')}</th>
          {/if}
          <th>{t('table.status')}</th>
          <th>{t('table.meaning')}</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as r, i (r.key + (r.id ?? '') + i)}
          <tr class="s-{r.status}">
            {#if ata && details}
              <td class="num mono">{r.id != null ? r.id.toString(16).toUpperCase().padStart(2, '0') : ''}</td>
            {/if}
            <td class="name">{name(r)}</td>
            <td class="num mono">{value(r.value, app.settings.temperatureUnit)}</td>
            {#if ata && details}
              <td class="num mono">{r.ata?.current ?? ''}</td>
              <td class="num mono">{r.ata?.worst ?? ''}</td>
              <td class="num mono">{r.ata?.threshold ?? '–'}</td>
              <td class="num mono raw">{r.ata?.rawHex ?? ''}</td>
            {/if}
            <td><span class="chip c-{r.status}">{t(`rowStatus.${r.status}`)}</span></td>
            <td class="desc">{attrText(r.key).desc}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>

<style>
  .smart {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0;
    font-weight: 500;
  }
  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    padding: 3px 8px;
    color: var(--text);
  }
  .toggle:hover {
    border-color: var(--accent);
  }
  .scroll {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
    color: var(--table);
  }
  th {
    font-family: var(--mono);
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.08em;
    color: var(--muted);
    text-align: left;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
  }
  td {
    padding: 7px 12px;
    border-bottom: 1px solid var(--line);
    vertical-align: top;
  }
  tbody tr:last-child td {
    border-bottom: none;
  }
  .num {
    text-align: right;
    white-space: nowrap;
  }
  .name {
    color: var(--text);
    font-weight: 500;
    white-space: nowrap;
  }
  .desc {
    font-size: 12.5px;
    min-width: 240px;
  }
  table.details .name {
    white-space: normal;
    min-width: 150px;
  }
  .raw {
    font-size: 12px;
  }
  tr.s-caution .name,
  tr.s-bad .name {
    color: var(--text);
  }
  tr.s-caution {
    background: rgba(240, 138, 36, 0.07);
  }
  tr.s-bad {
    background: rgba(229, 83, 61, 0.1);
  }
  .chip.c-ok {
    background: transparent;
    color: var(--good);
    border: 1px solid var(--line);
  }
</style>
