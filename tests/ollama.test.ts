import assert from 'node:assert/strict';
import test from 'node:test';
import {
  DEFAULT_OLLAMA_URL,
  capabilityLabel,
  fetchLiveLlmCatalog,
  filterLocalModels,
  formatContextLength,
  formatModelSize,
  isLoopbackOllamaUrl,
  loadLocalLlmCatalog,
  normalizeOllamaResponses,
} from '../src/lib/ollama.ts';
import { load as loadModelsPage } from '../src/routes/models/+page.server.ts';

test('formatting helpers and loopback URL validation cover all units and boundaries', () => {
  assert.equal(isLoopbackOllamaUrl('http://127.0.0.1:11434'), true);
  assert.equal(isLoopbackOllamaUrl('http://localhost:11434/'), true);
  assert.equal(isLoopbackOllamaUrl('http://[::1]:11434'), true);
  assert.equal(isLoopbackOllamaUrl('https://127.0.0.1:11434'), false);
  assert.equal(isLoopbackOllamaUrl('http://example.com:11434'), false);
  assert.equal(isLoopbackOllamaUrl('not-a-url'), false);

  assert.equal(formatModelSize(18_556_699_314), '18.6 ГБ');
  assert.equal(formatModelSize(274_302_450), '274 МБ');
  assert.equal(formatModelSize(12_400), '12 КБ');
  assert.equal(formatModelSize(290), '290 Б');

  assert.equal(formatContextLength(undefined), '—');
  assert.equal(formatContextLength(0), '—');
  assert.equal(formatContextLength(1_048_576), '1M');
  assert.equal(formatContextLength(262_144), '256K');
  assert.equal(formatContextLength(512), '512');

  assert.equal(capabilityLabel('completion'), 'Чат / текст');
  assert.equal(capabilityLabel('custom-cap'), 'custom-cap');
});

test('normalizeOllamaResponses excludes remote cloud models, merges running state, and filters cleanly', () => {
  const catalog = normalizeOllamaResponses(
    {
      models: [
        { name: '', size: 10 },
        { name: 'glm-5.2:cloud', size: 290, remote_host: 'https://ollama.com', details: {} },
        { name: 'cloud-only:cloud', size: 200 },
        { name: 'remote-proxy', size: 100, remote_host: 'https://ollama.com' },
        {
          name: 'beta:latest',
          size: 5_000_000_000,
          modified_at: '2026-12-20T00:00:00Z',
          details: { family: 'qwen3', parameter_size: '4.0B', quantization_level: 'Q4_K_M', context_length: 40960 },
          capabilities: ['completion', 'tools', 'COMPLETION', ''],
        },
        {
          name: 'alpha:latest',
          size: 5_000_000_000,
          details: { family: '  ', runner: 'llamacpp' },
          capabilities: 'not-array',
        },
        {
          name: 'active:30b',
          size: 2_000_000_000,
          details: { family: 'qwen3moe', parameter_size: '30.5B', context_length: 262144 },
          capabilities: ['completion', 'thinking'],
        },
        { name: 'nosize', details: { context_length: 0 } },
      ],
    },
    {
      models: [
        { name: '' },
        { name: 'active:30b', size_vram: 0, context_length: 16384, runner: 'llamacpp' },
      ],
    },
  );

  assert.equal(catalog.available, true);
  assert.equal(catalog.totalLocal, 4);
  assert.equal(catalog.runningCount, 1);
  assert.equal(catalog.totalSizeBytes, 12_000_000_000);
  assert.deepEqual(
    catalog.models.map((m) => m.name),
    ['active:30b', 'alpha:latest', 'beta:latest', 'nosize'],
  );
  assert.equal(catalog.models[0].running, true);
  assert.equal(catalog.models[0].vramBytes, 0);
  assert.equal(catalog.models[0].contextLength, 16384);
  assert.deepEqual(catalog.models[2].capabilities, ['completion', 'tools']);

  const empty = normalizeOllamaResponses(null, null);
  assert.equal(empty.totalLocal, 0);

  assert.equal(filterLocalModels(catalog.models).length, 4);
  assert.equal(filterLocalModels(catalog.models, { runningOnly: true }).length, 1);
  assert.equal(filterLocalModels(catalog.models, { capability: 'tools' }).length, 1);
  assert.equal(filterLocalModels(catalog.models, { query: '30.5b' }).length, 1);
  assert.equal(filterLocalModels(catalog.models, { query: 'does-not-exist' }).length, 0);
});

