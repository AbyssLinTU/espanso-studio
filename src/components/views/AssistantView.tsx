import { useEffect, useRef, useState } from 'react';
import { create } from 'zustand';
import { Send, Square, Plus, AlertTriangle, FileText, Check, Settings as SettingsIcon } from 'lucide-react';
import { useStore } from '../../store/useStore';
import { AssistantService } from '../../services/AssistantService';
import { SettingsService } from '../../services/SettingsService';
import { extractMacroProposal, hasInvalidProposalBlock, proposalRunsCode } from '../../parsers';
import type { AssistantEvent, MacroProposal } from '../../types';

interface ChatEntry {
  id: number;
  role: 'user' | 'assistant';
  content: string;
  sources: string[];
  error: string | null;
}

interface ChatState {
  entries: ChatEntry[];
  busy: boolean;
  send: (text: string) => Promise<void>;
  cancel: () => Promise<void>;
  reset: () => void;
}

let nextId = 1;
let cancelled = false;

const useChat = create<ChatState>((set, get) => ({
  entries: [],
  busy: false,
  reset: () => {
    if (get().busy) return;
    set({ entries: [] });
  },
  cancel: async () => {
    if (!get().busy) return;
    cancelled = true;
    await AssistantService.cancel();
  },
  send: async (text) => {
    if (get().busy) return;
    cancelled = false;
    const history = get().entries
      .filter((e) => !e.error || e.content)
      .map((e) => ({ role: e.role, content: e.content }));
    const userEntry: ChatEntry = { id: nextId++, role: 'user', content: text, sources: [], error: null };
    const replyId = nextId++;
    const reply: ChatEntry = { id: replyId, role: 'assistant', content: '', sources: [], error: null };
    set((s) => ({ entries: [...s.entries, userEntry, reply], busy: true }));

    const patch = (fn: (e: ChatEntry) => ChatEntry) =>
      set((s) => ({ entries: s.entries.map((e) => (e.id === replyId ? fn(e) : e)) }));

    const onEvent = (event: AssistantEvent) => {
      if (event.type === 'delta') patch((e) => ({ ...e, content: e.content + event.text }));
      else if (event.type === 'sources') patch((e) => ({ ...e, sources: event.sources }));
      else if (event.type === 'error' && !cancelled) patch((e) => ({ ...e, error: event.message }));
    };

    try {
      await AssistantService.ask([...history.filter((m) => m.content), { role: 'user', content: text }], onEvent);
    } catch (e) {
      onEvent({ type: 'error', message: e instanceof Error ? e.message : String(e) });
    } finally {
      set({ busy: false });
    }
  },
}));

type Segment = { kind: 'text' | 'code'; value: string };

function splitSegments(content: string): Segment[] {
  const segments: Segment[] = [];
  const pattern = /```[^\n]*\n([\s\S]*?)(?:```|$)/g;
  let last = 0;
  for (const m of content.matchAll(pattern)) {
    const start = m.index ?? 0;
    if (start > last) segments.push({ kind: 'text', value: content.slice(last, start) });
    segments.push({ kind: 'code', value: m[1].replace(/\n$/, '') });
    last = start + m[0].length;
  }
  if (last < content.length) segments.push({ kind: 'text', value: content.slice(last) });
  return segments;
}

