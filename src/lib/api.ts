// One interface, two implementations: the Tauri commands, or a mock that
// serves the demo data when the UI runs in a normal browser.

import type { AppInfo, ScanReport, Settings } from './types';

export interface Api {
  appInfo(): Promise<AppInfo>;
  scan(): Promise<ScanReport>;
  getSettings(): Promise<Settings>;
  setSettings(s: Settings): Promise<Settings>;
  exportRaw(mask: boolean): Promise<string | null>;
}

export const isTauri = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

class TauriApi implements Api {
  private async call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args);
  }
  appInfo() {
    return this.call<AppInfo>('app_info');
  }
  scan() {
    return this.call<ScanReport>('scan');
  }
  getSettings() {
    return this.call<Settings>('get_settings');
  }
  setSettings(settings: Settings) {
    return this.call<Settings>('set_settings', { settings });
  }
  exportRaw(mask: boolean) {
    return this.call<string | null>('export_raw', { mask });
  }
}

let instance: Api | null = null;

export async function api(): Promise<Api> {
  if (instance) return instance;
  if (isTauri()) {
    instance = new TauriApi();
  } else {
    const { MockApi } = await import('./mock/mock');
    instance = new MockApi();
  }
  return instance;
}
