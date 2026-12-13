import { describe, it, expect } from 'vitest';
import type { MacroProposal } from '../../types';
import { extractMacroProposal, hasInvalidProposalBlock, parseMacroProposal, proposalRunsCode } from '../macroProposal';

const valid: MacroProposal = {
  trigger: ':today',
  replace: 'Today is {{d}}',
  triggerOptions: { word: true, case: false, prop_case: false },
  variables: [{ name: 'd', type: 'date', params: { format: '%Y-%m-%d' } }],
};

describe('parseMacroProposal', () => {
  it('accepts a valid proposal', () => {
    expect(parseMacroProposal(valid)).toEqual(valid);
  });

  it('fills defaults for missing options and variables', () => {
    const p = parseMacroProposal({ trigger: ':a', replace: 'b' });
    expect(p).toEqual({
      trigger: ':a',
      replace: 'b',
      triggerOptions: { word: false, case: false, prop_case: false },
      variables: [],
    });
  });

  it('rejects empty trigger or replace', () => {
    expect(parseMacroProposal({ ...valid, trigger: ' ' })).toBeNull();
    expect(parseMacroProposal({ ...valid, replace: '' })).toBeNull();
    expect(parseMacroProposal({ ...valid, trigger: 5 })).toBeNull();
  });

  it('rejects unknown variable types', () => {
    const bad = { ...valid, variables: [{ name: 'x', type: 'python', params: {} }] };
    expect(parseMacroProposal(bad)).toBeNull();
  });

  it('rejects params that cannot be coerced', () => {
    const bad = { ...valid, variables: [{ name: 'x', type: 'shell', params: { cmd: { a: 1 } } }] };
    expect(parseMacroProposal(bad)).toBeNull();
    const mixed = { ...valid, variables: [{ name: 'x', type: 'random', params: { choices: ['a', 1] } }] };
    expect(parseMacroProposal(mixed)).toBeNull();
  });

  it('coerces numbers, booleans and string arrays to strings', () => {
    const p = parseMacroProposal({
      ...valid,
      variables: [
        { name: 'x', type: 'shell', params: { n: 5, b: true, choices: ['a', 'b'] } },
      ],
    });
    expect(p?.variables[0].params).toEqual({ n: '5', b: 'true', choices: 'a,b' });
  });

  it('rejects duplicate variable names', () => {
    const dup = {
      ...valid,
      variables: [
        { name: 'x', type: 'date', params: {} },
        { name: 'x', type: 'echo', params: {} },
      ],
    };
    expect(parseMacroProposal(dup)).toBeNull();
  });

  it('rejects non-boolean trigger options', () => {
    expect(parseMacroProposal({ ...valid, triggerOptions: { word: 'yes' } })).toBeNull();
  });

  it('rejects non-objects and malformed variables', () => {
    expect(parseMacroProposal(null)).toBeNull();
    expect(parseMacroProposal([])).toBeNull();
    expect(parseMacroProposal({ ...valid, variables: 'x' })).toBeNull();
    expect(parseMacroProposal({ ...valid, variables: [{ type: 'date', params: {} }] })).toBeNull();
  });
});

describe('extractMacroProposal', () => {
  it('extracts from a fenced json block', () => {
    const text = 'Here you go\n```json\n' + JSON.stringify(valid, null, 2) + '\n```\nDone.';
    expect(extractMacroProposal(text)).toEqual(valid);
  });

  it('returns null without a block or with invalid json', () => {
    expect(extractMacroProposal('no block')).toBeNull();
    expect(extractMacroProposal('```json\n{oops\n```')).toBeNull();
    expect(extractMacroProposal('```json\n{"trigger":"","replace":"x"}\n```')).toBeNull();
  });

  it('ignores non-json fences', () => {
    expect(extractMacroProposal('```yaml\ntrigger: a\n```')).toBeNull();
  });
});

describe('hasInvalidProposalBlock', () => {
  it('detects a json block that does not parse as a proposal', () => {
    expect(hasInvalidProposalBlock('x\n```json\n{oops\n```')).toBe(true);
    expect(hasInvalidProposalBlock('```json\n{"trigger":"","replace":"x"}\n```')).toBe(true);
  });

  it('is false without a block or with a valid one', () => {
    expect(hasInvalidProposalBlock('plain text')).toBe(false);
    expect(hasInvalidProposalBlock('```yaml\na: 1\n```')).toBe(false);
    expect(hasInvalidProposalBlock('```json\n' + JSON.stringify(valid) + '\n```')).toBe(false);
  });
});

describe('proposalRunsCode', () => {
  it('flags shell and script variables', () => {
    expect(proposalRunsCode(valid)).toBe(false);
    const shell = parseMacroProposal({
      ...valid,
      variables: [{ name: 's', type: 'shell', params: { cmd: 'ls' } }],
    });
    expect(shell && proposalRunsCode(shell)).toBe(true);
  });
});
