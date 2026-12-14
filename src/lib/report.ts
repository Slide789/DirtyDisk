// Builds the exportable reports: a standalone HTML page, JSON and a plain
// text version for forums. Everything is built from the current scan in the
// current language; nothing is fetched.

import type { DriveReport, ScanReport, Value } from './types';
import { t, attrText, i18n } from './i18n/index.svelte';
import { bytes, driveLine, num, temp, value } from './format';

export type ReportFormat = 'html' | 'json' | 'text';

export interface ReportOptions {
  mask: boolean;
  unit: 'c' | 'f';
  version: string;
}

export function maskText(s: string): string {
  return s.replace(/\S/g, 'X');
}

function serial(d: DriveReport, o: ReportOptions): string {
  if (!d.serial) return '–';
  return o.mask ? maskText(d.serial) : d.serial;
}

function stamp(ts: number): string {
  return new Date(ts * 1000).toLocaleString(i18n.lang === 'de' ? 'de-DE' : 'en-GB', {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
}

export function fileName(r: ScanReport, f: ReportFormat): string {
  const d = new Date(r.created * 1000);
  const p = (n: number) => String(n).padStart(2, '0');
  const s = `${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}`;
  return `dirtydisk-report-${s}.${f === 'text' ? 'txt' : f}`;
}

function reasonText(d: DriveReport, key: string, params: Record<string, string | number>): string {
  if (key === 'no_smart' && d.smart.state === 'unavailable') return t(`noSmart.${d.smart.reason}`);
  const p: Record<string, unknown> = { ...params };
  if (typeof p.attr === 'string') p.attr = attrText(p.attr).name;
  for (const k of ['count', 'delta']) if (typeof p[k] === 'number') p[k] = num(p[k] as number);
  if (p.since === 'day') p.since = t('trend.sinceDay');
  else if (p.since === 'hours') p.since = t('trend.sinceHours', { hours: num(Number(p.hours)) });
  return t(`reason.${key}`, p);
}

function statusLabel(d: DriveReport): string {
  const a = d.assessment;
  return a.percent != null ? `${t(`status.${a.health}`)} ${a.percent} %` : t(`status.${a.health}`);
}

function rowName(key: string, id: number | null): string {
  if (key === 'nvme.tempSensor' && id != null) return t('table.sensor', { n: id });
  return attrText(key).name;
}

interface Fact {
  label: string;
  value: string;
}

function facts(d: DriveReport, o: ReportOptions): Fact[] {
  const s = d.summary;
  const out: Fact[] = [
    { label: t('report.connection'), value: driveLine(d) },
    { label: t('drive.firmware'), value: d.firmware || '–' },
    { label: t('drive.serial'), value: serial(d, o) },
    { label: t('drive.capacity'), value: bytes(d.capacityBytes) },
    { label: t('tiles.temperature'), value: temp(s.temperatureC, o.unit) },
    { label: t('tiles.powerOnHours'), value: s.powerOnHours != null ? num(s.powerOnHours) : t('tiles.na') },
    { label: t('tiles.powerCycles'), value: s.powerCycles != null ? num(s.powerCycles) : t('tiles.na') },
  ];
  if (s.bytesWritten != null) out.push({ label: t('tiles.written'), value: bytes(s.bytesWritten) });
  const f = d.forecast;
  if (f && f.state === 'ready' && f.wearEnd) {
    const m = new Date(f.wearEnd.expected * 1000).toLocaleDateString(i18n.lang === 'de' ? 'de-DE' : 'en-GB', {
      month: 'long',
      year: 'numeric',
    });
    out.push({ label: t('forecast.wearEnd'), value: m });
  }
  return out;
}

function smartRows(d: DriveReport, o: ReportOptions) {
  if (d.smart.state !== 'available') return [];
  return d.smart.rows.map((r) => ({
    id: r.id != null && d.smart.state === 'available' && d.smart.source === 'ata'
      ? r.id.toString(16).toUpperCase().padStart(2, '0')
      : '',
    name: rowName(r.key, r.id),
    value: value(r.value as Value | null, o.unit),
    raw: r.ata?.rawHex ?? '',
    status: r.status,
    statusText: t(`rowStatus.${r.status}`),
  }));
}

function selfTestLine(d: DriveReport): string | null {
  const last = d.selfTest.log[0];
  if (!last) return null;
  return `${t(`selftest.kind.${last.kind}`)}: ${t(`selftest.status.${last.status}`)} (${t('report.atHour', { n: num(last.powerOnHours) })})`;
}

// ---------------------------------------------------------------- JSON

export function buildJson(r: ScanReport, o: ReportOptions): string {
  const copy: ScanReport = JSON.parse(JSON.stringify(r));
  if (o.mask) {
    for (const d of copy.drives) {
      d.serial = d.serial ? maskText(d.serial) : d.serial;
      d.identity = `${d.model}|${maskText(d.identity.split('|')[1] ?? '')}`;
    }
  }
  return JSON.stringify({ format: 'dirtydisk-report/1', app: o.version, ...copy }, null, 2);
}

// ---------------------------------------------------------------- Text

export function buildText(r: ScanReport, o: ReportOptions): string {
  const lines: string[] = [];
  lines.push(`DirtyDisk ${o.version} · ${stamp(r.created)}`);
  lines.push('');
  for (const d of r.drives) {
    lines.push(`== ${d.model} ==`);
    for (const f of facts(d, o)) lines.push(`${f.label.toUpperCase().padEnd(18)} ${f.value}`);
    lines.push(`${t('health.title').toUpperCase().padEnd(18)} ${statusLabel(d)}`);
    for (const re of d.assessment.reasons) lines.push(`  - ${reasonText(d, re.key, re.params)}`);
    for (const re of d.trends ?? []) lines.push(`  - ${reasonText(d, re.key, re.params)}`);
    const st = selfTestLine(d);
    if (st) lines.push(`${t('selftest.last').toUpperCase().padEnd(18)} ${st}`);
    const rows = smartRows(d, o);
    if (rows.length) {
      lines.push('');
      const w = Math.min(34, Math.max(...rows.map((x) => x.name.length)));
      for (const x of rows) {
        const id = x.id ? `${x.id} ` : '';
        lines.push(`  ${id}${x.name.padEnd(w).slice(0, w)}  ${x.value.padStart(14)}  ${x.statusText}`);
      }
    }
    lines.push('');
  }
  lines.push(t('report.footer'));
  // Code block so forums keep the columns.
  return '```\n' + lines.join('\n') + '\n```\n';
}

// ---------------------------------------------------------------- HTML

const esc = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const CSS = `
:root{--bg:#16140F;--surface:#201D17;--line:#332F26;--text:#EDE6D6;--muted:#A69C88;--table:#CFC6B4;--accent:#F2C230;--good:#9BC53D;--caution:#F08A24;--bad:#E5533D;--unknown:#A69C88}
*{box-sizing:border-box;border-radius:0}
body{margin:0;background:var(--bg);color:var(--text);font:15px/1.45 'Chakra Petch','Segoe UI',sans-serif}
.mono,th,.label,td.num{font-family:'JetBrains Mono',Consolas,monospace}
.band{height:10px;background:repeating-linear-gradient(-45deg,#F2C230 0 8px,#16140F 8px 16px)}
main{max-width:980px;margin:0 auto;padding:24px}
header{display:flex;align-items:baseline;gap:14px;margin-bottom:20px}
header h1{margin:0;font-size:22px;letter-spacing:.12em}
header .meta{color:var(--muted);font-size:13px}
.drive{background:var(--surface);border:1px solid var(--line);border-top:3px solid var(--st);margin:0 0 22px;padding:16px 18px;break-inside:avoid-page}
.g{--st:var(--good)}.c{--st:var(--caution)}.b{--st:var(--bad)}.u{--st:var(--unknown)}
.drive h2{margin:0 0 4px;font-size:22px;text-transform:uppercase;letter-spacing:.02em}
.status{display:inline-block;background:var(--st);color:#16140F;font-weight:700;padding:2px 8px;font-size:13px;letter-spacing:.06em}
.label{font-size:11px;letter-spacing:.08em;color:var(--muted);text-transform:uppercase}
dl{display:grid;grid-template-columns:repeat(auto-fill,minmax(200px,1fr));gap:8px 20px;margin:14px 0}
dd{margin:0;color:var(--table);font-size:13.5px}
ul{margin:10px 0;padding:0;list-style:none}
li{border-left:3px solid var(--st);padding-left:10px;margin:6px 0}
table{width:100%;border-collapse:collapse;font-size:13px;color:var(--table);margin-top:10px}
th{font-size:10.5px;font-weight:500;letter-spacing:.08em;color:var(--muted);text-align:left;padding:6px;border-bottom:1px solid var(--line)}
td{padding:5px 6px;border-bottom:1px solid var(--line)}
td.num,th.num{text-align:right}
.chip{font-size:11px;font-weight:700;padding:1px 6px;color:#16140F}
.s-ok{background:var(--good)}.s-info{background:var(--accent)}.s-caution{background:var(--caution)}.s-bad{background:var(--bad)}
footer{color:var(--muted);font-size:12px;margin-top:10px}
@media print{
 :root{--bg:#fff;--surface:#fff;--line:#bbb;--text:#111;--muted:#555;--table:#222}
 body{font-size:12px}.band{print-color-adjust:exact;-webkit-print-color-adjust:exact}
 .status,.chip{print-color-adjust:exact;-webkit-print-color-adjust:exact}
 .drive{border-top-width:4px;print-color-adjust:exact;-webkit-print-color-adjust:exact}
}`;

export function buildHtml(r: ScanReport, o: ReportOptions): string {
  const cls: Record<string, string> = { good: 'g', caution: 'c', bad: 'b', unknown: 'u' };
  const drives = r.drives
    .map((d) => {
      const reasons = [...d.assessment.reasons, ...(d.trends ?? [])]
        .map((re) => `<li>${esc(reasonText(d, re.key, re.params))}</li>`)
        .join('');
      const fs = facts(d, o)
        .map((f) => `<div><dt class="label">${esc(f.label)}</dt><dd class="mono">${esc(f.value)}</dd></div>`)
        .join('');
      const st = selfTestLine(d);
      const rows = smartRows(d, o);
      const table = rows.length
        ? `<table><thead><tr><th>${esc(t('table.id'))}</th><th>${esc(t('table.attribute'))}</th><th class="num">${esc(t('table.value'))}</th><th class="num">${esc(t('table.raw'))}</th><th>${esc(t('table.status'))}</th></tr></thead><tbody>${rows
            .map(
              (x) =>
                `<tr><td class="mono">${esc(x.id)}</td><td>${esc(x.name)}</td><td class="num">${esc(x.value)}</td><td class="num mono">${esc(x.raw)}</td><td><span class="chip s-${x.status}">${esc(x.statusText)}</span></td></tr>`,
            )
            .join('')}</tbody></table>`
        : '';
      return `<section class="drive ${cls[d.assessment.health]}">
<h2>${esc(d.model)}</h2>
<span class="status">${esc(statusLabel(d))}</span>
<dl>${fs}${st ? `<div><dt class="label">${esc(t('selftest.last'))}</dt><dd>${esc(st)}</dd></div>` : ''}</dl>
<ul>${reasons}</ul>
${table}
</section>`;
    })
    .join('\n');
  return `<!DOCTYPE html>
<html lang="${i18n.lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>DirtyDisk ${esc(t('report.title'))} · ${esc(stamp(r.created))}</title>
<style>${CSS}</style>
</head>
<body>
<div class="band"></div>
<main>
<header><h1>DIRTYDISK</h1><span class="meta mono">${esc(t('report.title'))} · v${esc(o.version)} · ${esc(stamp(r.created))}</span></header>
${drives}
<footer>${esc(t('report.footer'))}</footer>
</main>
</body>
</html>
`;
}

export function build(r: ScanReport, f: ReportFormat, o: ReportOptions): string {
  if (f === 'html') return buildHtml(r, o);
  if (f === 'json') return buildJson(r, o);
  return buildText(r, o);
}
