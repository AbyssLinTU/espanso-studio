export type YamlItemNode = Record<string, unknown> & {
  items?: unknown[];
  get?: (key: string) => unknown;
  word?: boolean;
  case_sensitive?: boolean;
  propagate_case?: boolean;
  vars?: unknown;
  trigger?: string;
  replace?: unknown;
  folder?: string;
};

export interface YamlParamItem {
  key?: { value?: string };
  value?: {
    value?: string;
    items?: Array<{ value?: string }>;
  };
}
