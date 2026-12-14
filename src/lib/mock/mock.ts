// Browser-only stand-in for the Tauri backend. It serves the demo scan that
// the Rust DemoBackend produces (see `npm run mock`), plus its invented
// history. History timestamps are stored relative to the scan (0 = now).

import type { Api } from '../api';
import type { AppInfo, ScanReport, Settings, Snapshot } from '../types';
import demo from './demo.json';

const SETTINGS_KEY = 'dirtydisk.mock.settings';

function params(): URLSearchParams {
  return new URLSearchParams(window.location.search);
}

export class MockApi implements Api {
  async appInfo(): Promise<AppInfo> {
    const p = params();
    return {
      version: __APP_VERSION__,
      demo: true,
      elevated: p.get('state') !== 'noadmin',
      backend: 'mock',
    };
  }

  async scan(): Promise<ScanReport> {
    await new Promise((r) => setTimeout(r, 250));
    const report = structuredClone(demo.scan) as unknown as ScanReport;
    report.created = Math.floor(Date.now() / 1000);
    const state = params().get('state');
    if (state === 'empty') report.drives = [];
    if (state === 'noadmin') {
      report.elevated = false;
    }
    return report;
  }

  async history(identity: string, since: number): Promise<Snapshot[]> {
    const all = (demo.history as unknown as Record<string, Snapshot[]>)[identity] ?? [];
    const now = Math.floor(Date.now() / 1000);
    return all.map((p) => ({ ...p, ts: p.ts + now })).filter((p) => p.ts >= since);
  }

  async getSettings(): Promise<Settings> {
    const stored = localStorage.getItem(SETTINGS_KEY);
    const base: Settings = {
      language: 'auto',
      temperatureUnit: 'c',
      refreshSeconds: 60,
      usbNvmeBridges: false,
    };
    const lang = params().get('lang');
    const s = stored ? { ...base, ...JSON.parse(stored) } : base;
    if (lang === 'de' || lang === 'en') s.language = lang;
    return s;
  }

  async setSettings(s: Settings): Promise<Settings> {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(s));
    return s;
  }

  async exportRaw(): Promise<string | null> {
    return null;
  }
}
