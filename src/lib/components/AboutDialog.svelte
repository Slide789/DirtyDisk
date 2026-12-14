<script lang="ts">
  import Dialog from './Dialog.svelte';
  import Logo from './Logo.svelte';
  import { app } from '../state.svelte';
  import { t } from '../i18n/index.svelte';
  import mit from '../../../LICENSE?raw';
  import oflChakra from '../../../licenses/OFL-ChakraPetch.txt?raw';
  import oflMono from '../../../licenses/OFL-JetBrainsMono.txt?raw';
  import iscLucide from '../../../licenses/ISC-Lucide.txt?raw';

  const licenses = [
    { name: 'DirtyDisk (MIT)', text: mit },
    { name: 'Chakra Petch (OFL 1.1)', text: oflChakra },
    { name: 'JetBrains Mono (OFL 1.1)', text: oflMono },
    { name: 'Lucide (ISC)', text: iscLucide },
  ];
  let open = $state<string | null>(null);
</script>

<Dialog title={t('about.title')} onclose={() => (app.dialog = null)}>
  <div class="top">
    <Logo size={26} />
    <span class="mono ver">{t('about.version', { v: app.info?.version ?? __APP_VERSION__ })}</span>
  </div>
  <p>{t('about.text')}</p>
  <dl>
    <dt class="label">{t('about.license')}</dt>
    <dd>MIT</dd>
    <dt class="label">{t('about.fonts')}</dt>
    <dd>{t('about.fontLicense')}</dd>
    <dt class="label">{t('about.icons')}</dt>
    <dd>{t('about.iconLicense')}</dd>
  </dl>
  <div class="lic">
    {#each licenses as l (l.name)}
      <button class="btn" aria-expanded={open === l.name} onclick={() => (open = open === l.name ? null : l.name)}>
        {l.name}
      </button>
    {/each}
  </div>
  {#if open}
    <textarea class="text" readonly rows="12" aria-label={open} value={licenses.find((l) => l.name === open)?.text ?? ''}></textarea>
  {/if}
</Dialog>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 16px;
    margin: 4px 0 10px;
  }
  .ver {
    color: var(--muted);
    font-size: 12px;
  }
  p {
    color: var(--table);
    margin: 0 0 12px;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 14px;
    margin: 0 0 12px;
    font-size: 13.5px;
  }
  dd {
    margin: 0;
    color: var(--table);
  }
  .lic {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .btn {
    font-family: var(--mono);
    font-size: 11.5px;
    padding: 4px 9px;
    background: var(--bg);
  }
  .btn[aria-expanded='true'] {
    border-color: var(--accent);
  }
  .text {
    margin: 10px 0 0;
    max-height: 220px;
    overflow: auto;
    background: var(--bg);
    border: 1px solid var(--line);
    padding: 10px;
    font-family: var(--mono);
    font-size: 11px;
    white-space: pre-wrap;
    color: var(--table);
    width: 100%;
    resize: none;
  }
</style>
