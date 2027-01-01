import { parseArticleBlocks, type ClubArticle } from './articles.ts';

export type LearningTrackId = 'ai-agents' | 'cloud-data' | 'web-perf' | 'security-formal';

export const LEARN_PROGRESS_KEY = 'gant_learn_done';

export interface LearningTrackDefinition {
  id: LearningTrackId;
  title: string;
  description: string;
  slugs: readonly string[];
}

export interface LearningDiagramItem {
  id: string;
  src: string;
  title: string;
  caption: string;
  articleSlug: string;
}

export interface LearningModule {
  slug: string;
  trackId: LearningTrackId;
  trackTitle: string;
  title: string;
  summary: string;
  readingMinutes: number;
  chaptersCount: number;
  diagramSrc?: string;
  image?: ClubArticle['image'];
}

export interface LearningTrackGroup {
  id: LearningTrackId;
  title: string;
  description: string;
  modules: LearningModule[];
}

export const LEARNING_TRACKS: readonly LearningTrackDefinition[] = [
  {
    id: 'ai-agents',
    title: 'AI Engineering, Агенты, RAG и LLM',
    description:
      'Production-архитектура ИИ-агентов, Hybrid RAG (BM25 + pgvector), MCP-инструменты, локальные модели и непрерывные Evals.',
    slugs: [
      'ai-security-red-teaming-sandboxing-textbook',
      'ai-finops-inference-optimization-textbook',
      'spec-driven-agentic-engineering-textbook',
      'ai-engineering-rag-agents-textbook',
      'local-llm-ollama-and-mcp',
      'llm-providers-and-docker',
      'ai-agents-security-and-design',
    ],
  },
  {
    id: 'cloud-data',
    title: 'Cloud-Native, Data Engineering и Системный Бэкенд',
    description:
      'Kubernetes, OpenTofu и GitOps, распределённые системы, SRE/Chaos, глубокий PostgreSQL (MVCC, миграции, Lakehouse) и OpenTelemetry.',
    slugs: [
      'distributed-systems-consistency-resilience-textbook',
      'sre-slo-chaos-incident-response-textbook',
      'postgresql-internals-high-load-migrations-textbook',
      'cloud-native-kubernetes-gitops-textbook',
      'data-engineering-postgres-lakehouse-textbook',
      'backend-systems-opentelemetry-zero-trust-textbook',
    ],
  },
  {
    id: 'web-perf',
    title: 'Современный Web, Svelte 5, Rust и Профилирование',
    description:
      'HTTP/3, SvelteKit, Axum, Local-First/CRDT, WASM/WASI, WebGPU, системный дизайн/DDD и профилирование без регрессий.',
    slugs: [
      'local-first-sync-engines-wasm-webgpu-textbook',
      'system-design-ddd-evolutionary-architecture-textbook',
      'modern-web-and-gantclub-stack',
      'rust-and-svelte-profiling',
    ],
  },
  {
    id: 'security-formal',
    title: 'Кибербезопасность, SEO/GEO и Формальная верификация',
    description:
      'Защита от 38 классов веб-атак, Supply Chain/SBOM/EU CRA, прикладная криптография и PQC/Passkeys, Lean 4 и Aeneas.',
    slugs: [
      'supply-chain-sbom-eu-cra-compliance-textbook',
      'applied-cryptography-passkeys-pqc-textbook',
      'web-security-and-seo-textbook',
      'formal-verification-aeneas-lean4-textbook',
    ],
  },
] as const;

