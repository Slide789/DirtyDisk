<script lang="ts">
  import type { DriveReport, Reason } from '../types';
  import { t, attrText } from '../i18n/index.svelte';
  import { num, temp } from '../format';
  import { app } from '../state.svelte';

  let { drive }: { drive: DriveReport } = $props();
  const a = $derived(drive.assessment);

  function reasonText(r: Reason): string {
    if (r.key === 'no_smart' && drive.smart.state === 'unavailable') {
      return t(`noSmart.${drive.smart.reason}`);
    }
    const p: Record<string, unknown> = { ...r.params };
    if (typeof p.attr === 'string') p.attr = attrText(p.attr).name;
    for (const k of ['count', 'delta']) if (typeof p[k] === 'number') p[k] = num(p[k] as number);
    if (p.since === 'day') p.since = t('trend.sinceDay');
    else if (p.since === 'hours') p.since = t('trend.sinceHours', { hours: num(Number(p.hours)) });
    return t(`reason.${r.key}`, p);
  }
</script>

<section class="card c-{a.health}" aria-labelledby="health-title">
  <h2 id="health-title" class="label">{t('health.title')}</h2>
  <div class="big">
    <span class="status">{t(`status.${a.health}`)}</span>
    {#if a.percent != null}
      <span class="pct mono">{a.percent}%</span>
    {/if}
  </div>
  {#if a.percent != null}
    <div
      class="bar"
      role="meter"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={a.percent}
      aria-label={t('health.life')}
    >
      <div class="fill" style:width="{a.percent}%"></div>
    </div>
    <p class="hint mono">
      {t('health.life')} · {drive.summary.wearSource ? t(`health.wearSource.${drive.summary.wearSource}`) : ''}
    </p>
  {:else if a.health !== 'unknown'}
    <p class="hint mono">{drive.media === 'ssd' ? t('health.noPercentSsd') : t('health.noPercent')}</p>
  {/if}
  <ul class="reasons">
    {#each a.reasons as r, i (i)}
      <li class="c-{r.severity}" class:first={i === 0}>{reasonText(r)}</li>
    {/each}
  </ul>
  {#if drive.trends.length}
    <h3 class="label trend-title">{t('trend.title')}</h3>
    <ul class="reasons trends">
      {#each drive.trends as r, i (i)}
        <li class="c-{r.severity === 'good' ? 'info' : r.severity}">{reasonText(r)}</li>
      {/each}
    </ul>
  {/if}
  {#if a.temperature}
    <p class="temp">
      {t('health.tempNotice', {
        t: temp(a.temperature.celsius, app.settings.temperatureUnit),
        limit: temp(a.temperature.limit, app.settings.temperatureUnit),
      })}
    </p>
  {/if}
</section>

<style>
  .card {
    background: var(--surface);
    border: 1px solid var(--line);
    border-top: 3px solid var(--st);
    padding: 14px 18px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h2 {
    margin: 0;
    font-weight: 500;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  .status {
    font-size: 44px;
    line-height: 1;
    font-weight: 700;
    color: var(--st);
    letter-spacing: 0.03em;
  }
  .pct {
    font-size: 30px;
    font-weight: 700;
    color: var(--text);
  }
  .bar {
    height: 10px;
    border: 1px solid var(--line);
    background: var(--bg);
  }
  .fill {
    height: 100%;
    background: var(--st);
  }
  .hint {
    margin: 0;
    font-size: 11.5px;
    color: var(--muted);
  }
  .reasons {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .reasons li {
    padding-left: 12px;
    border-left: 3px solid var(--st);
    font-size: 14px;
    color: var(--table);
  }
  .reasons li.first {
    color: var(--text);
    font-size: 15px;
  }
  .trend-title {
    margin: 8px 0 0;
    font-weight: 500;
  }
  .reasons.trends {
    margin-top: 0;
  }
  .reasons li.c-info {
    border-left-color: var(--muted);
  }
  .temp {
    margin: 4px 0 0;
    padding: 8px 10px;
    border: 1px solid var(--caution);
    color: var(--text);
    font-size: 13.5px;
  }
</style>
