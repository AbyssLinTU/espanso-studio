import { describe, it, expect, vi, beforeEach } from 'vitest';
import { DiagnosticsService } from '../DiagnosticsService';
import type { Trace } from '../../types';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const trace = (id: number, startedAt: number): Trace => ({
  id,
  startedAt,
  question: 'q',
  model: 'm',
  vectorsUsed: false,
  hits: [],
  firstTokenMs: null,
  totalMs: 1,
  outputChars: 0,
  answer: '',
  status: 'ok',
  error: null,
});

describe('DiagnosticsService', () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it('runs the self-test command', async () => {
    invoke.mockResolvedValue({ steps: [{ name: 'a', ok: true, detail: '', ms: 1 }] });
    const report = await DiagnosticsService.run();
    expect(invoke).toHaveBeenCalledWith('run_diagnostics');
    expect(report.steps).toHaveLength(1);
  });

  it('returns traces newest first', async () => {
    invoke.mockResolvedValue([trace(1, 100), trace(3, 300), trace(2, 200)]);
    const list = await DiagnosticsService.traces();
    expect(list.map((t) => t.id)).toEqual([3, 2, 1]);
  });

  it('clears traces', async () => {
    invoke.mockResolvedValue(undefined);
    await DiagnosticsService.clearTraces();
    expect(invoke).toHaveBeenCalledWith('clear_assistant_traces');
  });

  it('turns string rejections into errors', async () => {
    invoke.mockImplementation(() => Promise.reject('boom'));
    const err = await DiagnosticsService.run().catch((e: unknown) => e);
    expect((err as Error).message).toBe('boom');
  });
});