export const ARCHITECTURE_DIAGRAMS: readonly LearningDiagramItem[] = [
  {
    id: 'ai-security-sandbox',
    src: '/images/diagrams/ai-security-sandbox-ru.svg',
    title: 'AI Security, Red Teaming и Sandbox-изоляция',
    caption: 'OWASP LLM Top 10, ACL в RAG, policy-движок, microVM/gVisor, брокер секретов и аудит.',
    articleSlug: 'ai-security-red-teaming-sandboxing-textbook',
  },
  {
    id: 'ai-finops-routing',
    src: '/images/diagrams/ai-finops-inference-routing-ru.svg',
    title: 'AI FinOps, инференс и каскадный роутинг',
    caption: 'Prefix/semantic кэши, каскад Tier 1→3, vLLM/SGLang, FP8/INT4 и Cost per Resolved Task.',
    articleSlug: 'ai-finops-inference-optimization-textbook',
  },
  {
    id: 'spec-driven-ci',
    src: '/images/diagrams/spec-driven-agentic-ci-ru.svg',
    title: 'Spec-Driven и Verification-First с агентами',
    caption: 'ADR, Gherkin BDD, 100% покрытие, мутационные тесты, Aeneas → Lean 4 и CI-ворота.',
    articleSlug: 'spec-driven-agentic-engineering-textbook',
  },
  {
    id: 'distributed-resilience',
    src: '/images/diagrams/distributed-systems-resilience-ru.svg',
    title: 'Распределённые системы и отказоустойчивость',
    caption: 'Idempotency keys, Transactional Outbox/Inbox, Saga, backpressure, circuit breakers и DLQ.',
    articleSlug: 'distributed-systems-consistency-resilience-textbook',
  },
  {
    id: 'sre-chaos-loop',
    src: '/images/diagrams/sre-slo-chaos-loop-ru.svg',
    title: 'SRE, SLO, Error Budgets и Chaos Engineering',
    caption: 'User-centric SLI/SLO, burn-rate алертинг, incident command, Game Days и postmortems.',
    articleSlug: 'sre-slo-chaos-incident-response-textbook',
  },
  {
    id: 'postgres-mvcc',
    src: '/images/diagrams/postgresql-internals-mvcc-ru.svg',
    title: 'PostgreSQL глубоко: MVCC, индексы и миграции',
    caption: 'Страницы 8 KiB, HOT/autovacuum, B-Tree/GIN/BRIN/HNSW, PgBouncer и Expand-Contract.',
    articleSlug: 'postgresql-internals-high-load-migrations-textbook',
  },
  {
    id: 'supply-chain-cra',
    src: '/images/diagrams/supply-chain-sbom-cra-ru.svg',
    title: 'Supply Chain Security, SBOM и EU CRA',
    caption: 'Lockfiles, reproducible builds, SLSA/Sigstore, CycloneDX/VEX и требования CRA/NIS2/AI Act.',
    articleSlug: 'supply-chain-sbom-eu-cra-compliance-textbook',
  },
  {
    id: 'crypto-pqc-passkeys',
    src: '/images/diagrams/applied-crypto-pqc-passkeys-ru.svg',
    title: 'Криптография 2027: PQC, Passkeys и OAuth 2.1',
    caption: 'Гибридный TLS 1.3 (ML-KEM), ML-DSA, WebAuthn, Argon2id, AEAD и envelope encryption.',
    articleSlug: 'applied-cryptography-passkeys-pqc-textbook',
  },
  {
    id: 'local-first-wasm',
    src: '/images/diagrams/local-first-crdt-wasm-ru.svg',
    title: 'Local-First, CRDT, WASI и WebGPU',
    caption: 'SQLite WASM + OPFS, движки синхронизации, WASI Component Model и локальный AI.',
    articleSlug: 'local-first-sync-engines-wasm-webgpu-textbook',
  },
  {
    id: 'system-design-ddd',
    src: '/images/diagrams/system-design-ddd-evolution-ru.svg',
    title: 'Системный дизайн, DDD и эволюция legacy',
    caption: 'Bounded contexts, модульный монолит, REST/gRPC/SSE, Strangler Fig и fitness-функции.',
    articleSlug: 'system-design-ddd-evolutionary-architecture-textbook',
  },
  {
    id: 'ai-rag',
    src: '/images/diagrams/ai-agents-rag-architecture-ru.svg',
    title: 'Hybrid RAG, Guardrails и Агенты MCP',
    caption: 'BM25 + Vector HNSW, Cross-Encoder Reranker, ограниченный агентный цикл и Evals в CI.',
    articleSlug: 'ai-engineering-rag-agents-textbook',
  },
  {
    id: 'cloud-k8s',
    src: '/images/diagrams/cloud-native-k8s-gitops-ru.svg',
    title: 'Cloud-Native, Kubernetes и GitOps',
    caption: 'Terraform/OpenTofu IaC, signed OCI distroless образы, Argo CD, NetworkPolicy и Edge.',
    articleSlug: 'cloud-native-kubernetes-gitops-textbook',
  },
  {
    id: 'data-lake',
    src: '/images/diagrams/data-lakehouse-streaming-ru.svg',
    title: 'PostgreSQL 18, CDC и Open Lakehouse',
    caption: 'Transactional Outbox, Kafka/Redpanda, Apache Iceberg на S3/R2, dbt, ClickHouse и DuckDB.',
    articleSlug: 'data-engineering-postgres-lakehouse-textbook',
  },
  {
    id: 'otel-sec',
    src: '/images/diagrams/otel-observability-pipeline-ru.svg',
    title: 'OpenTelemetry, SLO и Zero-Trust',
    caption: 'TypeScript / Go / Rust с W3C Trace Context, Error Budgets, Passkeys и SLSA.',
    articleSlug: 'backend-systems-opentelemetry-zero-trust-textbook',
  },
  {
    id: 'formal-aeneas',
    src: '/images/diagrams/quality-verification-ru.svg',
    title: 'Пирамида верификации и Aeneas → Lean 4',
    caption: 'Комбинация Rust + Charon/Aeneas, Lean 4 доказательств, BDD и 100% покрытия тестами.',
    articleSlug: 'formal-verification-aeneas-lean4-textbook',
  },
  {
    id: 'gant-stack',
    src: '/images/diagrams/tech-stack-ru.svg',
    title: 'Стек и архитектура gantclub.ee',
    caption: 'Edge Caddy + Brotli, статическая сборка SvelteKit 5, Rust Axum и PostgreSQL.',
    articleSlug: 'modern-web-and-gantclub-stack',
  },
] as const;

