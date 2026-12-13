import type { MacroCard, TriggerOptions, YamlItemNode } from '../types';
import { nodeItems, readField } from './yamlNode';
import { parseVariables } from './variableParser';

export function parseTriggerOptions(node: YamlItemNode): TriggerOptions {
  return {
    word: Boolean(readField(node, 'word') ?? false),
    case: Boolean(readField(node, 'case_sensitive') ?? false),
    prop_case: Boolean(readField(node, 'propagate_case') ?? false),
  };
}

export function parseMatch(node: YamlItemNode): MacroCard {
  return {
    trigger: String(readField(node, 'trigger') ?? ''),
    replace: String(readField(node, 'replace') ?? ''),
    folder: String(readField(node, 'folder') ?? ''),
    triggerOptions: parseTriggerOptions(node),
    variables: parseVariables(readField(node, 'vars')),
  };
}

export function parseMatches(matchesNode: unknown): MacroCard[] {
  return nodeItems(matchesNode).map(parseMatch);
}
