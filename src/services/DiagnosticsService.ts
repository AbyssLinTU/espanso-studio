import { invoke } from '@tauri-apps/api/core';
import type { DiagnosticsReport, Trace } from '../types';

async function call<T>(cmd: string): Promise<T> {
  try {
    return await invoke<T>(cmd);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : 'Unknown error');
  }
}

export const DiagnosticsService = {
  run: () => call<DiagnosticsReport>('run_diagnostics'),
  traces: async (): Promise<Trace[]> => {
    const list = await call<Trace[]>('assistant_traces');
    return [...list].sort((a, b) => b.startedAt - a.startedAt || b.id - a.id);
  },
  clearTraces: () => call<void>('clear_assistant_traces'),
};