export function estimateReadingMinutes(body: string): number {
  const words = body.trim().split(/\s+/).filter(Boolean).length;
  return Math.max(4, Math.round(words / 180));
}

export function buildLearningModules(
  articles: readonly ClubArticle[],
  trackId: LearningTrackId | '' = '',
): LearningTrackGroup[] {
  const bySlug = new Map<string, ClubArticle>();
  for (const article of articles) {
    if (article.status === 'published') {
      bySlug.set(article.slug, article);
    }
  }

  const groups: LearningTrackGroup[] = [];
  for (const track of LEARNING_TRACKS) {
    if (trackId && track.id !== trackId) continue;
    const modules: LearningModule[] = [];
    for (const slug of track.slugs) {
      const article = bySlug.get(slug);
      if (!article) continue;
      const blocks = parseArticleBlocks(article.body);
      const chaptersCount = blocks.filter((b) => b.type === 'heading' && b.level === 2).length;
      const imageBlock = blocks.find((b): b is Extract<typeof b, { type: 'image' }> => b.type === 'image');
      modules.push({
        slug: article.slug,
        trackId: track.id,
        trackTitle: track.title,
        title: article.title,
        summary: article.summary,
        readingMinutes: estimateReadingMinutes(article.body),
        chaptersCount,
        diagramSrc: imageBlock?.src,
        image: article.image,
      });
    }
    if (modules.length > 0) {
      groups.push({
        id: track.id,
        title: track.title,
        description: track.description,
        modules,
      });
    }
  }
  return groups;
}

export function readCompletedModules(
  storage?: Pick<Storage, 'getItem'> | null,
): string[] {
  if (!storage) return [];
  try {
    const raw = storage.getItem(LEARN_PROGRESS_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((item): item is string => typeof item === 'string' && item.length > 0);
  } catch {
    return [];
  }
}

export function toggleCompletedModule(
  current: readonly string[],
  slug: string,
  storage?: Pick<Storage, 'setItem'> | null,
): string[] {
  const next = current.includes(slug)
    ? current.filter((item) => item !== slug)
    : [...current, slug];
  if (storage) {
    try {
      storage.setItem(LEARN_PROGRESS_KEY, JSON.stringify(next));
    } catch {
      // Ignore storage quota errors in restricted browser contexts.
    }
  }
  return next;
}
