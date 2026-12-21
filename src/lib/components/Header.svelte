<script lang="ts">
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';
  import Settings from '@lucide/svelte/icons/settings';
  import FileText from '@lucide/svelte/icons/file-text';
  import Download from '@lucide/svelte/icons/download';
  import HeartPulse from '@lucide/svelte/icons/heart-pulse';
  import LayoutGrid from '@lucide/svelte/icons/layout-grid';
  import Logo from './Logo.svelte';
  import { app, scan } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
</script>

<header>
  <Logo />
  <span class="ver mono">v{app.info?.version ?? __APP_VERSION__}</span>
  {#if app.info?.demo}
    <span class="demo mono">{t('app.demo')}</span>
  {/if}
  <nav class="tabs" aria-label={t('app.views')}>
    <button class="tab" class:on={app.view === 'health'} aria-current={app.view === 'health' ? 'page' : undefined} onclick={() => (app.view = 'health')}>
      <HeartPulse size={15} strokeWidth={2.25} aria-hidden="true" />
      <span>{t('app.tab.health')}</span>
    </button>
    <button class="tab" class:on={app.view === 'optimize'} aria-current={app.view === 'optimize' ? 'page' : undefined} onclick={() => (app.view = 'optimize')}>
      <LayoutGrid size={15} strokeWidth={2.25} aria-hidden="true" />
      <span>{t('app.tab.optimize')}</span>
    </button>
  </nav>
  {#if app.update}
    <button class="upd" onclick={() => (app.dialog = 'update')}>
      <Download size={13} strokeWidth={2.25} aria-hidden="true" />
      <span>{t('update.badge', { version: app.update.version })}</span>
    </button>
  {/if}
  <span class="grow"></span>
  <button class="rescan" onclick={() => scan()} disabled={app.scanning} aria-busy={app.scanning}>
    <RefreshCw size={15} strokeWidth={2.25} class={app.scanning ? 'spin' : ''} aria-hidden="true" />
    <span>{app.scanning ? t('app.scanning') : t('app.rescan')}</span>
  </button>
  <button
    class="icon"
    onclick={() => (app.dialog = 'report')}
    disabled={!app.report}
    aria-label={t('report.open')}
    title={t('report.open')}
  >
    <FileText size={17} aria-hidden="true" />
  </button>
  <button class="icon" onclick={() => (app.dialog = 'settings')} aria-label={t('app.settings')} title={t('app.settings')}>
    <Settings size={17} aria-hidden="true" />
  </button>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 14px;
    height: 48px;
    padding: 0 12px 0 16px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  .ver {
    color: var(--muted);
    font-size: 12px;
  }
  .demo {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    border: 1px solid var(--accent);
    color: var(--accent);
    padding: 1px 6px;
  }
  .upd {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 24px;
    padding: 0 9px;
    background: transparent;
    border: 1px solid var(--accent);
    color: var(--accent);
    font-family: var(--mono);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
  }
  .upd:hover {
    background: var(--accent);
    color: var(--on-chip);
  }
  .grow {
    flex: 1;
  }
  .tabs {
    display: flex;
    align-self: stretch;
    margin-left: 18px;
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 0 16px;
    border: 0;
    border-bottom: 3px solid transparent;
    background: none;
    color: var(--muted);
    font-family: var(--mono);
    font-weight: 700;
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.on {
    color: var(--accent);
    border-bottom-color: var(--accent);
  }
  .rescan {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 32px;
    padding: 0 14px;
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-chip);
    font-family: var(--mono);
    font-weight: 700;
    font-size: 12px;
    letter-spacing: 0.08em;
  }
  .rescan:hover:not(:disabled) {
    background: #f6d055;
  }
  .icon {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    color: var(--text);
  }
  .icon:hover {
    background: var(--selected);
  }
  :global(.spin) {
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    :global(.spin) {
      animation: none;
    }
  }
</style>
