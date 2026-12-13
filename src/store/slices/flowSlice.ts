import type { StateCreator } from 'zustand';
import {
  addEdge,
  applyNodeChanges,
  applyEdgeChanges,
} from '@xyflow/react';
import type { Node, Edge } from '@xyflow/react';
import type { AppState, FlowSlice, Variable } from '../../types';

export const createFlowSlice: StateCreator<AppState, [], [], FlowSlice> = (set, get) => ({
  nodes: [],
  edges: [],
  past: [],
  future: [],

  takeSnapshot: () => {
    const { nodes, edges, past } = get();
    const newPast = [...past.slice(-49), { nodes: [...nodes], edges: [...edges] }];
    set({ past: newPast, future: [] });
  },

  undo: () => {
    const { past, future, nodes, edges } = get();
    if (past.length === 0) return;

    const previous = past[past.length - 1];
    const newPast = past.slice(0, past.length - 1);
    
    set({
      nodes: previous.nodes,
      edges: previous.edges,
      past: newPast,
      future: [{ nodes, edges }, ...future].slice(0, 50),
    });
    
    if (get().editorMode === 'blueprint') {
      get().syncBlueprintToQuick();
    }
  },

  redo: () => {
    const { past, future, nodes, edges } = get();
    if (future.length === 0) return;

    const next = future[0];
    const newFuture = future.slice(1);

    set({
      nodes: next.nodes,
      edges: next.edges,
      past: [...past, { nodes, edges }].slice(-50),
      future: newFuture,
    });

    if (get().editorMode === 'blueprint') {
      get().syncBlueprintToQuick();
    }
  },

  onNodesChange: (changes) => {
    const isSignificant = changes.some(c => c.type !== 'select');
    if (isSignificant) {
      get().takeSnapshot();
    }
    set({ nodes: applyNodeChanges(changes, get().nodes) });
  },
  onEdgesChange: (changes) => {
    get().takeSnapshot();
    set({ edges: applyEdgeChanges(changes, get().edges) });
  },
  onConnect: (connection) => {
    get().takeSnapshot();
    set({ edges: addEdge(connection, get().edges) });
  },
  setNodes: (nodes) => set({ nodes }),
  setEdges: (edges) => set({ edges }),
  addNode: (type, position, label) => {
    get().takeSnapshot();
    const newNode: Node = {
      id: `${type}-${Date.now()}`,
      type: 'customNode',
      position,
      data: { 
        label: label || type,
        nodeType: type
      },
      selected: true,
    };
    
    const currentNodes = get().nodes.map(n => ({ ...n, selected: false }));
    set({ nodes: [...currentNodes, newNode] });
  },
  updateNodeData: (id, newData) => {
    const s = get();
    s.takeSnapshot();
    const newNodes = s.nodes.map(n => 
      n.id === id ? { ...n, data: { ...n.data, ...newData } } : n
    );
    set({ nodes: newNodes });
    if (s.editorMode === 'blueprint') {
      get().syncBlueprintToQuick();
    }
  },

  syncQuickToBlueprint: () => {
    const { triggerText, replaceText } = get();
    
    const triggerNode: Node = {
      id: `trigger-start`,
      type: 'customNode',
      position: { x: 100, y: 150 },
      data: { label: triggerText || ':keyword', nodeType: 'trigger', originalText: triggerText },
      selected: false,
    };

    const newNodes: Node[] = [triggerNode];
    const newEdges: Edge[] = [];
    let lastNodeId = triggerNode.id;
    let currentX = 450;

    const tokens = replaceText.split(/(\{\{[^}]+\}\})/g).filter(t => t);

    tokens.forEach((token, index) => {
      const isVariable = token.startsWith('{{') && token.endsWith('}}');
      let nodeType = 'T';
      let label = token;

      if (isVariable) {
        const fullVarName = token.slice(2, -2).trim();
        const varName = fullVarName.split('.')[0];
        const varConfig = get().variables.find(v => v.name === varName);

        if (varConfig) {
          if (varConfig.type === 'date') { nodeType = 'D'; label = 'Date Gen'; }
          else if (varConfig.type === 'shell') { 
            if (varConfig.params.cmd?.startsWith('python "') || varConfig.params.cmd?.startsWith('python ')) {
              nodeType = '#';
              label = 'Python Script';
            } else {
              nodeType = '$';
              label = 'Shell Cmd';
            }
          }
          else if (varConfig.type === 'clipboard') { nodeType = 'C'; label = 'Clipboard'; }
          else if (varConfig.type === 'form') { nodeType = 'F'; label = 'Form Input'; }
          else if (varConfig.type === 'random') { nodeType = '?'; label = 'Random Pick'; }
          else if (varConfig.type === 'script') { nodeType = '#'; label = 'Python Script'; }
          else if (varConfig.type === 'echo') { nodeType = '&'; label = 'Concat'; }
        } else {
          nodeType = 'T'; label = `Var: ${varName}`; 
        }
      }

        const newNode: Node = {
          id: `node-${Date.now()}-${index}`,
          type: 'customNode',
          position: { x: currentX, y: 150 },
          data: { 
            label, 
            nodeType, 
            originalText: token,
            varName: isVariable ? token.slice(2, -2).trim() : undefined,
            ...(isVariable ? (get().variables.find(v => v.name === token.slice(2, -2).trim().split('.')[0])?.params || {}) : {}),
            ...(nodeType === '#' && isVariable ? { 
              path: get().variables.find(v => v.name === token.slice(2, -2).trim().split('.')[0])?.params.path || 
                    get().variables.find(v => v.name === token.slice(2, -2).trim().split('.')[0])?.params.cmd?.match(/python\s+"?([^"]+)"?/)?.[1] || 
                    '' 
            } : {}),
            ...(nodeType === 'T' && !isVariable ? { text: token } : {})
          },
          selected: false,
        };

      newNodes.push(newNode);
      newEdges.push({
        id: `edge-${lastNodeId}-${newNode.id}`,
        source: lastNodeId,
        target: newNode.id,
      });

      lastNodeId = newNode.id;
      currentX += 350;
    });

    set({ nodes: newNodes, edges: newEdges });
  },

  syncBlueprintToQuick: () => {
    const { nodes, edges } = get();
    const triggerNode = nodes.find(n => n.data.nodeType === 'trigger');
    
    if (!triggerNode) return;
    
    if (triggerNode.data.label && triggerNode.data.label !== 'Trigger') {
      set({ triggerText: triggerNode.data.label as string });
    }

    let compiledText = '';
    let currentId = triggerNode.id;
    const visited = new Set<string>();
    const newVars: Variable[] = [];

    while (currentId) {
      if (visited.has(currentId)) break;
      visited.add(currentId);

      const edge = edges.find(e => e.source === currentId);
      if (!edge) break;

      const nextNode = nodes.find(n => n.id === edge.target);
      if (!nextNode || visited.has(nextNode.id)) break;

      const nType = nextNode.data.nodeType;
      const nData = nextNode.data;

      if (nType === 'T') {
        compiledText += (nData.text || '');
      } else {
        const varName = (nData.varName as string) || `var_${nextNode.id.split('-').pop()}`;
        compiledText += nType === 'F' ? `{{${varName}.value}}` : `{{${varName}}}`;

        let varType: Variable['type'] = 'date';
        let params: Record<string, string> = {};

        if (nType === 'D') { varType = 'date'; params = { format: (nData.format as string) || '%Y-%m-%d' }; }
        else if (nType === '$') { varType = 'shell'; params = { cmd: (nData.cmd as string) || 'echo "hello"' }; }
        else if (nType === 'C') { varType = 'clipboard'; params = {}; }
        else if (nType === 'F') { varType = 'form'; params = { layout: (nData.layout as string) || (nData.title ? `[[${nData.title}]]` : 'Prompt: [[value]]') }; }
        else if (nType === '?') { varType = 'random'; params = { choices: (nData.choices as string) || 'A,B,C' }; }
        else if (nType === '#') { 
          varType = 'shell'; 
          const cleanPath = (nData.path as string) || 'script.py';
          params = { cmd: `python "${cleanPath}"` }; 
        }
        else if (nType === '&') { varType = 'echo'; params = { echo: (nData.echo as string) || 'concat' }; }

        newVars.push({
          id: nextNode.id,
          name: varName,
          type: varType,
          params
        });
      }

      currentId = nextNode.id;
    }

    set({ replaceText: compiledText, variables: newVars });
  },
});
