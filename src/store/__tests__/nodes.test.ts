import { describe, it, expect, beforeEach } from 'vitest';
import { parse } from 'yaml';
import type { Node, Edge } from '@xyflow/react';
import { useStore } from '../useStore';
import { EspansoService } from '../../services/EspansoService';

const triggerNode = (label = ':go'): Node => ({
  id: 'trigger-start',
  type: 'customNode',
  position: { x: 0, y: 0 },
  data: { label, nodeType: 'trigger' },
});

const makeNode = (id: string, nodeType: string, data: Record<string, unknown> = {}): Node => ({
  id,
  type: 'customNode',
  position: { x: 0, y: 0 },
  data: { label: nodeType, nodeType, ...data },
});

const chain = (...middle: Node[]) => {
  const nodes = [triggerNode(), ...middle];
  const edges: Edge[] = nodes.slice(1).map((n, i) => ({
    id: 'e' + i,
    source: nodes[i].id,
    target: n.id,
  }));
  return { nodes, edges };
};

const compile = (...middle: Node[]) => {
  const { nodes, edges } = chain(...middle);
  useStore.setState({ nodes, edges, editorMode: 'blueprint' });
  useStore.getState().syncBlueprintToQuick();
  const { triggerText, replaceText, variables, triggerOptions } = useStore.getState();
  const yaml = EspansoService.stringifyYaml([
    { trigger: triggerText, replace: replaceText, triggerOptions, variables },
  ]);
  const match = (parse(yaml) as { matches: Record<string, unknown>[] }).matches[0];
  return { triggerText, replaceText, variables, yaml, match };
};