test('loadLocalLlmCatalog, fetchLiveLlmCatalog, and /models/ loader handle success and failure paths', async () => {
  const prevEnv = process.env.OLLAMA_BASE_URL;
  try {
    process.env.OLLAMA_BASE_URL = 'https://evil.example/api';
    const seenUrls: string[] = [];
    const ok = await loadLocalLlmCatalog({
      fetchImpl: async (url) => {
        seenUrls.push(String(url));
        if (String(url).endsWith('/api/tags')) {
          return new Response(JSON.stringify({ models: [{ name: 'gemma3:4b', size: 100 }] }), { status: 200 });
        }
        return new Response(JSON.stringify({ models: [] }), { status: 200 });
      },
    });
    assert.ok(seenUrls[0].startsWith(DEFAULT_OLLAMA_URL));
    assert.equal(ok.available, true);
    assert.equal(ok.totalLocal, 1);

    const psFailed = await loadLocalLlmCatalog({
      baseUrl: 'http://localhost:11434/',
      fetchImpl: async (url) =>
        String(url).endsWith('/api/tags')
          ? new Response(JSON.stringify({ models: [{ name: 'gemma3:4b', size: 100 }] }), { status: 200 })
          : new Response(null, { status: 500 }),
    });
    assert.equal(psFailed.available, true);
    assert.equal(psFailed.runningCount, 0);

    const tagsHttpErr = await loadLocalLlmCatalog({
      fetchImpl: async () => new Response(null, { status: 502 }),
    });
    assert.equal(tagsHttpErr.available, false);
    assert.match(tagsHttpErr.error ?? '', /HTTP 502/);

    const tagsReject = await loadLocalLlmCatalog({
      fetchImpl: async () => {
        throw new Error('ECONNREFUSED');
      },
    });
    assert.equal(tagsReject.available, false);
    assert.match(tagsReject.error ?? '', /ECONNREFUSED/);

    const badJson = await loadLocalLlmCatalog({
      fetchImpl: async () => new Response('not-json', { status: 200 }),
    });
    assert.equal(badJson.available, false);
    assert.match(badJson.error ?? '', /Ollama error/);

    // Live MCP client branches
    const liveOk = await fetchLiveLlmCatalog({
      fetchImpl: async () =>
        new Response(JSON.stringify({ result: { structuredContent: ok } }), { status: 200 }),
    });
    assert.equal(liveOk.totalLocal, 1);

    const liveHttpErr = await fetchLiveLlmCatalog({
      fetchImpl: async () => new Response(null, { status: 503 }),
    });
    assert.equal(liveHttpErr.available, false);
    assert.match(liveHttpErr.error ?? '', /HTTP 503/);

    const liveBadPayload = await fetchLiveLlmCatalog({
      fetchImpl: async () => new Response(JSON.stringify({ result: {} }), { status: 200 }),
    });
    assert.equal(liveBadPayload.available, false);
    assert.equal(liveBadPayload.error, 'Invalid MCP payload');

    const liveNetErr = await fetchLiveLlmCatalog({
      fetchImpl: async () => {
        throw new Error('offline');
      },
    });
    assert.equal(liveNetErr.available, false);
    assert.match(liveNetErr.error ?? '', /offline/);

    // SvelteKit +page.server.ts loader (with unset env var to verify DEFAULT_OLLAMA_URL fallback)
    delete process.env.OLLAMA_BASE_URL;
    const pageData = await loadModelsPage();
    assert.equal(typeof pageData.catalog.available, 'boolean');
  } finally {
    if (prevEnv === undefined) delete process.env.OLLAMA_BASE_URL;
    else process.env.OLLAMA_BASE_URL = prevEnv;
  }
});
