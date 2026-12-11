export interface CustomNodeData {
  nodeType: string;
  label?: string;
  varName?: string;
  text?: string;
  format?: string;
  cmd?: string;
  layout?: string;
  title?: string;
  choices?: string;
  path?: string;
  echo?: string;
  [key: string]: unknown;
}
