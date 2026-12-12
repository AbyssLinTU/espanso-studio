import type { TriggerOptions, Variable } from './macro';

export interface ChatMessage {
  role: 'user' | 'assistant';
  content: string;
}

export type AssistantEvent =
  | { type: 'delta'; text: string }
  | { type: 'sources'; sources: string[] }
  | { type: 'done' }
  | { type: 'error'; message: string };

export interface ProposalVariable {
  name: string;
  type: Variable['type'];
  params: Record<string, string>;
}

export interface MacroProposal {
  trigger: string;
  replace: string;
  triggerOptions: TriggerOptions;
  variables: ProposalVariable[];
}
