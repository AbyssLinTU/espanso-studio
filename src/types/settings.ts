export type ProviderPreset = 'openai' | 'gemini' | 'anthropic' | 'ollama' | 'openrouter' | 'custom';

export type ConnectionKind = 'agent' | 'embeddings';

export interface ProviderConfig {
  preset: ProviderPreset;
  baseUrl: string;
  model: string;
}

export interface AppSettings {
  agent: ProviderConfig;
  embeddings: ProviderConfig;
  includeMacros: boolean;
}

export interface SettingsPayload {
  settings: AppSettings;
  agentKeySet: boolean;
  embeddingsKeySet: boolean;
}

export interface IndexStatus {
  chunks: number;
  embeddedChunks: number;
  updatedAt: string | null;
  embeddingModel: string | null;
  embeddingBaseUrl?: string | null;
  vectorsEnabled: boolean;
}

export interface MacroText {
  trigger: string;
  replace: string;
}

export interface PresetInfo {
  id: ProviderPreset;
  label: string;
  baseUrl: string;
}

export const PROVIDER_PRESETS: PresetInfo[] = [
  { id: 'openai', label: 'OpenAI', baseUrl: 'https://api.openai.com/v1' },
  { id: 'gemini', label: 'Gemini', baseUrl: 'https://generativelanguage.googleapis.com/v1beta/openai' },
  { id: 'anthropic', label: 'Anthropic', baseUrl: 'https://api.anthropic.com/v1' },
  { id: 'ollama', label: 'Ollama', baseUrl: 'http://localhost:11434/v1' },
  { id: 'openrouter', label: 'OpenRouter', baseUrl: 'https://openrouter.ai/api/v1' },
  { id: 'custom', label: 'Custom', baseUrl: '' },
];
