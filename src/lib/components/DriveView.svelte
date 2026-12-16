<script lang="ts">
  import Eye from '@lucide/svelte/icons/eye';
  import EyeOff from '@lucide/svelte/icons/eye-off';
  import HealthCard from './HealthCard.svelte';
  import Tiles from './Tiles.svelte';
  import InfoStrip from './InfoStrip.svelte';
  import SmartTable from './SmartTable.svelte';
  import HistoryPanel from './HistoryPanel.svelte';
  import SelfTestPanel from './SelfTestPanel.svelte';
  import ForecastCard from './ForecastCard.svelte';
  import BenchmarkPanel from './BenchmarkPanel.svelte';
  import type { DriveReport } from '../types';
  import { t } from '../i18n/index.svelte';
  import { bytes, driveLine, maskSerial } from '../format';

  let { drive }: { drive: DriveReport } = $props();
  let showSerial = $state(false);
</script>

<article class="view">
  <div class="head">
    <div class="title">
      <p class="line mono">{driveLine(drive)}</p>
      <h1>{drive.model}</h1>
    </div>
    <dl class="meta">
      <div>
        <dt class="label">{t('drive.firmware')}</dt>
        <dd class="mono">{drive.firmware || '–'}</dd>
      </div>
      <div>
        <dt class="label">{t('drive.serial')}</dt>
        <dd>
          <button
            class="serial mono"
            onclick={() => (showSerial = !showSerial)}
            aria-pressed={showSerial}
            aria-label={showSerial ? t('drive.hideSerial') : t('drive.showSerial')}
            title={showSerial ? t('drive.hideSerial') : t('drive.showSerial')}
          >
            <span>{showSerial ? drive.serial || '–' : maskSerial(drive.serial)}</span>
            {#if showSerial}<EyeOff size={13} aria-hidden="true" />{:else}<Eye size={13} aria-hidden="true" />{/if}
          </button>
        </dd>
      </div>
      <div>
        <dt class="label">{t('drive.capacity')}</dt>
        <dd class="mono">{bytes(drive.capacityBytes)}</dd>
      </div>
    </dl>
  </div>

  <div class="top">
    <HealthCard {drive} />
    <Tiles {drive} />
  </div>

  <InfoStrip {drive} />

  {#if drive.smart.state === 'available'}
    <HistoryPanel {drive} />
  {/if}

  {#if drive.media === 'ssd'}
    <ForecastCard {drive} />
  {/if}

  {#if drive.smart.state === 'available'}
    <SmartTable rows={drive.smart.rows} source={drive.smart.source} />
  {/if}

  {#if drive.protocol}
    <SelfTestPanel {drive} />
  {/if}

  {#if drive.capacityBytes}
    <BenchmarkPanel {drive} />
  {/if}
</article>

<style>
  .view {
    padding: 20px 24px 28px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 1400px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    gap: 24px;
    align-items: flex-end;
  }
  .title {
    min-width: 0;
  }
  .line {
    margin: 0 0 4px;
    color: var(--muted);
    font-size: 12px;
    letter-spacing: 0.04em;
  }
  h1 {
    margin: 0;
    font-size: 28px;
    line-height: 1.1;
    font-weight: 700;
    letter-spacing: 0.02em;
    text-transform: uppercase;
    overflow-wrap: anywhere;
  }
  .meta {
    display: flex;
    gap: 22px;
    margin: 0;
    flex: none;
  }
  .meta div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  dd {
    margin: 0;
    font-size: 13px;
  }
  .serial {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    font-size: 13px;
    color: var(--text);
    padding: 1px 0;
  }
  .serial:hover {
    color: var(--accent);
  }
  .top {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
</style>
