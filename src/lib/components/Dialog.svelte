<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import type { Snippet } from 'svelte';
  import { t } from '../i18n/index.svelte';

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
  let dlg: HTMLDialogElement;

  $effect(() => {
    dlg.showModal();
    return () => dlg.close();
  });
</script>

<dialog
  bind:this={dlg}
  aria-labelledby="dlg-title"
  oncancel={(e) => {
    e.preventDefault();
    onclose();
  }}
>
  <div class="stripe band" aria-hidden="true"></div>
  <div class="head">
    <h2 id="dlg-title">{title}</h2>
    <button class="x" onclick={onclose} aria-label={t('settings.close')}><X size={16} aria-hidden="true" /></button>
  </div>
  <div class="content">
    {@render children()}
  </div>
</dialog>

<style>
  dialog {
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--line);
    padding: 0;
    width: 560px;
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 80px);
  }
  dialog::backdrop {
    background: rgba(10, 9, 6, 0.72);
  }
  .band {
    height: 8px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 14px 18px 6px;
  }
  h2 {
    margin: 0;
    font-size: 16px;
    letter-spacing: 0.1em;
  }
  .x {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
  }
  .content {
    padding: 6px 18px 18px;
  }
</style>