describe('node types: blueprint to YAML', () => {
  beforeEach(() => {
    useStore.setState({
      editorMode: 'blueprint',
      triggerText: '',
      replaceText: '',
      variables: [],
      triggerOptions: { word: false, case: false, prop_case: false },
      nodes: [],
      edges: [],
      past: [],
      future: [],
    });
  });

  it('trigger node sets the trigger keyword', () => {
    const r = compile();
    expect(r.triggerText).toBe(':go');
    expect(r.match.trigger).toBe(':go');
  });

  it('trigger node with the default label keeps the existing trigger', () => {
    useStore.setState({ triggerText: ':keep' });
    const { nodes, edges } = chain();
    nodes[0].data.label = 'Trigger';
    useStore.setState({ nodes, edges });
    useStore.getState().syncBlueprintToQuick();
    expect(useStore.getState().triggerText).toBe(':keep');
  });

  it('T text node writes plain text without variables', () => {
    const r = compile(makeNode('T-1', 'T', { text: 'Hello world' }));
    expect(r.replaceText).toBe('Hello world');
    expect(r.variables).toHaveLength(0);
    expect(r.match.replace).toBe('Hello world');
    expect(r.match.vars).toBeUndefined();
  });

  it('T text node with empty text contributes nothing', () => {
    const r = compile(makeNode('T-1', 'T'));
    expect(r.replaceText).toBe('');
  });

  it('D date node creates a date variable with the given format', () => {
    const r = compile(makeNode('D-1', 'D', { varName: 'today', format: '%d.%m.%Y' }));
    expect(r.replaceText).toBe('{{today}}');
    expect(r.variables).toEqual([
      { id: 'D-1', name: 'today', type: 'date', params: { format: '%d.%m.%Y' } },
    ]);
    expect(r.match.vars).toEqual([
      { name: 'today', type: 'date', params: { format: '%d.%m.%Y' } },
    ]);
  });

  it('D date node falls back to the default format', () => {
    const r = compile(makeNode('D-1', 'D', { varName: 'today' }));
    expect(r.variables[0].params.format).toBe('%Y-%m-%d');
  });

  it('$ shell node creates a shell variable with cmd', () => {
    const r = compile(makeNode('S-1', '$', { varName: 'out', cmd: 'echo hi' }));
    expect(r.replaceText).toBe('{{out}}');
    expect(r.match.vars).toEqual([
      { name: 'out', type: 'shell', params: { cmd: 'echo hi' } },
    ]);
  });

  it('$ shell node falls back to the default command', () => {
    const r = compile(makeNode('S-1', '$', { varName: 'out' }));
    expect(r.variables[0].params.cmd).toBe('echo "hello"');
  });

  it('C clipboard node creates a clipboard variable without params', () => {
    const r = compile(makeNode('C-1', 'C', { varName: 'clip' }));
    expect(r.replaceText).toBe('{{clip}}');
    expect(r.variables[0].type).toBe('clipboard');
    expect(r.variables[0].params).toEqual({});
    expect((r.match.vars as { type: string }[])[0].type).toBe('clipboard');
  });

  it('F form node uses .value in the placeholder and the layout param', () => {
    const r = compile(makeNode('F-1', 'F', { varName: 'form', layout: 'Name [[value]]' }));
    expect(r.replaceText).toBe('{{form.value}}');
    expect(r.variables[0]).toMatchObject({
      name: 'form',
      type: 'form',
      params: { layout: 'Name [[value]]' },
    });
    expect((r.match.vars as { params: { layout: string } }[])[0].params.layout).toBe(
      'Name [[value]]'
    );
  });

  it('F form node builds layout from a legacy title', () => {
    const r = compile(makeNode('F-1', 'F', { varName: 'form', title: 'Age' }));
    expect(r.variables[0].params.layout).toBe('[[Age]]');
  });

  it('F form node falls back to the default prompt', () => {
    const r = compile(makeNode('F-1', 'F', { varName: 'form' }));
    expect(r.variables[0].params.layout).toBe('Prompt: [[value]]');
  });

  it('? random node writes choices as a YAML array', () => {
    const r = compile(makeNode('R-1', '?', { varName: 'pick', choices: 'a,b,c' }));
    expect(r.replaceText).toBe('{{pick}}');
    expect(r.variables[0].params.choices).toBe('a,b,c');
    const vars = r.match.vars as { type: string; params: { choice?: string[]; choices?: string[] } }[];
    expect(vars[0].type).toBe('random');
    const list = vars[0].params.choices ?? vars[0].params.choice;
    expect(list).toEqual(['a', 'b', 'c']);
  });

  it('? random node falls back to default choices', () => {
    const r = compile(makeNode('R-1', '?', { varName: 'pick' }));
    expect(r.variables[0].params.choices).toBe('A,B,C');
  });

  it('# python node becomes a shell variable running the script', () => {
    const r = compile(makeNode('P-1', '#', { varName: 'py', path: 'tool.py' }));
    expect(r.replaceText).toBe('{{py}}');
    expect(r.variables[0]).toMatchObject({
      type: 'shell',
      params: { cmd: 'python "tool.py"' },
    });
  });

  it('# python node falls back to script.py', () => {
    const r = compile(makeNode('P-1', '#', { varName: 'py' }));
    expect(r.variables[0].params.cmd).toBe('python "script.py"');
  });

  it('& concat node creates an echo variable', () => {
    const r = compile(makeNode('E-1', '&', { varName: 'joined', echo: 'A {{x}} B' }));
    expect(r.replaceText).toBe('{{joined}}');
    expect(r.match.vars).toEqual([
      { name: 'joined', type: 'echo', params: { echo: 'A {{x}} B' } },
    ]);
  });

  it('& concat node falls back to the default string', () => {
    const r = compile(makeNode('E-1', '&', { varName: 'joined' }));
    expect(r.variables[0].params.echo).toBe('concat');
  });

  it('a node without varName gets a generated name', () => {
    const r = compile(makeNode('D-77', 'D'));
    expect(r.variables[0].name).toBe('var_77');
    expect(r.replaceText).toBe('{{var_77}}');
  });

  it('all node types chained keep order in text and variables', () => {
    const r = compile(
      makeNode('T-1', 'T', { text: 'A ' }),
      makeNode('D-1', 'D', { varName: 'd' }),
      makeNode('T-2', 'T', { text: ' B ' }),
      makeNode('S-1', '$', { varName: 's', cmd: 'ls' }),
      makeNode('C-1', 'C', { varName: 'c' }),
      makeNode('F-1', 'F', { varName: 'f', layout: '[[value]]' }),
      makeNode('R-1', '?', { varName: 'r', choices: 'x,y' }),
      makeNode('P-1', '#', { varName: 'p', path: 'a.py' }),
      makeNode('E-1', '&', { varName: 'e', echo: 'z' })
    );
    expect(r.replaceText).toBe('A {{d}} B {{s}}{{c}}{{f.value}}{{r}}{{p}}{{e}}');
    expect(r.variables.map((v) => v.type)).toEqual([
      'date',
      'shell',
      'clipboard',
      'form',
      'random',
      'shell',
      'echo',
    ]);
    expect((r.match.vars as unknown[]).length).toBe(7);
  });

  it('nodes disconnected from the chain are ignored', () => {
    const { nodes, edges } = chain(makeNode('T-1', 'T', { text: 'in' }));
    nodes.push(makeNode('T-2', 'T', { text: 'out' }));
    useStore.setState({ nodes, edges });
    useStore.getState().syncBlueprintToQuick();
    expect(useStore.getState().replaceText).toBe('in');
  });

  it('a cycle in the edges does not hang', () => {
    const { nodes, edges } = chain(
      makeNode('T-1', 'T', { text: 'a' }),
      makeNode('T-2', 'T', { text: 'b' })
    );
    edges.push({ id: 'loop', source: 'T-2', target: 'T-1' });
    useStore.setState({ nodes, edges });
    useStore.getState().syncBlueprintToQuick();
    expect(useStore.getState().replaceText).toBe('ab');
  });

  it('updateNodeData in blueprint mode recompiles the macro', () => {
    const { nodes, edges } = chain(makeNode('D-1', 'D', { varName: 'd' }));
    useStore.setState({ nodes, edges });
    useStore.getState().updateNodeData('D-1', { format: '%H:%M' });
    expect(useStore.getState().variables[0].params.format).toBe('%H:%M');
  });

  it('addNode creates a selected customNode for every palette type', () => {
    for (const type of ['T', 'D', '$', 'F', 'C', '?', '#', '&']) {
      useStore.setState({ nodes: [], edges: [] });
      useStore.getState().addNode(type, { x: 10, y: 20 });
      const [node] = useStore.getState().nodes;
      expect(node.type).toBe('customNode');
      expect(node.data.nodeType).toBe(type);
      expect(node.position).toEqual({ x: 10, y: 20 });
      expect(node.selected).toBe(true);
    }
  });
});

