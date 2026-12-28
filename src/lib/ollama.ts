export const DEFAULT_OLLAMA_URL = 'http://127.0.0.1:11434';

export interface LocalLlmModel {
  name: string;
  sizeBytes: number;
  modifiedAt: string;
  family?: string;
  parameterSize?: string;
  quantization?: string;
  contextLength?: number;
  capabilities: string[];
  running: boolean;
  vramBytes?: number;
  runner?: string;
}

export interface LocalLlmCatalog {
  available: boolean;
  totalLocal: number;
  runningCount: number;
  totalSizeBytes: number;
  models: LocalLlmModel[];
  error?: string;
}

export interface ModelFilterOptions {
  query?: string;
  capability?: string;
  runningOnly?: boolean;
}

interface RawOllamaTagModel {
  name?: string;
  size?: number;
  modified_at?: string;
  remote_host?: string;
  capabilities?: unknown;
  details?: {
    family?: string;
    parameter_size?: string;
    quantization_level?: string;
    context_length?: number;
    runner?: string;
  };
}

interface RawOllamaPsModel {
  name?: string;
  size_vram?: number;
  context_length?: number;
  runner?: string;
}

const CAPABILITY_LABELS: Record<string, string> = {
  completion: 'Чат / текст',
  vision: 'Зрение',
  tools: 'Инструменты',
  thinking: 'Рассуждение',
  embedding: 'Эмбеддинги',
};

function nonEmpty(value: unknown): string | undefined {
  if (typeof value !== 'string') return undefined;
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : undefined;
}

export function isLoopbackOllamaUrl(raw: string): boolean {
  try {
    const parsed = new URL(raw.trim());
    return (
      parsed.protocol === 'http:' &&
      (parsed.hostname === '127.0.0.1' ||
        parsed.hostname === 'localhost' ||
        parsed.hostname === '[::1]')
    );
  } catch {
    return false;
  }
}

export function formatModelSize(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} ГБ`;
  if (bytes >= 1_000_000) return `${Math.round(bytes / 1_000_000)} МБ`;
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} КБ`;
  return `${bytes} Б`;
}

export function formatContextLength(tokens?: number): string {
  if (!tokens || tokens <= 0) return '—';
  if (tokens >= 1_000_000) return `${Math.round(tokens / 1_048_576)}M`;
  if (tokens >= 1024) return `${Math.round(tokens / 1024)}K`;
  return String(tokens);
}

export function capabilityLabel(cap: string): string {
  return CAPABILITY_LABELS[cap] ?? cap;
}

function emptyCatalog(error: string): LocalLlmCatalog {
  return {
    available: false,
    totalLocal: 0,
    runningCount: 0,
    totalSizeBytes: 0,
    models: [],
    error,
  };
}

export function normalizeOllamaResponses(
  tagsPayload: { models?: RawOllamaTagModel[] } | null | undefined,
  psPayload?: { models?: RawOllamaPsModel[] } | null,
): LocalLlmCatalog {
  const activeMap = new Map<string, RawOllamaPsModel>();
  for (const item of psPayload?.models ?? []) {
    if (item.name) activeMap.set(item.name, item);
  }

  const rawModels = Array.isArray(tagsPayload?.models) ? tagsPayload.models : [];
  const models: LocalLlmModel[] = [];

  for (const raw of rawModels) {
    const name = nonEmpty(raw.name);
    if (!name || nonEmpty(raw.remote_host) || name.endsWith(':cloud')) {
      continue;
    }
    const active = activeMap.get(name);
    const caps = Array.isArray(raw.capabilities)
      ? Array.from(
          new Set(
            raw.capabilities
              .map((c) => nonEmpty(c)?.toLowerCase())
              .filter((c): c is string => Boolean(c)),
          ),
        )
      : [];
    const contextLength = active?.context_length ?? raw.details?.context_length;
    const runner = nonEmpty(active?.runner) ?? nonEmpty(raw.details?.runner);
    const family = nonEmpty(raw.details?.family);
    const parameterSize = nonEmpty(raw.details?.parameter_size);
    const quantization = nonEmpty(raw.details?.quantization_level);

    models.push({
      name,
      sizeBytes: typeof raw.size === 'number' ? raw.size : 0,
      modifiedAt: typeof raw.modified_at === 'string' ? raw.modified_at : '',
      ...(family ? { family } : {}),
      ...(parameterSize ? { parameterSize } : {}),
      ...(quantization ? { quantization } : {}),
      ...(contextLength && contextLength > 0 ? { contextLength } : {}),
      capabilities: caps,
      running: Boolean(active),
      ...(active && typeof active.size_vram === 'number' ? { vramBytes: active.size_vram } : {}),
      ...(runner ? { runner } : {}),
    });
  }

  models.sort(
    (a, b) =>
      Number(b.running) - Number(a.running) ||
      b.sizeBytes - a.sizeBytes ||
      a.name.localeCompare(b.name),
  );

  return {
    available: true,
    totalLocal: models.length,
    runningCount: models.filter((m) => m.running).length,
    totalSizeBytes: models.reduce((sum, m) => sum + m.sizeBytes, 0),
    models,
  };
}

