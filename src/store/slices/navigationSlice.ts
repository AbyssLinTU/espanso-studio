import type { StateCreator } from 'zustand';
import type { AppState, NavigationSlice } from '../../types';

export const createNavigationSlice: StateCreator<AppState, [], [], NavigationSlice> = (set, get) => ({
  currentView: 'home',
  editorMode: 'quick',

  previewCollapsed: false,
  nodesCollapsed: false,
  propsCollapsed: false,

  setCurrentView: (v) => set({ currentView: v }),
  setEditorMode: (m) => {
    const s = get();
    if (s.editorMode === 'quick' && m === 'blueprint') {
      s.syncQuickToBlueprint();
    } else if (s.editorMode === 'blueprint' && m === 'quick') {
      s.syncBlueprintToQuick();
    }
    set({ editorMode: m });
  },
  setPreviewCollapsed: (val) => set({ previewCollapsed: val }),
  setNodesCollapsed: (val) => set({ nodesCollapsed: val }),
  setPropsCollapsed: (val) => set({ propsCollapsed: val }),
  togglePreview: () => set((s) => ({ previewCollapsed: !s.previewCollapsed })),
  toggleNodes: () => set((s) => ({ nodesCollapsed: !s.nodesCollapsed })),
  toggleProps: () => set((s) => ({ propsCollapsed: !s.propsCollapsed })),
});
