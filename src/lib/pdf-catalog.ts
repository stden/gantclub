export const ANTHOLOGY_PDF_PATH = '/pdf/gantclub-complete-textbooks-ru.pdf';

export interface RepoDocPdfItem {
  slug: string;
  docPath: string;
  category: string;
  title: string;
  summary: string;
}

export function articlePdfPath(slug: string): string {
  return `/pdf/articles/${encodeURIComponent(slug)}.pdf`;
}

export function repoDocPdfPath(slug: string): string {
  return `/pdf/docs/${encodeURIComponent(slug)}.pdf`;
}

export const REPO_DOC_PDFS: readonly RepoDocPdfItem[] = [
  {
    slug: 'vulnerability-management-and-cve-guide',
    docPath: 'docs/ru/vulnerability-management-and-cve-guide.md',
    category: 'Безопасность и CVE',
    title: 'Проверка на уязвимости, реестры CVE и закрытие',
    summary: 'Официальные базы CVE/CWE/KEV/EPSS, 7 уровней аудита, триаж достижимости и 5 плейбуков закрытия.',
  },
  {
    slug: 'security',
    docPath: 'docs/ru/security.md',
    category: 'Безопасность и CVE',
    title: 'Руководство по безопасности GANT Club и регламенты',
    summary: 'Defense-in-Depth, эталон HTTP-заголовков/CSP, линтеры, регламенты проверки и ротация ключей.',
  },
  {
    slug: 'web-attacks',
    docPath: 'docs/ru/web-attacks.md',
    category: 'Безопасность и CVE',
    title: 'Полная энциклопедия всех видов веб-атак (38 классов)',
    summary: 'Разбор всех 38 классов веб-атак (OWASP, CWE, AI/MCP), механизмы эксплуатации и методы защиты.',
  },
  {
    slug: 'seo-textbook',
    docPath: 'docs/ru/seo-textbook.md',
    category: 'SEO и GEO',
    title: 'Учебник по техническому, контентному и AI SEO',
    summary: 'Статический пререндеринг, Core Web Vitals, Schema.org JSON-LD, llms.txt, RSS, MCP и IndexNow.',
  },
  {
    slug: 'ai-engineering-rag-agents-textbook',
    docPath: 'docs/ru/ai-engineering-rag-agents-textbook.md',
    category: 'AI и агенты',
    title: 'AI Engineering: агенты, Hybrid RAG, MCP и Evals',
    summary: 'Иллюстрированный учебник по BM25 + HNSW, Reranker, Tool Calling, Guardrails и Evals в CI.',
  },
  {
    slug: 'local-llm-ollama-and-mcp',
    docPath: 'docs/ru/local-llm-ollama-and-mcp.md',
    category: 'AI и агенты',
    title: 'Локальная LLM (Ollama), парсер анонсов и правила MCP',
    summary: 'Интеграция локальных моделей, правила стилистики публикаций и Model Context Protocol.',
  },
  {
    slug: 'llm-providers-guide',
    docPath: 'docs/ru/llm-providers-guide.md',
    category: 'AI и агенты',
    title: 'Локальные LLM, OpenAI, Anthropic (Claude) и Gemini API',
    summary: 'Архитектура роутинга моделей, сравнение провайдеров, квоты, приватность и контейнеризация.',
  },
  {
    slug: 'ai-agents-security-and-design',
    docPath: 'docs/ru/ai-agents-security-and-design.md',
    category: 'AI и агенты',
    title: 'Безопасность и UI/UX-самокритика при работе с AI-агентами',
    summary: 'Скиллы дизайн-ревью, защита от слепых зон при делегировании верстки и строгие guardrails.',
  },
  {
    slug: 'cloud-native-k8s-iac-textbook',
    docPath: 'docs/ru/cloud-native-k8s-iac-textbook.md',
    category: 'Cloud и Data',
    title: 'Cloud-Native: Kubernetes, OpenTofu, GitOps и Edge',
    summary: 'Декларативная инфраструктура, Argo CD, NetworkPolicy, signed OCI-образы и edge-доставка.',
  },
  {
    slug: 'data-engineering-postgres-streaming-textbook',
    docPath: 'docs/ru/data-engineering-postgres-streaming-textbook.md',
    category: 'Cloud и Data',
    title: 'Data Engineering: PostgreSQL 18, pgvector и Open Lakehouse',
    summary: 'Индексы PostgreSQL, Transactional Outbox, CDC/Kafka, Apache Iceberg, ClickHouse и DuckDB.',
  },
  {
    slug: 'backend-systems-otel-security-textbook',
    docPath: 'docs/ru/backend-systems-otel-security-textbook.md',
    category: 'Cloud и Data',
    title: 'Системный бэкенд (TS, Go, Rust), OpenTelemetry и Zero-Trust',
    summary: 'Трейсинг W3C, метрики SLO/Error Budgets, сквозная аутентификация и безопасность микросервисов.',
  },
  {
    slug: 'docker',
    docPath: 'docs/ru/docker.md',
    category: 'Cloud и Data',
    title: 'Docker и Docker Compose для стека gantclub.ee',
    summary: 'Сборка мультистейдж-контейнеров, изоляция сетей без жестких портов и безопасная эксплуатация.',
  },
  {
    slug: 'modern-web-technologies-textbook',
    docPath: 'docs/ru/modern-web-technologies-textbook.md',
    category: 'Web и производительность',
    title: 'Подробный учебник по современным веб-технологиям',
    summary: 'HTTP/2 и HTTP/3, Svelte 5 руны, типобезопасный SSR, Web Vitals и браузерная безопасность.',
  },
  {
    slug: 'gantclub-technologies-textbook',
    docPath: 'docs/ru/gantclub-technologies-textbook.md',
    category: 'Web и производительность',
    title: 'Все технологии сайта gantclub.ee и профилирование',
    summary: 'Разбор стека SvelteKit + Axum + PostgreSQL + Caddy и профилирования CPU/памяти Rust и Svelte.',
  },
  {
    slug: 'aeneas-rust-lean4-textbook',
    docPath: 'docs/ru/aeneas-rust-lean4-textbook.md',
    category: 'Формальная верификация',
    title: 'Aeneas: прямая верификация Rust-кода в Lean 4',
    summary: 'Трансляция Rust через Charon в LLBC и доказательство теорем прямо на чистом Rust-коде.',
  },
  {
    slug: 'reliability-and-formal-verification-textbook',
    docPath: 'docs/ru/reliability-and-formal-verification-textbook.md',
    category: 'Формальная верификация',
    title: 'Надёжность ПО, формальная проверка ТЗ и мутационные тесты',
    summary: 'Спецификации Lean 4, арифметические доказательства Rattle/AnTT и cargo-mutants + StrykerJS.',
  },
] as const;
