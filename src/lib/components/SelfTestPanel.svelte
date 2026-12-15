<script lang="ts">
  import Play from '@lucide/svelte/icons/play';
  import Square from '@lucide/svelte/icons/square';
  import Dialog from './Dialog.svelte';
  import type { DriveReport } from '../types';
  import { t } from '../i18n/index.svelte';
  import { num } from '../format';
  import { api } from '../api';
  import { isSilent, selfTestWatch, updateDrive, type SelfTestWatch } from '../state.svelte';
  import { hungBefore, lastStart, noteHung, noteStarted } from '../selftestMemory';

  let { drive }: { drive: DriveReport } = $props();
  const st = $derived(drive.selfTest);
  let error = $state('');
  let busy = $state(false);
  let confirmExtended = $state(false);
  /** Test waiting for the 'this drive hung before' confirmation. */
  let confirmHung = $state<null | 'short' | 'extended'>(null);
  /** Set once this window saw the drive hang. */
  let hungNow = $state(false);
  const hung = $derived(hungNow || hungBefore(drive.identity));
  let now = $state(Date.now());

  function errText(e: unknown): string {
    const code = (e as { code?: string })?.code;
    if (code === 'unsupported') return t('selftest.unsupported');
    if (code === 'notElevated') return t('screens.notElevated');
    return t('selftest.failedToStart', { detail: String((e as { detail?: string })?.detail ?? e) });
  }

  /**
   * The test this window started or saw running. Some drives (seen on a
   * WD5000AAKX) stop answering SMART reads while their self-test runs. Such
   * an empty answer must not replace the drive's data or end the watch.
   */
  const watch = $derived(selfTestWatch[drive.diskNumber] ?? null);
  function setWatch(w: SelfTestWatch | null) {
    if (w) selfTestWatch[drive.diskNumber] = w;
    else delete selfTestWatch[drive.diskNumber];
  }

  /** How long a running test may stay silent before DirtyDisk stops waiting. */
  function patienceMs(kind: string | null): number {
    const m = kind === 'extended' ? st.extendedMinutes ?? 24 * 60 : st.shortMinutes ?? 2;
    return (m + 5) * 60_000;
  }

  async function refresh() {
    try {
      const d = await (await api()).readDrive(drive.diskNumber);
      if (watch && isSilent(d)) {
        const since = watch.silentSince ?? Date.now();
        setWatch({ ...watch, silentSince: since });
        if (Date.now() - since < patienceMs(watch.kind)) return;
        // Silent for far longer than the test takes: show what is there.
        setWatch(null);
      } else if (d.selfTest.running) {
        setWatch({
          kind: d.selfTest.running.kind ?? watch?.kind ?? null,
          progress: d.selfTest.running.progressPercent,
          silentSince: null,
        });
      } else {
        setWatch(null);
      }
      updateDrive(d);
    } catch {
      // The next full scan will show the state.
    }
  }

  async function start(kind: 'short' | 'extended') {
    confirmExtended = false;
    confirmHung = null;
    busy = true;
    error = '';
    try {
      await (await api()).selfTestStart(drive.diskNumber, kind);
      noteStarted(drive.identity, kind);
      setWatch({ kind, progress: 0, silentSince: null });
      await refresh();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = false;
    }
  }

  async function abort() {
    busy = true;
    error = '';
    try {
      await (await api()).selfTestAbort(drive.diskNumber);
      setWatch(null);
      await refresh();
    } catch (e) {
      error = errText(e);
    } finally {
      busy = false;
    }
  }

  const running = $derived(
    st.running
      ? { kind: st.running.kind ?? watch?.kind ?? null, progressPercent: st.running.progressPercent }
      : watch
        ? { kind: watch.kind, progressPercent: watch.progress }
        : null,
  );

  /** Expected length of a test on this drive, in minutes. */
  function expectedMinutes(kind: 'short' | 'extended'): number {
    return kind === 'extended' ? st.extendedMinutes ?? 24 * 60 : st.shortMinutes ?? 2;
  }

  // Busy for much longer than the test DirtyDisk started should take: the
  // drive most likely hangs until it is switched off completely.
  const overdue = $derived.by(() => {
    if (!st.busy) return false;
    const s = lastStart(drive.identity);
    if (!s) return false;
    return now - s.at > (expectedMinutes(s.kind) * 2 + 10) * 60_000;
  });
  $effect(() => {
    if (overdue) {
      noteHung(drive.identity);
      hungNow = true;
    }
  });
  $effect(() => {
    if (!st.busy) return;
    const id = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(id);
  });

  function requestStart(kind: 'short' | 'extended') {
    if (hung) confirmHung = kind;
    else if (kind === 'extended') confirmExtended = true;
    else void start('short');
  }

  // Poll the drive every 15 seconds while a test runs or it is busy. Less
  // often disturbs the test less; the backend then reads SMART data only.
  $effect(() => {
    if (!running && !st.busy) return;
    const id = setInterval(refresh, 15_000);
    return () => clearInterval(id);
  });

  function minutes(m: number | null): string {
    if (m == null) return '';
    if (m >= 120) return t('selftest.approxHours', { n: num(Math.round(m / 6) / 10) });
    return t('selftest.approxMinutes', { n: num(m) });
  }
