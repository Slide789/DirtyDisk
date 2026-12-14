<script lang="ts">
  import { app, scan } from '../state.svelte';
  import { t } from '../i18n/index.svelte';

  let { kind }: { kind: 'loading' | 'error' | 'empty' | 'notElevated' } = $props();
</script>

<div class="screen" role={kind === 'loading' ? 'status' : 'alert'}>
  <div class="stripe band" aria-hidden="true"></div>
  {#if kind === 'loading'}
    <p class="title">{t('screens.loading')}</p>
  {:else if kind === 'error'}
    <h1 class="title">{t('screens.errorTitle')}</h1>
    <p>{t('screens.error', { detail: app.error?.detail ?? '' })}</p>
    <button onclick={() => scan()}>{t('screens.retry')}</button>
  {:else if kind === 'empty'}
    <h1 class="title">{t('screens.noDrivesTitle')}</h1>
    <p>{t('screens.noDrives')}</p>
    <button onclick={() => scan()}>{t('screens.retry')}</button>
  {:else}
    <h1 class="title">{t('screens.notElevatedTitle')}</h1>
    <p>{t('screens.notElevated')}</p>
  {/if}
</div>

<style>
  .screen {
    margin: 64px auto;
    max-width: 560px;
    background: var(--surface);
    border: 1px solid var(--line);
    padding: 0 28px 28px;
  }
  .band {
    height: 12px;
    margin: 0 -28px 22px;
  }
  .title {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 0.06em;
    margin: 0 0 10px;
  }
  p {
    color: var(--table);
    margin: 0 0 18px;
  }
  button {
    font-family: var(--mono);
    font-weight: 700;
    font-size: 12px;
    letter-spacing: 0.08em;
    padding: 8px 14px;
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-chip);
  }
</style>
