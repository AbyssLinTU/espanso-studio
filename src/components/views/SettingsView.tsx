import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { ChevronDown } from "lucide-react";
import { DiagnosticsSection } from "./DiagnosticsSection";
import {
  SettingsService,
  embeddingChanged,
} from "../../services/SettingsService";
import { useStore } from "../../store/useStore";
import { PROVIDER_PRESETS } from "../../types";
import type {
  AppSettings,
  ConnectionKind,
  IndexStatus,
  ProviderConfig,
  ProviderPreset,
} from "../../types";

const inputClass =
  "w-full bg-[#18181B] border border-[#27272A] rounded-xl px-3 py-2 text-[13px] text-[#F4F4F5] placeholder-[#52525B] focus:outline-none focus:border-[#6366F1]/60";
const primaryBtn =
  "px-4 py-2 rounded-xl text-[13px] font-medium bg-[#6366F1] text-white hover:bg-[#5558E6] transition-all disabled:opacity-50 disabled:cursor-not-allowed";
const ghostBtn =
  "px-4 py-2 rounded-xl text-[13px] font-medium bg-[#18181B] border border-[#27272A] text-[#E4E4E7] hover:bg-[#27272A] transition-all disabled:opacity-50 disabled:cursor-not-allowed";

function isInsecureRemoteUrl(url: string): boolean {
  const trimmed = url.trim();
  if (!/^http:\/\//i.test(trimmed)) return false;
  try {
    const host = new URL(trimmed).hostname.toLowerCase();
    return host !== "localhost" && host !== "127.0.0.1";
  } catch {
    return false;
  }
}

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface ProviderSectionProps {
  kind: ConnectionKind;
  title: string;
  description: string;
  config: ProviderConfig;
  keySet: boolean;
  onChange: (config: ProviderConfig) => void;
  onKeyChanged: (set: boolean) => void;
  onSaveSettings: () => Promise<boolean>;
}

const ProviderSection = ({
  kind,
  title,
  description,
  config,
  keySet,
  onChange,
  onKeyChanged,
  onSaveSettings,
}: ProviderSectionProps) => {
  const [keyInput, setKeyInput] = useState("");
  const [replacing, setReplacing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(
    null,
  );

  const showInput = !keySet || replacing;
  const id = `${kind}`;

  const selectPreset = (preset: ProviderPreset) => {
    const info = PROVIDER_PRESETS.find((p) => p.id === preset);
    onChange({
      ...config,
      preset,
      baseUrl:
        preset === "custom"
          ? config.baseUrl
          : (info?.baseUrl ?? config.baseUrl),
    });
  };

  const saveKey = async () => {
    if (!keyInput.trim()) return;
    try {
      await SettingsService.setApiKey(kind, keyInput);
      setKeyInput("");
      setReplacing(false);
      onKeyChanged(true);
      toast.success("API key saved");
    } catch (e) {
      toast.error(errorText(e));
    }
  };

  const removeKey = async () => {
    try {
      await SettingsService.clearApiKey(kind);
      setReplacing(false);
      setKeyInput("");
      onKeyChanged(false);
      toast.success("API key removed");
    } catch (e) {
      toast.error(errorText(e));
    }
  };

  const test = async () => {
    setBusy(true);
    setResult(null);
    try {
      if (!(await onSaveSettings())) return;
      const text = await SettingsService.testConnection(kind);
      setResult({ ok: true, text });
      toast.success(text);
    } catch (e) {
      setResult({ ok: false, text: errorText(e) });
      toast.error(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="flex flex-col gap-4" aria-label={title}>
      <div>
        <h2 className="text-[18px] font-bold text-[#F4F4F5]">{title}</h2>
        <p className="text-[13px] text-[#71717A]">{description}</p>
      </div>
      <div className="flex flex-col gap-3 rounded-2xl border border-[#27272A] bg-[#111113] p-5">
        <label
          className="flex flex-col gap-1.5 text-[12px] text-[#A1A1AA]"
          htmlFor={`${id}-preset`}
        >
          Provider
          <div className="relative">
            <select
              id={`${id}-preset`}
              className={`${inputClass} appearance-none pr-9 [color-scheme:dark]`}
              value={config.preset}
              onChange={(e) => selectPreset(e.target.value as ProviderPreset)}
            >
              {PROVIDER_PRESETS.map((p) => (
                <option
                  key={p.id}
                  value={p.id}
                  className="bg-[#18181B] text-[#F4F4F5]"
                >
                  {p.label}
                </option>
              ))}
            </select>
            <ChevronDown
              size={14}
              className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-[#71717A]"
            />
          </div>
        </label>
        <label
          className="flex flex-col gap-1.5 text-[12px] text-[#A1A1AA]"
          htmlFor={`${id}-url`}
        >
          Base URL
          <input
            id={`${id}-url`}
            type="text"
            className={inputClass}
            value={config.baseUrl}
            placeholder="https://host/v1"
            onChange={(e) => onChange({ ...config, baseUrl: e.target.value })}
          />
          {isInsecureRemoteUrl(config.baseUrl) && (
            <span className="text-[11px] text-[#71717A]" role="note">
              Plain http sends your key unencrypted
            </span>
          )}
        </label>
        <label
          className="flex flex-col gap-1.5 text-[12px] text-[#A1A1AA]"
          htmlFor={`${id}-model`}
        >
          Model
          <input
            id={`${id}-model`}
            type="text"
            className={inputClass}
            value={config.model}
            onChange={(e) => onChange({ ...config, model: e.target.value })}
          />
        </label>
        <div className="flex flex-col gap-1.5 text-[12px] text-[#A1A1AA]">
          <span>API key</span>
          {showInput ? (
            <div className="flex gap-2">
              <input
                type="password"
                aria-label={`${title} API key`}
                autoComplete="off"
                className={inputClass}
                value={keyInput}
                placeholder={
                  config.preset === "ollama" || config.preset === "custom"
                    ? "Optional"
                    : "Paste your key"
                }
                onChange={(e) => setKeyInput(e.target.value)}
              />
              <button
                type="button"
                className={primaryBtn}
                disabled={!keyInput.trim()}
                onClick={saveKey}
              >
                Save key
              </button>
              {keySet && (
                <button
                  type="button"
                  className={ghostBtn}
                  onClick={() => {
                    setReplacing(false);
                    setKeyInput("");
                  }}
                >
                  Cancel
                </button>
              )}
            </div>
          ) : (
            <div className="flex items-center gap-3">
              <span className="text-[13px] text-[#34D399]">Key saved</span>
              <button
                type="button"
                className={ghostBtn}
                onClick={() => setReplacing(true)}
              >
                Replace
              </button>
              <button type="button" className={ghostBtn} onClick={removeKey}>
                Remove
              </button>
            </div>
          )}
        </div>
        <div className="flex items-center gap-3 pt-1">
          <button
            type="button"
            className={ghostBtn}
            disabled={busy}
            onClick={test}
          >
            {busy ? "Testing..." : "Test connection"}
          </button>
          {result && (
            <span
              className={`text-[12px] ${result.ok ? "text-[#34D399]" : "text-[#F87171]"}`}
              role="status"
            >
              {result.text}
            </span>
          )}
        </div>
      </div>
    </section>
  );
};

export const SettingsView = () => {
  const macros = useStore((s) => s.macros);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [agentKeySet, setAgentKeySet] = useState(false);
  const [embeddingsKeySet, setEmbeddingsKeySet] = useState(false);
  const [status, setStatus] = useState<IndexStatus | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [indexBusy, setIndexBusy] = useState(false);
  const [confirming, setConfirming] = useState(false);

  const refreshStatus = useCallback(async () => {
    try {
      setStatus(await SettingsService.indexStatus());
    } catch {
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    SettingsService.getSettings()
      .then((p) => {
        if (!alive) return;
        setSettings(p.settings);
        setAgentKeySet(p.agentKeySet);
        setEmbeddingsKeySet(p.embeddingsKeySet);
      })
      .catch((e) => alive && setLoadError(errorText(e)));
    refreshStatus();
    return () => {
      alive = false;
    };
  }, [refreshStatus]);

  const persist = useCallback(async (next: AppSettings): Promise<boolean> => {
    try {
      await SettingsService.saveSettings(next);
      return true;
    } catch (e) {
      toast.error(errorText(e));
      return false;
    }
  }, []);

  const pendingRef = useRef<AppSettings | null>(null);
  const timerRef = useRef<number | null>(null);

  const flush = useCallback(() => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
    const pending = pendingRef.current;
    pendingRef.current = null;
    if (pending) void persist(pending);
  }, [persist]);

  useEffect(() => flush, [flush]);

  const update = (next: AppSettings) => {
    setSettings(next);
    setConfirming(false);
    pendingRef.current = next;
    if (timerRef.current !== null) clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(flush, 600);
  };

  if (loadError) {
    return (
      <div className="flex-1 h-full bg-[#0B0B0D] p-8 text-[13px] text-[#F87171]">
        {loadError}
      </div>
    );
  }
  if (!settings) {
    return (
      <div className="flex-1 h-full bg-[#0B0B0D] p-8 text-[13px] text-[#71717A]">
        Loading...
      </div>
    );
  }

  const changed = embeddingChanged(status, settings);

  const runRebuild = async () => {
    setIndexBusy(true);
    setConfirming(false);
    try {
      pendingRef.current = null;
      if (!(await persist(settings))) return;
      const payload = settings.includeMacros
        ? macros.map((m) => ({ trigger: m.trigger, replace: m.replace }))
        : [];
      const next = await SettingsService.rebuildIndex(payload);
      setStatus(next);
      toast.success(`Index rebuilt, ${next.chunks} chunks`);
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      setIndexBusy(false);
    }
  };

  const onRebuild = () => {
    if (changed && !confirming) {
      setConfirming(true);
      return;
    }
    runRebuild();
  };

  const onClear = async () => {
    setIndexBusy(true);
    try {
      setStatus(await SettingsService.clearIndex());
      toast.success("Index cleared");
    } catch (e) {
      toast.error(errorText(e));
    } finally {
      setIndexBusy(false);
    }
  };

  const onToggleMacros = async (value: boolean) => {
    const next = { ...settings, includeMacros: value };
    setSettings(next);
    pendingRef.current = null;
    await persist(next);
  };

  return (
    <div className="flex-1 h-full overflow-y-auto bg-[#0B0B0D] flex justify-center">
      <div className="w-full max-w-3xl px-6 pt-20 pb-12 flex flex-col gap-10">
        <h1 className="text-[28px] font-extrabold text-[#F4F4F5]">Settings</h1>

        <ProviderSection
          kind="agent"
          title="Agent"
          description="Chat model used by the assistant. Any OpenAI-compatible endpoint works."
          config={settings.agent}
          keySet={agentKeySet}
          onChange={(agent) => update({ ...settings, agent })}
          onKeyChanged={setAgentKeySet}
          onSaveSettings={() => persist(settings)}
        />

        <ProviderSection
          kind="embeddings"
          title="Embeddings"
          description="Optional. Without it, documentation search uses keywords only."
          config={settings.embeddings}
          keySet={embeddingsKeySet}
          onChange={(embeddings) => update({ ...settings, embeddings })}
          onKeyChanged={setEmbeddingsKeySet}
          onSaveSettings={() => persist(settings)}
        />

        <section className="flex flex-col gap-4" aria-label="Index">
          <div>
            <h2 className="text-[18px] font-bold text-[#F4F4F5]">Index</h2>
            <p className="text-[13px] text-[#71717A]">
              Local search index built from the bundled docs.
            </p>
          </div>
          <div className="flex flex-col gap-3 rounded-2xl border border-[#27272A] bg-[#111113] p-5">
            <label className="flex items-center gap-2 text-[13px] text-[#E4E4E7]">
              <input
                type="checkbox"
                checked={settings.includeMacros}
                onChange={(e) => onToggleMacros(e.target.checked)}
              />
              Include my macros
            </label>
            <div className="text-[12px] text-[#A1A1AA]" role="status">
              {status
                ? `${status.chunks} chunks, ${status.embeddedChunks} embedded${
                    status.embeddingModel
                      ? `, model ${status.embeddingModel}`
                      : ""
                  }${status.updatedAt ? `, updated ${status.updatedAt}` : ""}${
                    status.vectorsEnabled ? "" : ", keyword search only"
                  }`
                : "Index is not built yet"}
            </div>
            {confirming && (
              <div className="rounded-xl border border-[#F59E0B]/30 bg-[#F59E0B]/10 px-4 py-3 text-[12px] text-[#E4E4E7]">
                The embedding model changed since the last build. The index will
                be rebuilt from scratch.
                <div className="flex gap-2 mt-3">
                  <button
                    type="button"
                    className={primaryBtn}
                    onClick={runRebuild}
                  >
                    Confirm rebuild
                  </button>
                  <button
                    type="button"
                    className={ghostBtn}
                    onClick={() => setConfirming(false)}
                  >
                    Cancel
                  </button>
                </div>
              </div>
            )}
            <div className="flex gap-3">
              <button
                type="button"
                className={primaryBtn}
                disabled={indexBusy}
                onClick={onRebuild}
              >
                {indexBusy ? "Working..." : "Rebuild"}
              </button>
              <button
                type="button"
                className={ghostBtn}
                disabled={indexBusy}
                onClick={onClear}
              >
                Clear
              </button>
            </div>
          </div>
        </section>

        <DiagnosticsSection />
      </div>
    </div>
  );
};
