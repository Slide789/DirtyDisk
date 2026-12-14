<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { app, selected } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
  import { api } from '../api';
  import { build, fileName, type ReportFormat } from '../report';
  import type { ScanReport } from '../types';

  let format = $state<ReportFormat>('html');
  let scope = $state<'all' | 'one'>('all');
  let mask = $state(true);
  let msg = $state('');
  let ok = $state(false);

  const source = $derived.by((): ScanReport | null => {
    const r = app.report;
    if (!r) return null;
    const one = selected();
    return scope === 'one' && one ? { ...r, drives: [one] } : r;
  });

  const opts = $derived({
    mask,
    unit: app.settings.temperatureUnit,
    version: app.info?.version ?? __APP_VERSION__,
  });

  const preview = $derived(source && format === 'text' ? build(source, 'text', opts) : '');

  async function save() {
    if (!source) return;
    msg = '';
    try {
      const path = await (await api()).saveReport(fileName(source, format), build(source, format, opts));
      if (path) {
        ok = true;
        msg = t('report.saved', { path });
      }
    } catch (e) {
      ok = false;
      msg = String((e as { detail?: string }).detail ?? e);
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(preview);
      ok = true;
      msg = t('report.copied');
    } catch {
      ok = false;
      msg = t('report.copyFailed');
    }
  }
</script>

<Dialog title={t('report.dialogTitle')} onclose={() => (app.dialog = null)}>
  <div class="grid">
    <span class="label" id="fmt-label">{t('report.format')}</span>
    <div class="seg" role="radiogroup" aria-labelledby="fmt-label">
      {#each ['html', 'text', 'json'] as f (f)}
        <button role="radio" aria-checked={format === f} class:on={format === f} onclick={() => (format = f as ReportFormat)}>
          {t(`report.formats.${f}`)}
        </button>
      {/each}
    </div>
    <span></span>
    <p class="hint">{t(`report.hints.${format}`)}</p>

    <span class="label" id="scope-label">{t('report.scope')}</span>
    <div class="seg" role="radiogroup" aria-labelledby="scope-label">
      {#each ['all', 'one'] as s (s)}
        <button role="radio" aria-checked={scope === s} class:on={scope === s} onclick={() => (scope = s as 'all' | 'one')}>
          {t(`report.scopes.${s}`)}
        </button>
      {/each}
    </div>

    <span class="label">{t('drive.serial')}</span>
    <label class="check"><input type="checkbox" bind:checked={mask} /> {t('settings.exportMask')}</label>
  </div>

  {#if format === 'text'}
    <textarea class="mono" readonly rows="12" aria-label={t('report.preview')}>{preview}</textarea>
  {/if}

  <div class="actions">
    <button class="btn primary mono" onclick={save} disabled={!source}>{t('report.save')}</button>
    {#if format === 'text'}
      <button class="btn mono" onclick={copy}>{t('report.copy')}</button>
    {/if}
  </div>
  {#if msg}<p class="hint" class:ok role="status">{msg}</p>{/if}
</Dialog>

<style>
  .grid {
    display: grid;
    grid-template-columns: 150px 1fr;
    gap: 12px 16px;
    align-items: center;
    margin-bottom: 14px;
  }
  .seg {
    display: inline-flex;
  }
  .seg button {
    font-family: var(--mono);
    font-size: 12.5px;
    padding: 5px 12px;
    background: var(--bg);
  }
  .seg button + button {
    border-left: none;
  }
  .seg button.on {
    background: var(--accent);
    color: var(--on-chip);
    border-color: var(--accent);
    font-weight: 700;
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 14px;
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
  }
  .hint {
    font-size: 12.5px;
    color: var(--muted);
    margin: 0;
  }
  .hint.ok {
    color: var(--good);
    overflow-wrap: anywhere;
  }
  textarea {
    width: 100%;
    background: var(--bg);
    color: var(--table);
    border: 1px solid var(--line);
    font-size: 11.5px;
    padding: 8px;
    resize: vertical;
    white-space: pre;
  }
  .actions {
    display: flex;
    gap: 10px;
    margin: 14px 0 8px;
  }
  .btn {
    font-size: 12px;
    letter-spacing: 0.04em;
    padding: 6px 14px;
    background: var(--bg);
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .btn.primary {
    background: var(--accent);
    color: var(--on-chip);
    border-color: var(--accent);
    font-weight: 700;
  }
</style>