const ProposalCard = ({ proposal }: { proposal: MacroProposal }) => {
  const applyProposal = useStore((s) => s.applyProposal);
  const runsCode = proposalRunsCode(proposal);
  const options = (Object.entries(proposal.triggerOptions) as [string, boolean][])
    .filter(([, v]) => v)
    .map(([k]) => k);

  return (
    <div className="mt-3 rounded-2xl border border-[#27272A] bg-[#0B0B0C] p-4">
      <div className="text-[11px] font-medium text-[#A1A1AA] mb-3">Proposed macro</div>
      <div className="space-y-3 text-[13px]">
        <div>
          <div className="text-[11px] text-[#A1A1AA] mb-1">Trigger</div>
          <code className="px-2 py-1 rounded-lg bg-[#121214] border border-[#27272A] text-[#F4F4F5]">
            {proposal.trigger}
          </code>
          {options.length > 0 && (
            <span className="ml-2 text-[11px] text-[#A1A1AA]">{options.join(', ')}</span>
          )}
        </div>
        <div>
          <div className="text-[11px] text-[#A1A1AA] mb-1">Replace</div>
          <pre className="whitespace-pre-wrap break-words px-3 py-2 rounded-lg bg-[#121214] border border-[#27272A] text-[#F4F4F5] font-mono text-[12px]">
            {proposal.replace}
          </pre>
        </div>
        {proposal.variables.length > 0 && (
          <div>
            <div className="text-[11px] text-[#A1A1AA] mb-1">Variables</div>
            <ul className="space-y-1">
              {proposal.variables.map((v) => (
                <li key={v.name} className="px-3 py-2 rounded-lg bg-[#121214] border border-[#27272A] text-[12px]">
                  <span className="text-[#F4F4F5] font-medium">{v.name}</span>
                  <span className="ml-2 text-[#6366F1]">{v.type}</span>
                  {Object.entries(v.params).map(([k, val]) => (
                    <div key={k} className="font-mono text-[#A1A1AA] break-words">
                      {k}: {val}
                    </div>
                  ))}
                </li>
              ))}
            </ul>
          </div>
        )}
        {runsCode && (
          <div className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-[12px] text-amber-300">
            <AlertTriangle size={14} className="mt-0.5 shrink-0" />
            <span>This macro runs a shell command or script on your computer. Review it before saving.</span>
          </div>
        )}
        <button
          onClick={() => applyProposal(proposal)}
          className="flex items-center gap-2 px-4 py-2 rounded-xl bg-[#6366F1] text-white text-[13px] font-medium hover:bg-[#5558E6] transition-colors"
        >
          <Check size={14} />
          Apply
        </button>
      </div>
    </div>
  );
};

const MessageBubble = ({ entry, streaming }: { entry: ChatEntry; streaming: boolean }) => {
  const isUser = entry.role === 'user';
  const proposal = !isUser && !streaming ? extractMacroProposal(entry.content) : null;
  const unreadable = !isUser && !streaming && !proposal && hasInvalidProposalBlock(entry.content);
  const segments = splitSegments(entry.content);

  return (
    <div className={`flex ${isUser ? 'justify-end' : 'justify-start'}`}>
      <div
        className={`max-w-[85%] rounded-2xl px-4 py-3 text-[14px] leading-relaxed border ${
          isUser
            ? 'bg-[#6366F1] text-white border-[#6366F1]'
            : 'bg-[#121214] text-[#F4F4F5] border-[#27272A]'
        }`}
      >
        {segments.map((seg, i) =>
          seg.kind === 'code' ? (
            <pre
              key={i}
              className="my-2 overflow-x-auto rounded-lg bg-[#0B0B0C] border border-[#27272A] px-3 py-2 font-mono text-[12px]"
            >
              {seg.value}
            </pre>
          ) : (
            <p key={i} className="whitespace-pre-wrap break-words">
              {seg.value}
            </p>
          ),
        )}
        {streaming && entry.content === '' && !entry.error && (
          <span className="text-[#A1A1AA] text-[13px]">Thinking...</span>
        )}
        {entry.error && (
          <div className="mt-2 flex items-start gap-2 text-[13px] text-red-400">
            <AlertTriangle size={14} className="mt-0.5 shrink-0" />
            <span>{entry.error}</span>
          </div>
        )}
        {entry.sources.length > 0 && (
          <div className="mt-3 flex flex-wrap gap-2">
            {entry.sources.map((s) => (
              <span
                key={s}
                className="flex items-center gap-1 px-2 py-1 rounded-lg bg-[#0B0B0C] border border-[#27272A] text-[11px] text-[#A1A1AA]"
              >
                <FileText size={11} />
                {s}
              </span>
            ))}
          </div>
        )}
        {proposal && <ProposalCard proposal={proposal} />}
        {unreadable && (
          <div className="mt-2 text-[12px] text-[#71717A]">
            The proposed macro could not be read, ask the assistant to fix the format
          </div>
        )}
      </div>
    </div>
  );
};

