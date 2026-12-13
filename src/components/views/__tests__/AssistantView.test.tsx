import { describe, it, expect, beforeEach, vi } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { AssistantView } from '../AssistantView';
import { useStore } from '../../../store/useStore';

const invoke = vi.hoisted(() => vi.fn());
const channels = vi.hoisted(() => ({ current: null as null | { onmessage: (e: unknown) => void } }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke,
  Channel: class {
    onmessage: (e: unknown) => void = () => {};
    constructor() {
      channels.current = this;
    }
  },
}));

let finishAsk: () => void = () => {};
let chunks = 5;

const setup = () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === 'get_settings')
      return { settings: { agent: { preset: 'ollama' } }, agentKeySet: true, embeddingsKeySet: false };
    if (cmd === 'index_status')
      return { chunks, embeddedChunks: 0, updatedAt: null, embeddingModel: null, vectorsEnabled: false };
    if (cmd === 'assistant_ask') return new Promise<void>((resolve) => (finishAsk = resolve));
    if (cmd === 'assistant_cancel') {
      finishAsk();
      return undefined;
    }
    return undefined;
  });
};

const sendMessage = async (text = 'hi') => {
  fireEvent.change(screen.getByPlaceholderText(/Message the assistant/), { target: { value: text } });
  fireEvent.click(screen.getByLabelText('Send'));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith('assistant_ask', expect.anything()));
};

describe('AssistantView', () => {
  beforeEach(() => {
    invoke.mockReset();
    chunks = 5;
    setup();
  });

  it('stops a running answer and keeps the partial text', async () => {
    render(<AssistantView />);
    await sendMessage();
    channels.current?.onmessage({ type: 'delta', text: 'partial answer' });
    fireEvent.click(await screen.findByLabelText('Stop'));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('assistant_cancel'));
    expect(await screen.findByLabelText('Send')).toBeInTheDocument();
    expect(screen.getByText('partial answer')).toBeInTheDocument();
  });

  it('resets busy when the request fails', async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'assistant_ask') throw new Error('boom');
      if (cmd === 'get_settings')
        return { settings: { agent: { preset: 'ollama' } }, agentKeySet: true, embeddingsKeySet: false };
      return undefined;
    });
    render(<AssistantView />);
    await sendMessage();
    expect(await screen.findByText('boom')).toBeInTheDocument();
    expect(screen.getByLabelText('Send')).toBeInTheDocument();
  });

  it('shows a note when the proposed macro cannot be read', async () => {
    render(<AssistantView />);
    await sendMessage();
    channels.current?.onmessage({ type: 'delta', text: 'Try\n```json\n{oops\n```' });
    channels.current?.onmessage({ type: 'sources', sources: ['a.md'] });
    finishAsk();
    expect(
      await screen.findByText('The proposed macro could not be read, ask the assistant to fix the format'),
    ).toBeInTheDocument();
  });

  it('shows the empty index banner when there are no sources and no chunks', async () => {
    chunks = 0;
    useStore.setState({ currentView: 'assistant' });
    render(<AssistantView />);
    await sendMessage();
    channels.current?.onmessage({ type: 'delta', text: 'answer' });
    finishAsk();
    expect(await screen.findByText('Documentation index is empty. Open Settings and press Rebuild.')).toBeInTheDocument();
    fireEvent.click(screen.getAllByText('Open Settings').pop() as HTMLElement);
    expect(useStore.getState().currentView).toBe('settings');
  });

  it('hides the banner when the index has chunks', async () => {
    render(<AssistantView />);
    await sendMessage();
    channels.current?.onmessage({ type: 'delta', text: 'answer' });
    finishAsk();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('index_status', undefined));
    expect(screen.queryByText(/Documentation index is empty/)).toBeNull();
  });
});
