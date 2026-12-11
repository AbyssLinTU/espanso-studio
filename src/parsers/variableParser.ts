import type { Variable, YamlItemNode } from '../types';
import { nodeItems, readField } from './yamlNode';
import { parseParams } from './paramsParser';

export function parseVariable(node: YamlItemNode): Variable {
  const name = String(readField(node, 'name') ?? '');
  return {
    id: name,
    name,
    type: String(readField(node, 'type') ?? '') as Variable['type'],
    params: parseParams(readField(node, 'params')),
  };
}

export function parseVariables(varsNode: unknown): Variable[] {
  return nodeItems(varsNode).map(parseVariable);
}