export function filterLocalModels(
  models: readonly LocalLlmModel[],
  options: ModelFilterOptions = {},
): LocalLlmModel[] {
  const q = (options.query ?? '').trim().toLowerCase();
  const cap = (options.capability ?? '').trim().toLowerCase();
  const runningOnly = Boolean(options.runningOnly);

  return models.filter((model) => {
    if (runningOnly && !model.running) return false;
    if (cap && !model.capabilities.includes(cap)) return false;
    if (q) {
      const hay = `${model.name} ${model.family ?? ''} ${model.parameterSize ?? ''}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
}

export async function loadLocalLlmCatalog({
  baseUrl,
  fetchImpl = globalThis.fetch,
}: {
  baseUrl?: string;
  fetchImpl?: typeof globalThis.fetch;
} = {}): Promise<LocalLlmCatalog> {
  const candidate = baseUrl ?? process.env.OLLAMA_BASE_URL ?? DEFAULT_OLLAMA_URL;
  const resolvedBase = isLoopbackOllamaUrl(candidate)
    ? candidate.trim().replace(/\/+$/, '')
    : DEFAULT_OLLAMA_URL;

  try {
    const [tagsRes, psRes] = await Promise.allSettled([
      fetchImpl(`${resolvedBase}/api/tags`, { signal: AbortSignal.timeout(2500) }),
      fetchImpl(`${resolvedBase}/api/ps`, { signal: AbortSignal.timeout(2500) }),
    ]);

    if (tagsRes.status !== 'fulfilled') {
      return emptyCatalog(`Ollama unreachable: ${String(tagsRes.reason)}`);
    }
    if (!tagsRes.value.ok) {
      return emptyCatalog(`Ollama returned HTTP ${tagsRes.value.status}`);
    }

    const tagsJson = (await tagsRes.value.json()) as { models?: RawOllamaTagModel[] };
    let psJson: { models?: RawOllamaPsModel[] } | null = null;
    if (psRes.status === 'fulfilled' && psRes.value.ok) {
      psJson = (await psRes.value.json()) as { models?: RawOllamaPsModel[] };
    }
    return normalizeOllamaResponses(tagsJson, psJson);
  } catch (err) {
    return emptyCatalog(`Ollama error: ${String(err)}`);
  }
}

export async function fetchLiveLlmCatalog({
  endpoint = '/api/mcp',
  fetchImpl = globalThis.fetch,
}: {
  endpoint?: string;
  fetchImpl?: typeof globalThis.fetch;
} = {}): Promise<LocalLlmCatalog> {
  try {
    const res = await fetchImpl(endpoint, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        jsonrpc: '2.0',
        id: 1,
        method: 'tools/call',
        params: { name: 'list_ollama_models', arguments: {} },
      }),
    });
    if (!res.ok) {
      return emptyCatalog(`HTTP ${res.status}`);
    }
    const payload = (await res.json()) as {
      result?: { structuredContent?: LocalLlmCatalog };
    };
    const structured = payload?.result?.structuredContent;
    if (!structured || !Array.isArray(structured.models)) {
      return emptyCatalog('Invalid MCP payload');
    }
    return structured;
  } catch (err) {
    return emptyCatalog(String(err));
  }
}
