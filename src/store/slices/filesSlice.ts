import type { StateCreator } from 'zustand';
import { toast } from 'sonner';
import type { AppState, FilesSlice, MacroCard } from '../../types';

export const createFilesSlice: StateCreator<AppState, [], [], FilesSlice> = (set, get) => ({
  activeFile: null,
  fileList: [],
  macros: [],

  setActiveFile: (f) => set({ activeFile: f }),
  setFileList: (files) => set({ fileList: files }),
  setMacros: (macros) => set({ macros }),

  deleteMacro: (trigger) => {
    const s = get();
    const newMacros = s.macros.filter(m => m.trigger !== trigger);
    set({ macros: newMacros });
    toast.success('Macro deleted');
    window.dispatchEvent(new CustomEvent('espanso-save'));
  },

  editMacro: (macro) => {
    set({
      originalTriggerText: macro.trigger,
      triggerText: macro.trigger,
      replaceText: macro.replace,
      triggerOptions: macro.triggerOptions || { word: false, case: false, prop_case: false },
      variables: macro.variables || [],
      editorMode: 'quick',
      currentView: 'editor'
    });
  },

  resetEditor: () => {
    set({
      originalTriggerText: null,
      triggerText: '',
      replaceText: '',
      triggerOptions: { word: false, case: false, prop_case: false },
      variables: [],
      editorMode: 'quick',
      currentView: 'editor'
    });
  },

  saveMacro: () => {
    const s = get();
    if (s.editorMode === 'blueprint') {
      s.syncBlueprintToQuick();
    }
    
    setTimeout(() => {
      const state = get();
      if (!state.triggerText.trim() || !state.replaceText.trim()) {
        toast.error('Trigger and replacement cannot be empty');
        return;
      }

      for (const v of state.variables) {
        if (v.type === 'random' && (!v.params.choices || v.params.choices.trim() === '')) {
          toast.error(`Variable "${v.name}" (random) must have at least one choice.`);
          return;
        }
        if (v.type === 'form') {
           const hasLayout = v.params.layout && v.params.layout.trim() !== '[[Input]]' && v.params.layout.trim() !== '';
           const hasTitle = v.params.title && v.params.title.trim() !== '';
           if (!hasLayout && !hasTitle) {
              toast.error(`Variable "${v.name}" (form) must have a prompt or layout.`);
              return;
           }
        }
      }

      const newMacro: MacroCard = { 
        trigger: state.triggerText, 
        replace: state.replaceText,
        triggerOptions: state.triggerOptions,
        variables: state.variables
      };
      const existsIndex = state.originalTriggerText 
        ? state.macros.findIndex(m => m.trigger === state.originalTriggerText)
        : state.macros.findIndex(m => m.trigger === state.triggerText);
      
      let updatedMacros;
      if (existsIndex !== -1) {
        updatedMacros = [...state.macros];
        updatedMacros[existsIndex] = newMacro;
        toast.success('Macro updated successfully');
      } else {
        updatedMacros = [newMacro, ...state.macros];
        toast.success('Macro created successfully');
      }
      
      set({ 
        macros: updatedMacros,
        originalTriggerText: null,
        triggerText: '',
        replaceText: '',
        currentView: 'home' 
      });
      window.dispatchEvent(new CustomEvent('espanso-save'));
    }, 0);
  },
});
