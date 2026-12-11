import { parseDocument, stringify } from 'yaml';
import type { MacroCard } from '../types';
import { parseMatches, serializeMatches } from '../parsers';

export async function safeInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<T>(cmd, args);
  } catch (e) {
    console.warn(`[Tauri IPC] ${cmd} failed:`, e);
    return null;
  }
}

export const EspansoService = {
  async listFiles(): Promise<string[] | null> {
    return await safeInvoke<string[]>('list_yaml_files');
  },

  async readFile(filename: string): Promise<string | null> {
    return await safeInvoke<string>('read_file', { filename });
  },

  async saveFile(filename: string, content: string): Promise<void | null> {
    return await safeInvoke<void>('save_file', { filename, content });
  },

  async restart(): Promise<void | null> {
    return await safeInvoke<void>('restart_espanso');
  },

  async checkInstalled(): Promise<boolean> {
    const res = await safeInvoke<boolean>('check_espanso_installed');
    return res === true;
  },

  async install(): Promise<string> {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<string>('install_espanso');
  },

  parseYaml(content: string): MacroCard[] {
    try {
      const doc = parseDocument(content);
      return parseMatches(doc.get('matches'));
    } catch (e) {
      console.error('YAML Parse Error:', e);
      throw e;
    }
  },

  stringifyYaml(macros: MacroCard[]) {
    return stringify({ matches: serializeMatches(macros) });
  }
};
