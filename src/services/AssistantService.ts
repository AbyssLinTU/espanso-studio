import type { AssistantEvent, ChatMessage } from '../types';
import { safeInvoke } from './EspansoService';

interface AgentSettingsView {
  settings: { agent: { preset: string } };
  agentKeySet: boolean;
}

export const AssistantService = {
  async ask(messages: ChatMessage[], onEvent: (event: AssistantEvent) => void): Promise<void> {
    try {
      const { invoke, Channel } = await import('@tauri-apps/api/core');
      const channel = new Channel<AssistantEvent>();
      channel.onmessage = onEvent;
      await invoke('assistant_ask', { messages, onEvent: channel });
    } catch (e) {
      onEvent({ type: 'error', message: e instanceof Error ? e.message : String(e) });
    }
  },

  async cancel(): Promise<void> {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('assistant_cancel');
    } catch {
      return;
    }
  },

  async isAgentConfigured(): Promise<boolean> {
    const view = await safeInvoke<AgentSettingsView>('get_settings');
    if (!view) return true;
    if (view.agentKeySet) return true;
    return view.settings.agent.preset === 'ollama' || view.settings.agent.preset === 'custom';
  },
};
