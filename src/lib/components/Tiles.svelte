<script lang="ts">
  import Thermometer from '@lucide/svelte/icons/thermometer';
  import Clock from '@lucide/svelte/icons/clock';
  import Power from '@lucide/svelte/icons/power';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import type { DriveReport } from '../types';
  import { t } from '../i18n/index.svelte';
  import { bytes, num, temp } from '../format';
  import { app, maxToday } from '../state.svelte';

  let { drive }: { drive: DriveReport } = $props();
  const s = $derived(drive.summary);
  const unit = $derived(app.settings.temperatureUnit);
  const today = $derived(maxToday(drive.identity));
  const hot = $derived(s.temperatureC != null && s.temperatureC >= s.temperatureLimitC);
</script>

<div class="tiles">
  <section class="tile">
    <h3 class="label"><Thermometer size={13} aria-hidden="true" /> {t('tiles.temperature')}</h3>
    <p class="val mono" class:hot>{temp(s.temperatureC, unit)}</p>
    <p class="sub mono">
      {#if today != null}{t('tiles.maxToday', { v: temp(today, unit) })}{/if}
      {#if s.temperatureMaxC != null}
        {#if today != null}<br />{/if}{t('tiles.maxDrive', { v: temp(s.temperatureMaxC, unit) })}
      {/if}
    </p>
  </section>
  <section class="tile">
    <h3 class="label"><Clock size={13} aria-hidden="true" /> {t('tiles.powerOnHours')}</h3>
    <p class="val mono">{s.powerOnHours != null ? num(s.powerOnHours) : t('tiles.na')}</p>
    <p class="sub mono">
      {#if s.powerOnHours != null}{t('tiles.approxDays', { n: num(Math.round(s.powerOnHours / 24)) })}{/if}
    </p>
  </section>
  <section class="tile">
    <h3 class="label"><Power size={13} aria-hidden="true" /> {t('tiles.powerCycles')}</h3>
    <p class="val mono">{s.powerCycles != null ? num(s.powerCycles) : t('tiles.na')}</p>
    <p class="sub mono">
      {#if s.unsafeShutdowns != null}{t('tiles.unsafe', { n: num(s.unsafeShutdowns) })}{/if}
    </p>
  </section>
  <section class="tile">
    <h3 class="label"><HardDrive size={13} aria-hidden="true" /> {t('tiles.written')}</h3>
    {#if s.bytesWritten != null}
      <p class="val mono">{bytes(s.bytesWritten)}</p>
      <p class="sub mono">{#if s.bytesRead != null}{t('tiles.read', { v: bytes(s.bytesRead) })}{/if}</p>
    {:else if s.hostWritesRaw != null}
      <p class="val mono">{num(s.hostWritesRaw)}</p>
      <p class="sub mono">{t('tiles.writtenRaw')}</p>
    {:else}
      <p class="val mono">{t('tiles.na')}</p>
      <p class="sub"></p>
    {/if}
  </section>
</div>

<style>
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
  .tile {
    background: var(--surface);
    border: 1px solid var(--line);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  h3 {
    margin: 0;
    font-weight: 500;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .val {
    margin: 0;
    font-size: 24px;
    font-weight: 700;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .val.hot {
    color: var(--caution);
  }
  .sub {
    margin: 0;
    font-size: 11.5px;
    color: var(--muted);
    min-height: 1.4em;
  }
</style>
