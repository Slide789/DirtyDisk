<script lang="ts">
  // The planned self-tests in the settings. Off by default.
  import { app } from '../state.svelte';
  import { i18n, t } from '../i18n/index.svelte';
  import { nextRun } from '../schedule';
  import type { Settings, TestPlan } from '../types';

  let {
    draft,
    commit,
  }: { draft: Settings; commit: (patch: Partial<Settings>) => void } = $props();

  const kinds = [
    { key: 'shortTest', label: 'settings.planShort', next: 'settings.planNextShort', kind: 'short' },
    { key: 'extendedTest', label: 'settings.planExtended', next: 'settings.planNextExtended', kind: 'extended' },
  ] as const;

  const locale = $derived(i18n.lang === 'de' ? 'de-DE' : 'en-GB');
  // Monday first, like the plan's numbering (2024-01-01 was a Monday).
  const weekdays = $derived(
    Array.from({ length: 7 }, (_, i) =>
      new Date(2024, 0, 1 + i).toLocaleDateString(locale, { weekday: 'long' }),
    ),
  );

  function set(key: 'shortTest' | 'extendedTest', patch: Partial<TestPlan>) {
    commit({ [key]: { ...draft[key], ...patch } });
  }

  const anyOn = $derived(draft.shortTest.every !== 'off' || draft.extendedTest.every !== 'off');
  const drives = $derived((app.report?.drives ?? []).filter((d) => d.selfTest.supported));

  function toggleDrive(identity: string, on: boolean) {
    const skip = draft.selfTestSkip.filter((s) => s !== identity);
    if (!on) skip.push(identity);
    commit({ selfTestSkip: skip });
  }

  const pad = (n: number) => String(n).padStart(2, '0');
  const hhmm = (p: TestPlan) => `${pad(p.hour)}:${pad(p.minute ?? 0)}`;

  /** "15:15" or "9:5" to hour and minute; null when it is not a time. */
  function parseTime(v: string): { hour: number; minute: number } | null {
    const m = /^(\d{1,2}):(\d{1,2})/.exec(v.trim());
    if (!m) return null;
    const hour = Number(m[1]);
    const minute = Number(m[2]);
    if (hour > 23 || minute > 59) return null;
    return { hour, minute };
  }

  function when(d: Date): string {
    return d.toLocaleString(locale, {
      weekday: 'short',
      day: 'numeric',
      month: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  }
</script>

<div class="stack">
  {#each kinds as k (k.key)}
    {@const plan = draft[k.key]}
    <div class="row">
      <label for="plan-{k.kind}" class="name">{t(k.label)}</label>
      <div class="sel">
      <select
        id="plan-{k.kind}"
        value={plan.every}
        onchange={(e) => set(k.key, { every: e.currentTarget.value as TestPlan['every'] })}
      >
        {#each ['off', 'daily', 'weekly', 'monthly'] as ev (ev)}
          <option value={ev}>{t(`settings.every.${ev}`)}</option>
        {/each}
      </select>
      {#if plan.every === 'weekly'}
        <select
          aria-label={t(k.label)}
          value={String(plan.weekday)}
          onchange={(e) => set(k.key, { weekday: Number(e.currentTarget.value) })}
        >
          {#each weekdays as name, i (i)}
            <option value={String(i)}>{name}</option>
          {/each}
        </select>
      {:else if plan.every === 'monthly'}
        <select
          aria-label={t(k.label)}
          value={String(plan.day)}
          onchange={(e) => set(k.key, { day: Number(e.currentTarget.value) })}
        >
          {#each Array.from({ length: 28 }, (_, i) => i + 1) as n (n)}
            <option value={String(n)}>{t('settings.monthDay', { n })}</option>
          {/each}
        </select>
      {/if}
      {#if plan.every !== 'off'}
        <input
          type="time"
          step="60"
          aria-label={t('settings.planTime', { kind: t(k.label) })}
          value={hhmm(plan)}
          onchange={(e) => {
            const parsed = parseTime(e.currentTarget.value);
            if (parsed) set(k.key, parsed);
          }}
        />
      {/if}
      </div>
    </div>
  {/each}

  {#if anyOn}
    {#each kinds as k (k.key)}
      {@const next = nextRun(draft[k.key])}
      {#if next}
        <p class="next mono">{t(k.next, { when: when(next) })}</p>
      {/if}
    {/each}
    {#if drives.length}
      <span class="sub">{t('settings.planDrives')}</span>
      {#each drives as d (d.identity)}
        <label class="check">
          <input
            type="checkbox"
            checked={!draft.selfTestSkip.includes(d.identity)}
            onchange={(e) => toggleDrive(d.identity, e.currentTarget.checked)}
          />
          {d.model}
          <span class="muted mono">{t(`bus.${d.bus}`)}{d.letters.length ? ` · ${d.letters.join(' ')}` : ''}</span>
        </label>
      {/each}
    {:else if app.report}
      <p class="hint">{t('settings.planNoDrives')}</p>
    {/if}
  {/if}
  <p class="hint">{t('settings.planHint')}</p>
</div>

<style>
  .stack {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .row {
    display: grid;
    grid-template-columns: 130px 1fr;
    gap: 8px;
    align-items: start;
  }
  .name {
    font-size: 14px;
    padding-top: 6px;
  }
  .sel {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  select,
  input[type='time'] {
    font: inherit;
    font-size: 14px;
    background: var(--bg);
    color: var(--text);
    border: 1px solid var(--line);
    padding: 5px 6px;
  }
  input[type='time'] {
    color-scheme: dark;
    font-family: var(--mono);
  }
  .check {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 14px;
  }
  input[type='checkbox'] {
    accent-color: var(--accent);
    width: 15px;
    height: 15px;
  }
  .sub {
    font-size: 13px;
    margin-top: 4px;
  }
  .next {
    font-size: 12.5px;
    color: var(--accent);
    margin: 0;
  }
  .muted {
    color: var(--muted);
    font-size: 12px;
  }
  .hint {
    font-size: 12.5px;
    color: var(--muted);
    margin: 4px 0 0;
  }
</style>