</script>

<section class="selftest" aria-labelledby="selftest-title">
  <div class="bar">
    <h2 id="selftest-title" class="label">{t('selftest.title')}</h2>
  </div>
  <div class="body">
    {#if !st.supported && !running}
      <p class="muted">{t('selftest.unsupported')}</p>
    {:else}
      {#if running}
        <div class="running" role="status">
          <div class="line">
            <span>{running.kind ? t(`selftest.kind.${running.kind}`) : t('selftest.runningGeneric')}</span>
            <span class="mono">{running.progressPercent} %</span>
          </div>
          <div
            class="meter"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={running.progressPercent}
            aria-label={t('selftest.progress')}
          >
            <div class="fill" style:width="{running.progressPercent}%"></div>
          </div>
          {#if watch?.silentSince != null}
            <p class="muted">{t('selftest.busyHint')}</p>
          {/if}
          <p class="muted">{t('selftest.runningHint')}</p>
          <button class="btn mono" onclick={abort} disabled={busy}>
            <Square size={13} aria-hidden="true" /> {t('selftest.abort')}
          </button>
        </div>
      {:else if st.busy}
        <div class="running" role="status">
          {#if overdue}
            <p>{t('selftest.hungTitle')}</p>
            <p class="muted">{t('selftest.hungText')}</p>
          {:else}
            <p>{t('selftest.busyTitle')}</p>
            <p class="muted">{t('selftest.busyText')}</p>
          {/if}
          <button class="btn mono" onclick={abort} disabled={busy}>
            <Square size={13} aria-hidden="true" /> {t('selftest.abort')}
          </button>
        </div>
      {:else}
        <p class="muted">{t('selftest.intro')}</p>
        <div class="actions">
          <button class="btn mono" onclick={() => requestStart('short')} disabled={busy}>
            <Play size={13} aria-hidden="true" />
            {t('selftest.startShort')}
            {#if st.shortMinutes}<span class="dur">{minutes(st.shortMinutes)}</span>{/if}
          </button>
          <button class="btn mono" onclick={() => requestStart('extended')} disabled={busy}>
            <Play size={13} aria-hidden="true" />
            {t('selftest.startExtended')}
            {#if st.extendedMinutes}<span class="dur">{minutes(st.extendedMinutes)}</span>{/if}
          </button>
        </div>
        {#if st.lastStatus}
          <p class="last">{t('selftest.last')}: {t(`selftest.status.${st.lastStatus}`)}</p>
        {/if}
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}

      {#if st.logUnavailable}
        <p class="muted">{t('selftest.logUnavailable')}</p>
      {/if}
      {#if st.log.length}
        <table>
          <caption class="label">{t('selftest.log')}</caption>
          <thead>
            <tr>
              <th>{t('selftest.colKind')}</th>
              <th>{t('selftest.colResult')}</th>
              <th class="num">{t('selftest.colHours')}</th>
              <th class="num">{t('selftest.colLba')}</th>
            </tr>
          </thead>
          <tbody>
            {#each st.log.slice(0, 8) as e, i (i)}
              <tr>
                <td>{t(`selftest.kind.${e.kind}`)}</td>
                <td><span class="chip c-{e.failed ? 'bad' : e.status === 'ok' ? 'ok' : 'unknown'}">{t(`selftest.status.${e.status}`)}</span></td>
                <td class="num mono">{num(e.powerOnHours)}</td>
                <td class="num mono">{e.failingLba != null ? num(e.failingLba) : '–'}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    {/if}
  </div>
</section>

{#if confirmExtended}
  <Dialog title={t('selftest.confirmTitle')} onclose={() => (confirmExtended = false)}>
    <p class="warn">
      {t('selftest.confirmText', { duration: minutes(st.extendedMinutes) || t('selftest.severalHours') })}
    </p>
    <div class="actions">
      <button class="btn primary mono" onclick={() => start('extended')}>{t('selftest.confirmStart')}</button>
      <button class="btn mono" onclick={() => (confirmExtended = false)}>{t('selftest.cancel')}</button>
    </div>
  </Dialog>
{/if}

{#if confirmHung}
  {@const kind = confirmHung}
  <Dialog title={t('selftest.hungConfirmTitle')} onclose={() => (confirmHung = null)}>
    <p class="warn">{t('selftest.hungConfirmText')}</p>
    {#if kind === 'extended'}
      <p class="warn">
        {t('selftest.confirmText', { duration: minutes(st.extendedMinutes) || t('selftest.severalHours') })}
      </p>
    {/if}
    <div class="actions">
      <button class="btn primary mono" onclick={() => start(kind)}>{t('selftest.confirmStart')}</button>
      <button class="btn mono" onclick={() => (confirmHung = null)}>{t('selftest.cancel')}</button>
    </div>
  </Dialog>
{/if}

<style>
  .selftest {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .bar {
    padding: 10px 14px;
    border-bottom: 1px solid var(--line);
  }
  h2 {
    margin: 0;
    font-weight: 500;
  }
  .body {
    padding: 12px 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .muted {
    color: var(--muted);
    font-size: 13.5px;
    margin: 0;
  }
  .actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    letter-spacing: 0.04em;
    padding: 6px 12px;
    background: var(--bg);
  }
  .btn:hover:not(:disabled) {
    border-color: var(--accent);
  }
  .btn.primary {
    background: var(--accent);
    color: var(--on-chip);
    border-color: var(--accent);
    font-weight: 700;
  }
  .dur {
    color: var(--muted);
  }
  .running {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .line {
    display: flex;
    justify-content: space-between;
    width: 100%;
    font-size: 14px;
  }
  .meter {
    width: 100%;
    height: 10px;
    border: 1px solid var(--line);
    background: var(--bg);
  }
  .fill {
    height: 100%;
    background: var(--accent);
  }
  .last {
    margin: 0;
    font-size: 13.5px;
    color: var(--table);
  }
  .error {
    margin: 0;
    color: var(--bad);
    font-size: 13.5px;
  }
  .warn {
    margin: 0 0 16px;
    padding: 10px 12px;
    border: 1px solid var(--caution);
    font-size: 14px;
    max-width: 52ch;
  }
  table {
    border-collapse: collapse;
    font-size: 13px;
    color: var(--table);
    width: 100%;
  }
  caption {
    text-align: left;
    padding: 4px 0 6px;
  }
  th {
    font-family: var(--mono);
    font-size: 10.5px;
    font-weight: 500;
    letter-spacing: 0.08em;
    color: var(--muted);
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--line);
  }
  td {
    padding: 6px 8px;
    border-bottom: 1px solid var(--line);
  }
  .num {
    text-align: right;
  }
</style>