export const AssistantView = () => {
  const entries = useChat((s) => s.entries);
  const busy = useChat((s) => s.busy);
  const send = useChat((s) => s.send);
  const reset = useChat((s) => s.reset);
  const cancel = useChat((s) => s.cancel);
  const setCurrentView = useStore((s) => s.setCurrentView);
  const [input, setInput] = useState('');
  const [configured, setConfigured] = useState(true);
  const [emptyFor, setEmptyFor] = useState<number | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let active = true;
    AssistantService.isAgentConfigured().then((ok) => {
      if (active) setConfigured(ok);
    });
    return () => {
      active = false;
    };
  }, []);

  const last = entries[entries.length - 1];
  const answeredWithoutSources =
    !busy && !!last && last.role === 'assistant' && last.content !== '' && !last.error && last.sources.length === 0;

  useEffect(() => {
    if (!answeredWithoutSources || last === undefined) return;
    const id = last.id;
    let active = true;
    SettingsService.indexStatus()
      .then((status) => {
        if (active) setEmptyFor(status.chunks === 0 ? id : null);
      })
      .catch(() => {
        if (active) setEmptyFor(null);
      });
    return () => {
      active = false;
    };
  }, [answeredWithoutSources, last]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ block: 'end' });
  }, [entries]);

  const submit = () => {
    const text = input.trim();
    if (!text || busy) return;
    setInput('');
    void send(text);
  };

  return (
    <div className="h-full w-full flex flex-col text-[#F4F4F5]">
      <div className="flex items-center justify-between px-8 py-5 border-b border-[#27272A]">
        <h1 className="text-[18px] font-semibold">Assistant</h1>
        <button
          onClick={reset}
          disabled={busy}
          className="flex items-center gap-2 px-3 py-2 rounded-xl bg-[#121214] border border-[#27272A] text-[13px] text-[#A1A1AA] hover:text-white hover:bg-[#1C1C1F] transition-colors disabled:opacity-50"
        >
          <Plus size={14} />
          New chat
        </button>
      </div>

      {!configured && (
        <div className="mx-8 mt-4 flex items-center justify-between gap-4 rounded-xl border border-amber-500/30 bg-amber-500/10 px-4 py-3 text-[13px] text-amber-300">
          <span>No API key is set for the agent. Add one in Settings to use the assistant.</span>
          <button
            onClick={() => setCurrentView('settings')}
            className="flex items-center gap-2 shrink-0 px-3 py-1.5 rounded-lg bg-[#121214] border border-[#27272A] text-[#F4F4F5] hover:bg-[#1C1C1F] transition-colors"
          >
            <SettingsIcon size={13} />
            Open Settings
          </button>
        </div>
      )}

      <div className="flex-1 overflow-y-auto px-8 py-6 space-y-4">
        {entries.length === 0 && (
          <div className="h-full flex items-center justify-center text-[14px] text-[#A1A1AA]">
            Ask about Espanso or describe a macro you want to create.
          </div>
        )}
        {entries.map((e, i) => (
          <MessageBubble key={e.id} entry={e} streaming={busy && i === entries.length - 1} />
        ))}
        {answeredWithoutSources && emptyFor === last?.id && (
          <div className="flex items-center justify-between gap-4 rounded-xl border border-[#27272A] bg-[#121214] px-4 py-2 text-[12px] text-[#A1A1AA]">
            <span>Documentation index is empty. Open Settings and press Rebuild.</span>
            <button
              onClick={() => setCurrentView('settings')}
              className="shrink-0 px-3 py-1 rounded-lg bg-[#0B0B0C] border border-[#27272A] text-[#F4F4F5] hover:bg-[#1C1C1F] transition-colors"
            >
              Open Settings
            </button>
          </div>
        )}
        <div ref={endRef} />
      </div>

      <div className="px-8 pb-6 pt-2">
        <div className="flex items-end gap-3 rounded-2xl border border-[#27272A] bg-[#121214] px-4 py-3 focus-within:border-[#6366F1] transition-colors">
          <textarea
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                submit();
              }
            }}
            rows={2}
            placeholder="Message the assistant. Enter to send, Shift+Enter for a new line."
            className="flex-1 resize-none bg-transparent text-[14px] text-[#F4F4F5] placeholder:text-[#52525B] outline-none"
          />
          {busy ? (
            <button
              onClick={() => void cancel()}
              aria-label="Stop"
              className="p-2 rounded-xl bg-[#27272A] text-white hover:bg-[#3F3F46] transition-colors"
            >
              <Square size={16} />
            </button>
          ) : (
            <button
              onClick={submit}
              disabled={input.trim() === ''}
              aria-label="Send"
              className="p-2 rounded-xl bg-[#6366F1] text-white hover:bg-[#5558E6] transition-colors disabled:opacity-40"
            >
              <Send size={16} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
