import { describe, it, expect, beforeEach, vi } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { DiagnosticsSection } from '../DiagnosticsSection';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('sonner', () => ({ toast: { success: vi.fn(), error: vi.fn() } }));

const traceBase = {
  vectorsUsed: true,
  hits: [{ source: 'assistant.md', heading: 'Search', score: 0.0321, via: 'hybrid' }],
  firstTokenMs: 420,
  totalMs: 1800,
  outputChars: 12,
  error: null,
};

let traces: unknown[] = [];

beforeEach(() => {
  traces = [
    { ...traceBase, id: 1, startedAt: 1000, question: 'old question', model: 'm1', answer: 'old answer', status: 'ok' },
    { ...traceBase, id: 2, startedAt: 2000, question: 'new question', model: 'm2', answer: '', status: 'error', error: 'HTTP 503' },
  ];
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === 'run_diagnostics')
      return {
        steps: [
          { name: 'Agent settings', ok: true, detail: 'preset openai', ms: 1 },
          { name: 'Embedding call', ok: false, detail: 'HTTP 401\nbad key', ms: 250 },
        ],
      };
    if (cmd === 'assistant_traces') return traces;
    if (cmd === 'clear_assistant_traces') {
      traces = [];
      return undefined;
    }
    return undefined;
  });
});

describe('DiagnosticsSection', () => {
  it('runs the self-test and shows steps', async () => {
    render(<DiagnosticsSection />);
    fireEvent.click(screen.getByText('Run self-test'));
    await waitFor(() => expect(screen.getByText('Embedding call')).toBeInTheDocument());
    expect(screen.getByText('OK')).toBeInTheDocument();
    expect(screen.getByText('FAILED')).toBeInTheDocument();
    expect(screen.getByText('250 ms')).toBeInTheDocument();
    expect(screen.getByText('bad key')).toBeInTheDocument();
  });

  it('shows a run error', async () => {
    invoke.mockRejectedValueOnce('exploded');
    render(<DiagnosticsSection />);
    fireEvent.click(screen.getByText('Run self-test'));
    expect(await screen.findByRole('alert')).toHaveTextContent('exploded');
  });

  it('lists assistant calls newest first and expands details', async () => {
    render(<DiagnosticsSection />);
    fireEvent.click(screen.getByText('Show assistant calls'));
    const items = await screen.findAllByText(/question$/);
    expect(items.map((i) => i.textContent)).toEqual(['new question', 'old question']);
    fireEvent.click(screen.getByText('new question'));
    expect(screen.getByText('Error: HTTP 503')).toBeInTheDocument();
    expect(screen.getByText(/assistant.md > Search \(0.032, hybrid\)/)).toBeInTheDocument();
    expect(screen.getByText(/First token: 420 ms/)).toBeInTheDocument();
  });

  it('clears the list', async () => {
    render(<DiagnosticsSection />);
    fireEvent.click(screen.getByText('Show assistant calls'));
    await screen.findByText('new question');
    fireEvent.click(screen.getByText('Clear'));
    expect(await screen.findByText('No assistant calls recorded yet')).toBeInTheDocument();
  });

  it('refreshes the list', async () => {
    render(<DiagnosticsSection />);
    fireEvent.click(screen.getByText('Show assistant calls'));
    await screen.findByText('new question');
    traces = [];
    fireEvent.click(screen.getByText('Refresh'));
    expect(await screen.findByText('No assistant calls recorded yet')).toBeInTheDocument();
  });
});
