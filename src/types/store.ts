import type {
  Node,
  Edge,
  Connection,
  NodeChange,
  EdgeChange,
} from '@xyflow/react';
import type { MacroCard, TriggerOptions, Variable } from './macro';
import type { MacroProposal } from './assistant';

export type CurrentView = 'home' | 'editor' | 'help' | 'assistant' | 'settings';
export type EditorMode = 'quick' | 'blueprint';

export interface NavigationSlice {
  currentView: CurrentView;
  editorMode: EditorMode;
  previewCollapsed: boolean;
  nodesCollapsed: boolean;
  propsCollapsed: boolean;
  setCurrentView: (v: CurrentView) => void;
  setEditorMode: (m: EditorMode) => void;
  setPreviewCollapsed: (val: boolean) => void;
  setNodesCollapsed: (val: boolean) => void;
  setPropsCollapsed: (val: boolean) => void;
  togglePreview: () => void;
  toggleNodes: () => void;
  toggleProps: () => void;
}

export interface FilesSlice {
  activeFile: string | null;
  fileList: string[];
  macros: MacroCard[];
  setActiveFile: (f: string | null) => void;
  setFileList: (files: string[]) => void;
  setMacros: (macros: MacroCard[]) => void;
  deleteMacro: (trigger: string) => void;
  editMacro: (macro: MacroCard) => void;
  resetEditor: () => void;
  saveMacro: () => void;
}

export interface EditorSlice {
  originalTriggerText: string | null;
  triggerText: string;
  triggerOptions: TriggerOptions;
  replaceText: string;
  variables: Variable[];
  parserError: string | null;
  setTriggerText: (t: string) => void;
  setTriggerOptions: (opts: Partial<TriggerOptions>) => void;
  setReplaceText: (t: string) => void;
  setVariables: (vars: Variable[]) => void;
  addVariable: (variable: Variable) => void;
  updateVariable: (id: string, key: string, value: string) => void;
  renameVariable: (id: string, newName: string) => void;
  removeVariable: (id: string) => void;
  reconcileVariables: () => void;
  setParserError: (e: string | null) => void;
  applyProposal: (proposal: MacroProposal) => void;
}

export interface FlowSlice {
  nodes: Node[];
  edges: Edge[];
  past: { nodes: Node[]; edges: Edge[] }[];
  future: { nodes: Node[]; edges: Edge[] }[];
  undo: () => void;
  redo: () => void;
  takeSnapshot: () => void;
  onNodesChange: (changes: NodeChange[]) => void;
  onEdgesChange: (changes: EdgeChange[]) => void;
  onConnect: (connection: Connection) => void;
  setNodes: (nodes: Node[]) => void;
  setEdges: (edges: Edge[]) => void;
  addNode: (type: string, position: { x: number; y: number }, label?: string) => void;
  updateNodeData: (id: string, newData: Record<string, unknown>) => void;
  syncQuickToBlueprint: () => void;
  syncBlueprintToQuick: () => void;
}

export type AppState = NavigationSlice & FilesSlice & EditorSlice & FlowSlice;
