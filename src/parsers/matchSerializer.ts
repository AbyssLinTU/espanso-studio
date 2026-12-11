import type { MacroCard, Variable } from '../types';

export function serializeVariable(variable: Variable) {
  const output: { name: string; type: string; params: Record<string, unknown> } = {
    name: variable.name,
    type: variable.type,
    params: { ...variable.params },
  };

  if (variable.type === 'form' && !output.params.layout && output.params.title) {
    output.params.layout = `[[${String(output.params.title)}]]`;
    delete output.params.title;
  }

  if (variable.type === 'random' && typeof output.params.choices === 'string') {
    output.params.choices = output.params.choices.split(',').map((c: string) => c.trim()).filter(Boolean);
  }

  return output;
}

export function serializeMatch(macro: MacroCard) {
  const match: Record<string, unknown> = {
    trigger: macro.trigger,
    replace: macro.replace,
  };

  if (macro.folder) match.folder = macro.folder;
  if (macro.triggerOptions?.word) match.word = true;
  if (macro.triggerOptions?.case) match.case_sensitive = true;
  if (macro.triggerOptions?.prop_case) match.propagate_case = true;

  if (macro.variables && macro.variables.length > 0) {
    match.vars = macro.variables.map(serializeVariable);
  }

  return match;
}

export function serializeMatches(macros: MacroCard[]) {
  return macros.map(serializeMatch);
}
