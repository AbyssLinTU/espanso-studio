export interface MacroCard {
  trigger: string;
  replace: string;
  folder?: string;
  triggerOptions?: TriggerOptions;
  variables?: Variable[];
}

export interface TriggerOptions {
  word: boolean;
  case: boolean;
  prop_case: boolean;
}

export interface Variable {
  id: string;
  name: string;
  type: 'date' | 'shell' | 'clipboard' | 'form' | 'random' | 'script' | 'echo';
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  params: Record<string, any>;
}
