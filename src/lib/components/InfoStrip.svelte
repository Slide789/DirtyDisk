<script lang="ts">
  import type { DriveReport } from '../types';
  import { t } from '../i18n/index.svelte';
  import { iface } from '../format';

  let { drive }: { drive: DriveReport } = $props();
  const items = $derived.by(() => {
    const list: { label: string; value: string }[] = [];
    const i = iface(drive.interface);
    if (i) list.push({ label: t('info.interface'), value: i });
    const media = t(`media.${drive.media}`) + (drive.rpm ? ` · ${t('drive.rpm', { n: drive.rpm })}` : '');
    list.push({ label: t('info.media'), value: media });
    if (drive.formFactor) list.push({ label: t('info.formFactor'), value: drive.formFactor });
    if (drive.standards.length) list.push({ label: t('info.standards'), value: drive.standards.join(', ') });
    if (drive.logicalSectorSize && drive.physicalSectorSize)
      list.push({
        label: t('info.sectors'),
        value: t('info.sectorSizes', { logical: drive.logicalSectorSize, physical: drive.physicalSectorSize }),
      });
    list.push({ label: t('info.letters'), value: drive.letters.join(' ') || t('drive.noLetter') });
    if (drive.transport) list.push({ label: t('info.access'), value: t(`transport.${drive.transport}`) });
    return list;
  });
</script>

<section class="info" aria-label={t('info.title')}>
  <dl>
    {#each items as it (it.label)}
      <div>
        <dt class="label">{it.label}</dt>
        <dd class="mono">{it.value}</dd>
      </div>
    {/each}
  </dl>
  {#if drive.features.length}
    <div class="feat">
      <span class="label">{t('info.features')}</span>
      <ul>
        {#each drive.features as f (f)}
          <li class="mono">{t(`features.${f}`)}</li>
        {/each}
      </ul>
    </div>
  {/if}
</section>

<style>
  .info {
    background: var(--surface);
    border: 1px solid var(--line);
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 28px;
    margin: 0;
  }
  dl div {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  dd {
    margin: 0;
    font-size: 12.5px;
    color: var(--table);
  }
  .feat {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  li {
    font-size: 11px;
    border: 1px solid var(--line);
    padding: 1px 6px;
    color: var(--table);
  }
</style>
