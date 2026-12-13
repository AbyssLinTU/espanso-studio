import { invoke } from '@tauri-apps/api/core';
import type {
  AppSettings,
  ConnectionKind,
  IndexStatus,
  MacroText,
  SettingsPayload,
} from '../types';

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : 'Unknown error');
  }
}

export const SettingsService = {
  getSettings: () => call<SettingsPayload>('get_settings'),
  saveSettings: (settings: AppSettings) => call<void>('save_settings', { settings }),
  setApiKey: (kind: ConnectionKind, key: string) => call<void>('set_api_key', { kind, key }),
  clearApiKey: (kind: ConnectionKind) => call<void>('clear_api_key', { kind }),
  testConnection: (kind: ConnectionKind) => call<string>('test_connection', { kind }),
  indexStatus: () => call<IndexStatus>('index_status'),
  rebuildIndex: (macros: MacroText[]) => call<IndexStatus>('rebuild_index', { macros }),
  clearIndex: () => call<IndexStatus>('clear_index'),
};

const normalizeUrl = (url: string) => url.trim().replace(/\/+$/, '');

export function embeddingChanged(
  status: IndexStatus | null,
  settings: AppSettings,
): boolean {
  if (!status || !status.embeddingModel) return false;
  if (status.embeddingModel !== settings.embeddings.model.trim()) return true;
  if (status.embeddingBaseUrl == null) return false;
  return normalizeUrl(status.embeddingBaseUrl) !== normalizeUrl(settings.embeddings.baseUrl);
}
