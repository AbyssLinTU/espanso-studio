import { create } from 'zustand';
import type { AppState } from '../types';
import { createNavigationSlice } from './slices/navigationSlice';
import { createFilesSlice } from './slices/filesSlice';
import { createEditorSlice } from './slices/editorSlice';
import { createFlowSlice } from './slices/flowSlice';

export const useStore = create<AppState>()((...a) => ({
  ...createNavigationSlice(...a),
  ...createFilesSlice(...a),
  ...createEditorSlice(...a),
  ...createFlowSlice(...a),
}));
