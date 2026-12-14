// Tiny i18n: Rust sends keys and parameters, the text lives here.

import de from './de.json';
import en from './en.json';

export type Lang = 'de' | 'en';
type Dict = Record<string, unknown>;

const dicts: Record<Lang, Dict> = { de, en };

export const i18n = $state({ lang: 'en' as Lang });

/** Picks the language from the setting, or from the Windows UI language. */
export function resolveLang(setting: string): Lang {
  if (setting === 'de' || setting === 'en') return setting;
  const nav = (navigator.languages?.[0] ?? navigator.language ?? 'en').toLowerCase();
  return nav.startsWith('de') ? 'de' : 'en';
}

export function setLang(l: Lang) {
  i18n.lang = l;
  document.documentElement.lang = l;
}

function lookup(d: Dict, key: string): unknown {
  let cur: unknown = d;
  for (const part of key.split('.')) {
    if (cur && typeof cur === 'object' && part in (cur as Dict)) {
      cur = (cur as Dict)[part];
    } else {
      return undefined;
    }
  }
  return cur;
}

export function fill(s: string, params?: Record<string, unknown>): string {
  if (!params) return s;
  return s.replace(/\{(\w+)\}/g, (m, k) => (k in params ? String(params[k]) : m));
}

/** Translates `key` (dot path) and fills `{param}` placeholders. */
export function t(key: string, params?: Record<string, unknown>): string {
  const v = lookup(dicts[i18n.lang], key) ?? lookup(dicts.en, key);
  return typeof v === 'string' ? fill(v, params) : key;
}

/** Name and description of a SMART row key such as `ata.197`. */
export function attrText(key: string): { name: string; desc: string } {
  const smart = (dicts[i18n.lang].smart ?? {}) as Record<string, { name: string; desc: string }>;
  const fallback = (dicts.en.smart ?? {}) as Record<string, { name: string; desc: string }>;
  return smart[key] ?? fallback[key] ?? smart['ata.unknown'] ?? { name: key, desc: '' };
}
