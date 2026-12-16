<script lang="ts">
  import Dialog from './Dialog.svelte';
  import { app } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
  import { api } from '../api';

  const u = $derived(app.update);
  let installing = $state(false);
  let pct = $state<number | null>(null);
  let error = $state('');

  $effect(() => {
    void api().then((a) =>
      a.onUpdateProgress((p) => {
        pct = p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null;
      }),
    );
  });

  async function install() {
    installing = true;
    error = '';
    pct = 0;
    try {
      // On success the installer closes DirtyDisk; nothing comes back.
      await (await api()).installUpdate();
    } catch (e) {
      error = t('update.failed', { detail: String((e as { detail?: string }).detail ?? e) });
      installing = false;
    }
  }

  async function openPage() {
    await (await api()).openReleasePage().catch(() => {});
  }

  function close() {
    if (!installing) app.dialog = null;
  }
</script>

<Dialog title={t('update.title')} onclose={close}>
  {#if u}
    <p class="lead">{t('update.available', { version: u.version, current: u.current })}</p>
    {#if u.notes}
      <span class="label">{t('update.notes')}</span>
      <pre class="notes">{u.notes}</pre>
    {/if}
    {#if u.portable}
      <p class="hint">{t('update.portable')}</p>
      <div class="foot">
        <button class="btn" onclick={close}>{t('update.later')}</button>
        <button class="btn primary" onclick={openPage}>{t('update.openPage')}</button>
      </div>
    {:else}
      <p class="hint">{t('update.installHint')}</p>
      {#if installing}
        <div class="bar" role="progressbar" aria-label={t('update.progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
          <div class="fill" class:indet={pct == null} style:width={pct == null ? '30%' : `${pct}%`}></div>
        </div>
        <p class="hint mono" role="status">{pct == null ? t('update.downloading') : t('update.downloadingPct', { pct })}</p>
      {/if}
      {#if error}<p class="hint err" role="alert">{error}</p>{/if}
      <div class="foot">
        <button class="btn" onclick={close} disabled={installing}>{t('update.later')}</button>
        <button class="btn primary" onclick={install} disabled={installing}>{t('update.install')}</button>
      </div>
    {/if}
  {/if}
</Dialog>

<style>
  .lead {
    margin: 2px 0 12px;
    color: var(--text);
  }
  .label {
    display: block;
    margin-bottom: 4px;
  }
  .notes {
    margin: 0 0 12px;
    max-height: 220px;
    overflow: auto;
    background: var(--bg);
    border: 1px solid var(--line);
    padding: 10px;
    font-family: var(--mono);
    font-size: 11.5px;
    white-space: pre-wrap;
    color: var(--table);
  }
  .hint {
    font-size: 12.5px;
    color: var(--muted);
    margin: 0 0 10px;
  }
  .hint.err {
    color: var(--bad);
  }
  .bar {
    height: 8px;
    background: var(--bg);
    border: 1px solid var(--line);
    margin: 4px 0 6px;
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--accent);
    transition: width 0.15s linear;
  }
  .fill.indet {
    animation: slide 1.2s ease-in-out infinite;
  }
  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(330%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .fill.indet {
      animation: none;
    }
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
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
  .btn.primary {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-chip);
    font-weight: 700;
  }
</style>
