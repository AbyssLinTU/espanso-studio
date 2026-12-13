import type { YamlItemNode } from '../types';

export function readField(node: YamlItemNode, key: string): unknown {
  return node.get?.(key) ?? node[key];
}

export function nodeItems(node: unknown): YamlItemNode[] {
  if (!node) return [];
  const candidate = node as { items?: unknown };
  if (Array.isArray(candidate.items)) return candidate.items as YamlItemNode[];
  if (Array.isArray(node)) return node as YamlItemNode[];
  return [];
}
