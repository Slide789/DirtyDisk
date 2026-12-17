<script lang="ts">
  import { onMount } from 'svelte';
  import Header from './lib/components/Header.svelte';
  import DriveList from './lib/components/DriveList.svelte';
  import DriveView from './lib/components/DriveView.svelte';
  import OptimizeView from './lib/components/OptimizeView.svelte';
  import StateScreen from './lib/components/StateScreen.svelte';
  import SettingsDialog from './lib/components/SettingsDialog.svelte';
  import AboutDialog from './lib/components/AboutDialog.svelte';
  import ReportDialog from './lib/components/ReportDialog.svelte';
  import UpdateDialog from './lib/components/UpdateDialog.svelte';
  import { app, init, selected } from './lib/state.svelte';
  import { t } from './lib/i18n/index.svelte';

  onMount(() => {
    void init();
  });

  const drive = $derived(selected());
  const empty = $derived(app.phase === 'ready' && app.report?.drives.length === 0);
  const notElevated = $derived(app.info !== null && !app.info.elevated);
</script>

<a class="skip sr-only" href="#main">{t('app.skip')}</a>
<div class="shell">
  <Header />
  <div class="body">
    <DriveList />
    <main id="main" tabindex="-1">
      {#if app.phase === 'loading'}
        <StateScreen kind="loading" />
      {:else if app.phase === 'error'}
        <StateScreen kind="error" />
      {:else if notElevated && (!app.report || app.report.drives.every((d) => d.smart.state === 'unavailable'))}
        <StateScreen kind="notElevated" />
      {:else if empty}
        <StateScreen kind="empty" />
      {:else if drive}
        {#key drive.id}
          {#if app.view === 'optimize'}
            <OptimizeView {drive} />
          {:else}
            <DriveView {drive} />
          {/if}
        {/key}
      {/if}
    </main>
  </div>
</div>

{#if app.dialog === 'settings'}
  <SettingsDialog />
{:else if app.dialog === 'about'}
  <AboutDialog />
{:else if app.dialog === 'report'}
  <ReportDialog />
{:else if app.dialog === 'update'}
  <UpdateDialog />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-rows: 48px 1fr;
    height: 100vh;
    min-width: 1000px;
    min-height: 680px;
  }
  .body {
    display: grid;
    grid-template-columns: 280px 1fr;
    min-height: 0;
  }
  main {
    overflow: auto;
    min-height: 0;
    outline: none;
  }
  .skip:focus {
    position: fixed;
    top: 8px;
    left: 8px;
    width: auto;
    height: auto;
    clip: auto;
    z-index: 10;
    background: var(--accent);
    color: var(--on-chip);
    padding: 6px 10px;
  }
</style>
