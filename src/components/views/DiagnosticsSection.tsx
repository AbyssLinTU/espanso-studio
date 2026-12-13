import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { DiagnosticsService } from "../../services/DiagnosticsService";
import type { DiagnosticsReport, Trace } from "../../types";

const primaryBtn =
  "px-4 py-2 rounded-xl text-[13px] font-medium bg-[#6366F1] text-white hover:bg-[#5558E6] transition-all disabled:opacity-50 disabled:cursor-not-allowed";
const ghostBtn =
  "px-4 py-2 rounded-xl text-[13px] font-medium bg-[#18181B] border border-[#27272A] text-[#E4E4E7] hover:bg-[#27272A] transition-all disabled:opacity-50 disabled:cursor-not-allowed";

const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

const statusColor = (status: string) =>
  status === "ok"
    ? "text-[#34D399]"
    : status === "cancelled"
      ? "text-[#F59E0B]"
      : "text-[#F87171]";

const formatMs = (ms: number | null | undefined) =>
  ms == null ? "n/a" : `${ms} ms`;

const TraceItem = ({ trace }: { trace: Trace }) => {
  const [open, setOpen] = useState(false);
  const time = new Date(trace.startedAt).toLocaleTimeString();
  return (
    <li className="rounded-xl border border-[#27272A] bg-[#18181B] px-4 py-3 text-[12px] text-[#A1A1AA]">
      <button
        type="button"
        className="flex w-full items-center gap-3 text-left"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span className="text-[#71717A]">{time}</span>
        <span className="flex-1 truncate text-[#E4E4E7]">{trace.question}</span>
        <span className={statusColor(trace.status)}>{trace.status}</span>
      </button>
      {open && (
        <div className="mt-3 flex flex-col gap-2">
          <div>Model: {trace.model}</div>
          <div>
            First token: {formatMs(trace.firstTokenMs)}, total:{" "}
            {formatMs(trace.totalMs)}, output: {trace.outputChars} chars
          </div>
          <div>Vectors used: {trace.vectorsUsed ? "yes" : "no"}</div>
          <div>
            <div className="text-[#E4E4E7]">Sources</div>
            {trace.hits.length === 0 ? (
              <div>No sources retrieved</div>
            ) : (
              <ul>
                {trace.hits.map((h, i) => (
                  <li key={i}>
                    {h.source} &gt; {h.heading} ({h.score.toFixed(3)}, {h.via})
                  </li>
                ))}
              </ul>
            )}
          </div>
          {trace.error && (
            <div className="text-[#F87171]">Error: {trace.error}</div>
          )}
          <div>
            <div className="text-[#E4E4E7]">Answer</div>
            <pre className="whitespace-pre-wrap break-words font-sans text-[12px] text-[#A1A1AA]">
              {trace.answer || "(empty)"}
            </pre>
          </div>
        </div>
      )}
    </li>
  );
};

export const DiagnosticsSection = () => {
  const [report, setReport] = useState<DiagnosticsReport | null>(null);
  const [running, setRunning] = useState(false);
  const [runError, setRunError] = useState<string | null>(null);
  const [traces, setTraces] = useState<Trace[]>([]);
  const [tracesOpen, setTracesOpen] = useState(false);
  const [tracesError, setTracesError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setTraces(await DiagnosticsService.traces());
      setTracesError(null);
    } catch (e) {
      setTracesError(errorText(e));
    }
  }, []);

  useEffect(() => {
    if (tracesOpen) void refresh();
  }, [tracesOpen, refresh]);

  const run = async () => {
    setRunning(true);
    setRunError(null);
    setReport(null);
    try {
      setReport(await DiagnosticsService.run());
    } catch (e) {
      setRunError(errorText(e));
    } finally {
      setRunning(false);
    }
  };

  const clear = async () => {
    try {
      await DiagnosticsService.clearTraces();
      setTraces([]);
    } catch (e) {
      toast.error(errorText(e));
    }
  };

  return (
    <section className="flex flex-col gap-4" aria-label="Diagnostics">
      <div>
        <h2 className="text-[18px] font-bold text-[#F4F4F5]">Diagnostics</h2>
        <p className="text-[13px] text-[#71717A]">
          Check that the agent and embeddings work and inspect recent assistant
          calls. Everything stays on this computer.
        </p>
      </div>
      <div className="flex flex-col gap-3 rounded-2xl border border-[#27272A] bg-[#111113] p-5">
        <div className="flex items-center gap-3">
          <button
            type="button"
            className={primaryBtn}
            disabled={running}
            onClick={run}
          >
            {running ? "Running..." : "Run self-test"}
          </button>
          {running && (
            <span
              className="h-4 w-4 animate-spin rounded-full border-2 border-[#27272A] border-t-[#6366F1]"
              role="progressbar"
              aria-label="Self-test running"
            />
          )}
        </div>
        {runError && (
          <div className="text-[12px] text-[#F87171]" role="alert">
            {runError}
          </div>
        )}
        {report && (
          <ul className="flex flex-col gap-2" aria-label="Self-test results">
            {report.steps.map((step, i) => (
              <li
                key={i}
                className="rounded-xl border border-[#27272A] bg-[#18181B] px-4 py-3 text-[12px]"
              >
                <div className="flex items-center gap-3">
                  <span
                    className={`font-medium ${step.ok ? "text-[#34D399]" : "text-[#F87171]"}`}
                  >
                    {step.ok ? "OK" : "FAILED"}
                  </span>
                  <span className="flex-1 text-[#E4E4E7]">{step.name}</span>
                  <span className="text-[#71717A]">{formatMs(step.ms)}</span>
                </div>
                {step.detail && (
                  <div className="mt-2 flex flex-col gap-0.5 text-[#A1A1AA]">
                    {step.detail.split("\n").map((line, j) => (
                      <div key={j}>{line}</div>
                    ))}
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
        <div className="flex items-center gap-3 pt-2">
          <button
            type="button"
            className={ghostBtn}
            aria-expanded={tracesOpen}
            onClick={() => setTracesOpen(!tracesOpen)}
          >
            {tracesOpen ? "Hide assistant calls" : "Show assistant calls"}
          </button>
          {tracesOpen && (
            <>
              <button type="button" className={ghostBtn} onClick={refresh}>
                Refresh
              </button>
              <button type="button" className={ghostBtn} onClick={clear}>
                Clear
              </button>
            </>
          )}
        </div>
        {tracesOpen && (
          <div className="flex flex-col gap-2">
            {tracesError && (
              <div className="text-[12px] text-[#F87171]" role="alert">
                {tracesError}
              </div>
            )}
            {traces.length === 0 && !tracesError ? (
              <div className="text-[12px] text-[#71717A]">
                No assistant calls recorded yet
              </div>
            ) : (
              <ul className="flex flex-col gap-2" aria-label="Assistant calls">
                {traces.map((t) => (
                  <TraceItem key={t.id} trace={t} />
                ))}
              </ul>
            )}
          </div>
        )}
      </div>
    </section>
  );
};
