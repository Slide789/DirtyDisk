import { t, i18n } from './i18n/index.svelte';
import type { DriveReport, Interface, Value } from './types';

const nf = () => new Intl.NumberFormat(i18n.lang === 'de' ? 'de-DE' : 'en-US');

export function num(n: number): string {
  return nf().format(n);
}

/** Decimal units, as drive vendors use them. */
export function bytes(b: number | null | undefined): string {
  if (b == null) return t('tiles.na');
  const units = ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'];
  let v = b;
  let i = 0;
  while (v >= 1000 && i < units.length - 1) {
    v /= 1000;
    i++;
  }
  const digits = i === 0 ? 0 : v >= 100 ? 0 : v >= 10 ? 1 : 2;
  const f = new Intl.NumberFormat(i18n.lang === 'de' ? 'de-DE' : 'en-US', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
  return `${f.format(v)} ${units[i]}`;
}

export function temp(c: number | null | undefined, unit: 'c' | 'f'): string {
  if (c == null) return t('tiles.na');
  return unit === 'f' ? `${Math.round((c * 9) / 5 + 32)} °F` : `${c} °C`;
}

export function value(v: Value | null, unit: 'c' | 'f'): string {
  if (!v) return '–';
  switch (v.unit) {
    case 'count':
    case 'raw':
      return num(v.v);
    case 'hours':
      return t('units.hours', { n: num(v.v) });
    case 'minutes':
      return t('units.minutes', { n: num(v.v) });
    case 'celsius':
      return temp(v.v, unit);
    case 'percent':
      return t('units.percent', { n: v.v });
    case 'bytes':
      return bytes(v.v);
    case 'flags':
      return t('units.flags', { hex: v.v.toString(16).toUpperCase().padStart(2, '0') });
  }
}

export function iface(i: Interface | null): string | null {
  if (!i) return null;
  switch (i.kind) {
    case 'pcie':
      return t('info.pcie', { gen: i.gen, width: i.width });
    case 'sata':
      return i.currentGbps != null
        ? t('info.sataSpeed', { cur: i.currentGbps.toFixed(1), max: (i.maxGbps ?? i.currentGbps).toFixed(1) })
        : null;
    case 'usb':
      return 'USB';
    default:
      return null;
  }
}

/** "C: · NVMe · PCIe 4.0 x4" */
export function driveLine(d: DriveReport): string {
  const parts: string[] = [];
  parts.push(d.letters.length ? d.letters.join(' ') : t('drive.noLetter'));
  parts.push(t(`bus.${d.bus}`));
  const i = iface(d.interface);
  if (i && d.interface?.kind !== 'usb') parts.push(i);
  else if (d.media !== 'unknown') parts.push(t(`media.${d.media}`));
  return parts.join(' · ');
}

export function maskSerial(s: string): string {
  return s ? '•'.repeat(Math.min(Math.max(s.length, 8), 20)) : '–';
}