describe('node types: quick text to blueprint', () => {
  beforeEach(() => {
    useStore.setState({
      editorMode: 'quick',
      triggerText: ':go',
      replaceText: '',
      variables: [],
      nodes: [],
      edges: [],
      past: [],
      future: [],
    });
  });

  type VarInput = { name: string; type: string; params: object };

  const build = (replaceText: string, variables: VarInput[]) => {
    useStore.setState({
      replaceText,
      variables: variables.map((v, i) => ({ id: 'v' + i, ...v })) as never,
    });
    useStore.getState().syncQuickToBlueprint();
    return useStore.getState().nodes;
  };

  it('creates the trigger node first', () => {
    const nodes = build('hi', []);
    expect(nodes[0].data.nodeType).toBe('trigger');
    expect(nodes[0].data.label).toBe(':go');
  });

  it('plain text becomes a T node', () => {
    const nodes = build('hello', []);
    expect(nodes[1].data.nodeType).toBe('T');
    expect(nodes[1].data.text).toBe('hello');
  });

  it.each([
    ['date', { format: '%Y' }, 'D'],
    ['shell', { cmd: 'ls' }, '$'],
    ['shell', { cmd: 'python "a.py"' }, '#'],
    ['clipboard', {}, 'C'],
    ['form', { layout: '[[value]]' }, 'F'],
    ['random', { choices: 'a,b' }, '?'],
    ['script', { path: 'a.py' }, '#'],
    ['echo', { echo: 'x' }, '&'],
  ])('variable type %s with %j becomes node %s', (type, params, expected) => {
    const nodes = build('{{v}}', [{ name: 'v', type, params }]);
    expect(nodes).toHaveLength(2);
    expect(nodes[1].data.nodeType).toBe(expected);
    expect(nodes[1].data.varName).toBe('v');
  });

  it('form placeholder with .value resolves to the form variable', () => {
    const nodes = build('{{f.value}}', [{ name: 'f', type: 'form', params: { layout: '[[value]]' } }]);
    expect(nodes[1].data.nodeType).toBe('F');
  });

  it('unknown variable becomes a text node', () => {
    const nodes = build('{{ghost}}', []);
    expect(nodes[1].data.nodeType).toBe('T');
  });

  it('nodes are linked in a single chain', () => {
    const nodes = build('a{{v}}b', [{ name: 'v', type: 'date', params: { format: '%Y' } }]);
    const edges = useStore.getState().edges;
    expect(nodes).toHaveLength(4);
    expect(edges).toHaveLength(3);
    expect(edges[0].source).toBe('trigger-start');
    expect(edges[2].target).toBe(nodes[3].id);
  });

  it('round trip quick to blueprint to quick keeps text and variable types', () => {
    const variables = [
      { name: 'd', type: 'date', params: { format: '%Y' } },
      { name: 's', type: 'shell', params: { cmd: 'ls' } },
      { name: 'c', type: 'clipboard', params: {} },
      { name: 'r', type: 'random', params: { choices: 'a,b' } },
      { name: 'e', type: 'echo', params: { echo: 'x' } },
    ];
    const text = 'A {{d}} B {{s}} C {{c}} D {{r}} E {{e}}';
    build(text, variables);
    useStore.getState().syncBlueprintToQuick();
    const state = useStore.getState();
    expect(state.replaceText).toBe(text);
    expect(state.variables.map((v) => [v.name, v.type, v.params])).toEqual(
      variables.map((v) => [v.name, v.type, v.params])
    );
  });
});
