import { describe, it, expect, beforeEach, vi } from 'vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import '@testing-library/jest-dom/vitest';
import { SettingsView } from '../SettingsView';
import { embeddingChanged } from '../../../services/SettingsService';
import type { AppSettings } from '../../../types';
import { useStore } from '../../../store/useStore';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('sonner', () => ({ toast: { success: vi.fn(), error: vi.fn() } }));

const baseSettings = {
  agent: { preset: 'openai', baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
  embeddings: { preset: 'openai', baseUrl: 'https://api.openai.com/v1', model: 'text-embedding-3-small' },
  includeMacros: true,
};

const setup = (agentKeySet: boolean, embeddingModel: string | null) => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === 'get_settings') return { settings: baseSettings, agentKeySet, embeddingsKeySet: false };
    if (cmd === 'index_status')
      return { chunks: 10, embeddedChunks: 10, updatedAt: null, embeddingModel: embeddingModel, vectorsEnabled: true };
    if (cmd === 'rebuild_index')
      return { chunks: 12, embeddedChunks: 12, updatedAt: null, embeddingModel: 'text-embedding-3-small', vectorsEnabled: true };
    return undefined;
  });
};

describe('embeddingChanged', () => {
  const settings = baseSettings as unknown as AppSettings;
  const status = {
    chunks: 1,
    embeddedChunks: 1,
    updatedAt: null,
    embeddingModel: 'text-embedding-3-small',
    vectorsEnabled: true,
  };

  it('treats a missing base url as unchanged', () => {
    expect(embeddingChanged(status, settings)).toBe(false);
  });

  it('detects a base url change', () => {
    expect(embeddingChanged({ ...status, embeddingBaseUrl: 'https://other.example/v1' }, settings)).toBe(true);
    expect(embeddingChanged({ ...status, embeddingBaseUrl: 'https://api.openai.com/v1/' }, settings)).toBe(false);
  });
});

describe('SettingsView', () => {
  beforeEach(() => {
    invoke.mockReset();
    useStore.setState({ macros: [{ trigger: ':a', replace: 'b', folder: 'X' }] });
  });

  it('shows saved state without exposing the key', async () => {
    setup(true, null);
    render(<SettingsView />);
    expect(await screen.findByText('Key saved')).toBeInTheDocument();
    expect(screen.getAllByText('Replace').length).toBe(1);
    expect(screen.getAllByText('Remove').length).toBe(1);
  });

  it('fills base url from preset', async () => {
    setup(false, null);
    render(<SettingsView />);
    await screen.findByText('Agent');
    const selects = screen.getAllByLabelText('Provider') as HTMLSelectElement[];
    fireEvent.change(selects[0], { target: { value: 'ollama' } });
    const urls = screen.getAllByLabelText('Base URL') as HTMLInputElement[];
    expect(urls[0].value).toBe('http://localhost:11434/v1');
  });

  it('autosaves edits after a debounce', async () => {
    setup(false, null);
    render(<SettingsView />);
    await screen.findByText('Agent');
    const models = screen.getAllByLabelText('Model') as HTMLInputElement[];
    fireEvent.change(models[0], { target: { value: 'gpt-x' } });
    expect(invoke).not.toHaveBeenCalledWith('save_settings', expect.anything());
    await waitFor(
      () =>
        expect(invoke).toHaveBeenCalledWith(
          'save_settings',
          expect.objectContaining({ settings: expect.objectContaining({ agent: expect.objectContaining({ model: 'gpt-x' }) }) }),
        ),
      { timeout: 2000 },
    );
  });

  it('saves pending edits on unmount', async () => {
    setup(false, null);
    const { unmount } = render(<SettingsView />);
    await screen.findByText('Agent');
    const models = screen.getAllByLabelText('Model') as HTMLInputElement[];
    fireEvent.change(models[0], { target: { value: 'gpt-y' } });
    unmount();
    expect(invoke).toHaveBeenCalledWith(
      'save_settings',
      expect.objectContaining({ settings: expect.objectContaining({ agent: expect.objectContaining({ model: 'gpt-y' }) }) }),
    );
  });

  it('warns about plain http on remote hosts only', async () => {
    setup(false, null);
    render(<SettingsView />);
    await screen.findByText('Agent');
    const urls = screen.getAllByLabelText('Base URL') as HTMLInputElement[];
    expect(screen.queryByText('Plain http sends your key unencrypted')).toBeNull();
    fireEvent.change(urls[0], { target: { value: 'http://example.com/v1' } });
    expect(screen.getByText('Plain http sends your key unencrypted')).toBeInTheDocument();
    fireEvent.change(urls[0], { target: { value: 'http://localhost:11434/v1' } });
    expect(screen.queryByText('Plain http sends your key unencrypted')).toBeNull();
    fireEvent.change(urls[0], { target: { value: 'http://127.0.0.1:1/v1' } });
    expect(screen.queryByText('Plain http sends your key unencrypted')).toBeNull();
  });

  it('rebuilds with macros when included', async () => {
    setup(false, 'text-embedding-3-small');
    render(<SettingsView />);
    await screen.findByText('Agent');
    fireEvent.click(screen.getByText('Rebuild'));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith('rebuild_index', { macros: [{ trigger: ':a', replace: 'b' }] }),
    );
  });

  it('asks for confirmation when embedding model changed', async () => {
    setup(false, 'other-model');
    render(<SettingsView />);
    await screen.findByText('Agent');
    await screen.findByText(/model other-model/);
    fireEvent.click(screen.getByText('Rebuild'));
    expect(await screen.findByText('Confirm rebuild')).toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith('rebuild_index', expect.anything());
    fireEvent.click(screen.getByText('Confirm rebuild'));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith('rebuild_index', expect.anything()));
  });
});
