import type { StateCreator } from 'zustand';
import type { AppState, EditorSlice } from '../../types';

export const createEditorSlice: StateCreator<AppState, [], [], EditorSlice> = (set, get) => ({
  originalTriggerText: null,
  triggerText: '',
  triggerOptions: { word: false, case: false, prop_case: false },
  replaceText: '',
  variables: [],

  parserError: null,

  setTriggerText: (t) => set({ triggerText: t }),
  setTriggerOptions: (opts) => set((s) => ({ triggerOptions: { ...s.triggerOptions, ...opts } })),
  setReplaceText: (t) => {
    set({ replaceText: t });
    get().reconcileVariables();
  },

  setVariables: (vars) => set({ variables: vars }),
  addVariable: (varObj) => {
    const vars = get().variables;
    if (!vars.find(v => v.id === varObj.id)) {
      set({ variables: [...vars, varObj] });
    }
  },
  updateVariable: (id, key, value) => {
    const vars = get().variables.map(v => 
      v.id === id ? { ...v, params: { ...v.params, [key]: value } } : v
    );
    set({ variables: vars });
  },
  renameVariable: (id, newName) => {
    const state = get();
    const targetVar = state.variables.find(v => v.id === id);
    if (!targetVar || !newName.trim()) return;

    const oldName = targetVar.name;
    if (oldName === newName) return;

    const newVars = state.variables.map(v => v.id === id ? { ...v, name: newName } : v);
    
    const escapedOldName = oldName.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    const regex = new RegExp(`\\{\\{${escapedOldName}\\}\\}`, 'g');
    const newText = state.replaceText.replace(regex, `{{${newName}}}`);

    set({ variables: newVars, replaceText: newText });
  },
  removeVariable: (id) => {
    set({ variables: get().variables.filter(v => v.id !== id) });
  },
  reconcileVariables: () => {
    const state = get();
    const activeVariableNames = new Set<string>();
    const matches = state.replaceText.matchAll(/\{\{([^}]+)\}\}/g);
    
    for (const match of matches) {
      const baseName = match[1].trim().split('.')[0];
      activeVariableNames.add(baseName);
    }

    const cleanedVariables = state.variables.filter(v => 
      activeVariableNames.has(v.name.split('.')[0])
    );

    if (cleanedVariables.length !== state.variables.length) {
      set({ variables: cleanedVariables });
    }
  },
  setParserError: (e) => set({ parserError: e }),
  applyProposal: (proposal) => {
    set({
      originalTriggerText: null,
      triggerText: proposal.trigger,
      replaceText: proposal.replace,
      triggerOptions: { ...proposal.triggerOptions },
      variables: proposal.variables.map((v, i) => ({
        id: `${v.name}-${i}`,
        name: v.name,
        type: v.type,
        params: { ...v.params },
      })),
      parserError: null,
      editorMode: 'quick',
      currentView: 'editor',
    });
  },
});
