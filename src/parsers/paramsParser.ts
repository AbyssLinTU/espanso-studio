import type { YamlParamItem } from '../types';

export function parseParams(paramsNode: unknown): Record<string, unknown> {
  const paramsObj: Record<string, unknown> = {};
  if (!paramsNode) return paramsObj;

  const node = paramsNode as { items?: YamlParamItem[] };
  if ('items' in node && Array.isArray(node.items)) {
    node.items.forEach((item) => {
      let val: unknown = item.value?.value;
      if (item.value && Array.isArray(item.value.items)) {
        val = item.value.items.map((i: { value?: string }) => i.value).join(', ');
      } else if (item.value && Array.isArray(item.value)) {
        val = (item.value as Array<{ value?: string }>).map(i => typeof i === 'string' ? i : i.value).join(', ');
      }
      if (item.key?.value) {
        paramsObj[item.key.value] = val;
      }
    });
  } else {
    Object.assign(paramsObj, paramsNode);
  }
  return paramsObj;
}
