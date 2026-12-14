<script lang="ts">
  import type { DriveReport, Estimate } from '../types';
  import { t, i18n } from '../i18n/index.svelte';
  import { bytes, num } from '../format';
  import { api } from '../api';
  import { scan } from '../state.svelte';

  let { drive }: { drive: DriveReport } = $props();
  const f = $derived(drive.forecast);
  let tbwInput = $state('');
  let msg = $state('');

  $effect(() => {
    tbwInput = f && f.state === 'ready' && f.tbwTb != null ? String(f.tbwTb) : '';
  });

  function month(ts: number): string {
    return new Date(ts * 1000).toLocaleDateString(i18n.lang === 'de' ? 'de-DE' : 'en-GB', {
      month: 'long',
      year: 'numeric',
    });
  }

  function range(e: Estimate): string {
    if (e.latest != null && month(e.earliest) === month(e.latest)) return '';
    const latest = e.latest == null ? t('forecast.open') : month(e.latest);
    return t('forecast.range', { earliest: month(e.earliest), latest });
  }

  async function saveTbw(e: SubmitEvent) {
    e.preventDefault();
    msg = '';
    const v = tbwInput.trim() === '' ? null : Number(tbwInput.replace(',', '.'));
    if (v != null && !(v > 0)) {
      msg = t('forecast.tbwInvalid');
      return;
    }
    try {
      await (await api()).setTbw(drive.identity, v);
      await scan();
    } catch (err) {
      msg = String((err as { detail?: string }).detail ?? err);
    }
  }
</script>

{#if f}
  <section class="forecast" aria-labelledby="forecast-title">
    <div class="bar">
      <h2 id="forecast-title" class="label">{t('forecast.title')}</h2>
    </div>
    <div class="body">
      {#if f.state === 'tooLittleData'}
        <p class="muted">{t('forecast.tooLittle', { days: num(Math.floor(f.days)) })}</p>
      {:else}
        <dl>
          {#if f.wearPerMonth != null}
            <div>
              <dt class="label">{t('forecast.wearRate')}</dt>
              <dd class="mono">{t('forecast.perMonth', { v: num(Math.round(f.wearPerMonth * 10) / 10) })}</dd>
            </div>
          {/if}
          {#if f.writesPerDay != null}
            <div>
              <dt class="label">{t('forecast.writeRate')}</dt>
              <dd class="mono">{t('forecast.perDay', { v: bytes(f.writesPerDay) })}</dd>
            </div>
          {/if}
          <div>
            <dt class="label">{t('forecast.basis')}</dt>
            <dd class="mono">{t('forecast.days', { n: num(Math.floor(f.days)) })}</dd>
          </div>
        </dl>
        {#if f.wearEnd}
          <p class="est">
            {t('forecast.wearEnd')}: <b>{month(f.wearEnd.expected)}</b>
            <span class="muted">{range(f.wearEnd)}</span>
          </p>
        {:else if f.wearPerMonth != null}
          <p class="muted">{t('forecast.noWear')}</p>
        {/if}
        {#if f.tbwEnd}
          <p class="est">
            {t('forecast.tbwEnd', { tbw: num(f.tbwTb ?? 0) })}: <b>{month(f.tbwEnd.expected)}</b>
            <span class="muted">{range(f.tbwEnd)}</span>
          </p>
        {/if}
        <form class="tbw" onsubmit={saveTbw}>
          <label for="tbw-{drive.id}">{t('forecast.tbwLabel')}</label>
          <input id="tbw-{drive.id}" class="mono" inputmode="decimal" bind:value={tbwInput} placeholder="600" />
          <span class="muted">TB</span>
          <button class="btn mono" type="submit">{t('forecast.tbwSave')}</button>
        </form>
        {#if msg}<p class="error" role="alert">{msg}</p>{/if}
        <p class="note">{t('forecast.note')}</p>
      {/if}
    </div>
  </section>
{/if}

<style>
  .forecast {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .bar {
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0;
    font-weight: 500;
  }
  .body {
    padding: 12px 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 32px;
    margin: 0;
  }
  dl div {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  dd {
    margin: 0;
    font-size: 13px;
    color: var(--table);
  }
  .est {
    margin: 0;
    font-size: 14.5px;
  }
  .est b {
    color: var(--accent);
    font-weight: 600;
  }
  .est .muted {
    margin-left: 6px;
  }
  .muted {
    color: var(--muted);
    font-size: 13px;
    margin: 0;
  }
  .tbw {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    flex-wrap: wrap;
  }
  .tbw input {
    width: 90px;
    font-size: 13px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    padding: 4px 6px;
  }
  .btn {
    font-size: 12px;
    padding: 4px 10px;
    background: var(--bg);
  }
  .btn:hover {
    border-color: var(--accent);
  }
  .note {
    margin: 0;
    font-size: 12.5px;
    color: var(--muted);
  }
  .error {
    margin: 0;
    color: var(--bad);
    font-size: 13px;
  }
</style>
