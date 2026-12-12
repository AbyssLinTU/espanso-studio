import type { MacroProposal, ProposalVariable } from '../types';

const VARIABLE_TYPES: ReadonlyArray<ProposalVariable['type']> = [
  'date',
  'shell',
  'clipboard',
  'form',
  'random',
  'script',
  'echo',
];

const FENCE_PATTERN = /```json[^\S\r\n]*\r?\n([\s\S]*?)\r?\n?```/gi;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function coerceParam(value: unknown): string | null {
  if (typeof value === 'string') return value;
  if (typeof value === 'number' && Number.isFinite(value)) return String(value);
  if (typeof value === 'boolean') return String(value);
  if (Array.isArray(value) && value.every((item) => typeof item === 'string')) {
    return (value as string[]).join(',');
  }
  return null;
}

function parseStringRecord(value: unknown): Record<string, string> | null {
  if (!isRecord(value)) return null;
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(value)) {
    const coerced = coerceParam(v);
    if (coerced === null) return null;
    out[k] = coerced;
  }
  return out;
}

function parseTriggerOptions(value: unknown): MacroProposal['triggerOptions'] | null {
  if (value === undefined) return { word: false, case: false, prop_case: false };
  if (!isRecord(value)) return null;
  const result = { word: false, case: false, prop_case: false };
  for (const key of ['word', 'case', 'prop_case'] as const) {
    const v = value[key];
    if (v === undefined) continue;
    if (typeof v !== 'boolean') return null;
    result[key] = v;
  }
  return result;
}

function parseVariable(value: unknown): ProposalVariable | null {
  if (!isRecord(value)) return null;
  const { name, type, params } = value;
  if (typeof name !== 'string' || name.trim() === '') return null;
  if (typeof type !== 'string' || !VARIABLE_TYPES.includes(type as ProposalVariable['type'])) return null;
  const parsedParams = params === undefined ? {} : parseStringRecord(params);
  if (!parsedParams) return null;
  return { name: name.trim(), type: type as ProposalVariable['type'], params: parsedParams };
}

export function parseMacroProposal(value: unknown): MacroProposal | null {
  if (!isRecord(value)) return null;
  const { trigger, replace, triggerOptions, variables } = value;
  if (typeof trigger !== 'string' || trigger.trim() === '') return null;
  if (typeof replace !== 'string' || replace.trim() === '') return null;
  const options = parseTriggerOptions(triggerOptions);
  if (!options) return null;
  let vars: ProposalVariable[] = [];
  if (variables !== undefined) {
    if (!Array.isArray(variables)) return null;
    const parsed = variables.map(parseVariable);
    if (parsed.some((v) => v === null)) return null;
    vars = parsed as ProposalVariable[];
    if (new Set(vars.map((v) => v.name)).size !== vars.length) return null;
  }
  return { trigger, replace, triggerOptions: options, variables: vars };
}

export function extractMacroProposal(text: string): MacroProposal | null {
  const matches = Array.from(text.matchAll(FENCE_PATTERN));
  for (let i = matches.length - 1; i >= 0; i--) {
    try {
      const proposal = parseMacroProposal(JSON.parse(matches[i][1]));
      if (proposal) return proposal;
    } catch {
      continue;
    }
  }
  return null;
}

export function hasInvalidProposalBlock(text: string): boolean {
  const hasBlock = new RegExp(FENCE_PATTERN.source, 'i').test(text);
  return hasBlock && extractMacroProposal(text) === null;
}

export function proposalRunsCode(proposal: MacroProposal): boolean {
  return proposal.variables.some((v) => v.type === 'shell' || v.type === 'script');
}
