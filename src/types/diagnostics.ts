export interface DiagnosticStep {
  name: string;
  ok: boolean;
  detail: string;
  ms: number;
}

export interface DiagnosticsReport {
  steps: DiagnosticStep[];
}

export type TraceStatus = 'ok' | 'error' | 'cancelled';

export interface TraceHit {
  source: string;
  heading: string;
  score: number;
  via: string;
}

export interface Trace {
  id: number;
  startedAt: number;
  question: string;
  model: string;
  vectorsUsed: boolean;
  hits: TraceHit[];
  firstTokenMs: number | null;
  totalMs: number;
  outputChars: number;
  answer: string;
  status: TraceStatus | string;
  error: string | null;
}
