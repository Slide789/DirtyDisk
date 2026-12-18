<script lang="ts">
  import Dialog from './Dialog.svelte';
  import SelfTestPlanner from './SelfTestPlanner.svelte';
  import { app, saveSettings } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
  import { api } from '../api';
  import type { Settings } from '../types';

  let draft = $state<Settings>({ ...app.settings });
  let mask = $state(true);
  let exportMsg = $state('');
  let busy = $state(false);
  let autostart = $state(false);
  let autostartMsg = $state('');

  $effect(() => {
    void api()
      .then((a) => a.getAutostart())
      .then((v) => (autostart = v))
      .catch(() => {});
  });

  async function toggleAutostart(on: boolean) {
    autostartMsg = '';
    try {
      autostart = await (await api()).setAutostart(on);
    } catch (e) {
      autostart = !on;
      autostartMsg = t('settings.autostartFailed', { detail: String((e as { detail?: string }).detail ?? e) });
    }
  }

  async function commit(patch: Partial<Settings>) {
    draft = { ...draft, ...patch };
    await saveSettings(draft);
  }

  async function exportRaw() {
    busy = true;
    exportMsg = '';
    try {
      const path = await (await api()).exportRaw(mask);
      if (path) exportMsg = t('settings.exported', { path });
    } catch (e) {
      exportMsg = String((e as { detail?: string }).detail ?? e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={t('settings.title')} onclose={() => (app.dialog = null)}>
  <div class="grid">
    <label for="lang" class="label">{t('settings.language')}</label>
    <select id="lang" value={draft.language} onchange={(e) => commit({ language: e.currentTarget.value as Settings['language'] })}>
      <option value="auto">{t('settings.languageAuto')}</option>
      <option value="de">Deutsch</option>
      <option value="en">English</option>
    </select>

    <span class="label" id="unit-label">{t('settings.temperature')}</span>
    <div class="seg" role="radiogroup" aria-labelledby="unit-label">
      {#each ['c', 'f'] as u (u)}
        <button
          role="radio"
          aria-checked={draft.temperatureUnit === u}
          class:on={draft.temperatureUnit === u}
          onclick={() => commit({ temperatureUnit: u as 'c' | 'f' })}
        >{u === 'c' ? t('settings.celsius') : t('settings.fahrenheit')}</button>
      {/each}
    </div>

    <label for="refresh" class="label">{t('settings.refresh')}</label>
    <div>
      <select id="refresh" value={String(draft.refreshSeconds)} onchange={(e) => commit({ refreshSeconds: Number(e.currentTarget.value) })}>
        <option value="0">{t('settings.refreshOff')}</option>
        {#each [30, 60, 120, 300, 600] as n (n)}
          <option value={String(n)}>{t('settings.refreshEvery', { n })}</option>
        {/each}
      </select>
      <p class="hint">{t('settings.refreshHint')}</p>
    </div>

    <span class="label">{t('settings.background')}</span>
    <div class="stack">
      <label class="check">
        <input type="checkbox" checked={draft.closeToTray} onchange={(e) => commit({ closeToTray: e.currentTarget.checked })} />
        {t('settings.closeToTray')}
      </label>
      <div class="row">
        <label for="monitor">{t('settings.monitor')}</label>
        <select id="monitor" value={String(draft.monitorMinutes)} onchange={(e) => commit({ monitorMinutes: Number(e.currentTarget.value) })}>
          <option value="0">{t('settings.refreshOff')}</option>
          {#each [5, 10, 30, 60] as n (n)}
            <option value={String(n)}>{t('settings.monitorEvery', { n })}</option>
          {/each}
        </select>
      </div>
      <label class="check">
        <input type="checkbox" checked={draft.notifications} onchange={(e) => commit({ notifications: e.currentTarget.checked })} />
        {t('settings.notifications')}
      </label>
      <label class="check">
        <input type="checkbox" checked={autostart} onchange={(e) => toggleAutostart(e.currentTarget.checked)} />
        {t('settings.autostart')}
      </label>
      <p class="hint">{t('settings.backgroundHint')}</p>
      {#if autostartMsg}<p class="hint err" role="alert">{autostartMsg}</p>{/if}
    </div>

    <span class="label">{t('settings.selfTests')}</span>
    <SelfTestPlanner {draft} {commit} />

    <span class="label">{t('settings.usb')}</span>
    <div>
      <label class="check">
        <input type="checkbox" checked={draft.usbNvmeBridges} onchange={(e) => commit({ usbNvmeBridges: e.currentTarget.checked })} />
        {t('settings.usbBridges')}
      </label>
      <p class="hint">{t('settings.usbBridgesHint')}</p>
    </div>

    <span class="label">{t('settings.updates')}</span>
    <div>
      <label class="check">
        <input type="checkbox" checked={draft.updateCheck} onchange={(e) => commit({ updateCheck: e.currentTarget.checked })} />
        {t('settings.updateCheck')}
      </label>
      <p class="hint">{t('settings.updateCheckHint')}</p>
    </div>

    <span class="label">{t('settings.diagnostics')}</span>
    <div>
      <div class="row">
        <button class="btn" onclick={exportRaw} disabled={busy}>{t('settings.export')}</button>
        <label class="check"><input type="checkbox" bind:checked={mask} /> {t('settings.exportMask')}</label>
      </div>
      <p class="hint">{t('settings.exportHint')}</p>
      {#if exportMsg}<p class="hint ok" role="status">{exportMsg}</p>{/if}
    </div>
  </div>
  <div class="foot">
    <button class="btn" onclick={() => (app.dialog = 'about')}>{t('settings.about')}</button>
  </div>
</Dialog>

<style>
  .grid {
    display: grid;
    grid-template-columns: 150px 1fr;
    gap: 14px 16px;
    align-items: start;
  }
  .grid > .label {
    padding-top: 7px;
  }
  select {
    font: inherit;
    font-size: 14px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    padding: 5px 8px;
    min-width: 220px;
  }
  .seg {
    display: inline-flex;
  }
  .seg button {
    font-family: var(--mono);
    padding: 5px 14px;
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
    padding-top: 5px;
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
  }
  .hint {
    font-size: 12.5px;
    color: var(--muted);
    margin: 4px 0 0;
  }
  .stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .stack select {
    min-width: 160px;
  }
  .stack .row label {
    font-size: 14px;
  }
  .hint.err {
    color: var(--bad);
  }
  .hint.ok {
    color: var(--good);
    overflow-wrap: anywhere;
  }
  .row {
    display: flex;
    gap: 14px;
    align-items: center;
    flex-wrap: wrap;
  }
  .btn {
    font-family: var(--mono);
    font-size: 12px;
    letter-spacing: 0.04em;
    padding: 6px 12px;
    background: var(--bg);
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .foot {
    margin-top: 18px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
</style>
