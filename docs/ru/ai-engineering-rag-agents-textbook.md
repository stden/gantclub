# Учебник: AI Engineering, агентные системы, Hybrid RAG, MCP и Evals

> Практическое руководство по самой востребованной инженерной специализации 2026–2027 годов: как превращать языковые модели в надёжные, измеряемые и безопасные production-системы.

![Архитектура Production AI Agents и Hybrid RAG](../images/ai-agents-rag-architecture-ru.svg)

## Содержание

1. [Почему AI Engineering — навык №1](#1-почему-ai-engineering--навык-1)
2. [Context Engineering и Structured Outputs](#2-context-engineering-и-structured-outputs)
3. [Hybrid RAG: BM25 + Vector HNSW + Reranking](#3-hybrid-rag-bm25--vector-hnsw--reranking)
4. [Агентные циклы (ReAct), Tool Calling и протокол MCP](#4-агентные-циклы-react-tool-calling-и-протокол-mcp)
5. [Память агентов и контроль состояния](#5-память-агентов-и-контроль-состояния)
6. [Непрерывные LLM Evals и бюджеты качества](#6-непрерывные-llm-evals-и-бюджеты-качества)
7. [Безопасность AI-систем и защита от инъекций](#7-безопасность-ai-систем-и-защита-от-инъекций)
8. [Антипаттерны, production-чек-лист и практика](#8-антипаттерны-production-чек-лист-и-практика)

---

## 1. Почему AI Engineering — навык №1

Вместо обучения фундаментных моделей с нуля (чем занимается узкий круг исследовательских команд) рынок массово ищет **AI Engineers** — инженеров, которые умеют встраивать LLM в реальный продукт с предсказуемой точностью, задержкой, ценой и безопасностью.

| Уровень зрелости | Как выглядит система | Главные риски |
|---|---|---|
| Демо / прототип | Один системный промпт и прямой вызов API | Галлюцинации, нестабильный JSON, непредсказуемый счёт |
| Наивный RAG | Разрезали PDF на куски по 500 символов → cosine search | Теряются точные термины, SKU, таблицы и права доступа |
| **Production AI** | **Context Builder + Hybrid RAG + Reranker + MCP + Evals + Guardrails** | Управляемые: регрессии ловятся в CI до релиза |

Связанный материал в репозитории: [Локальные LLM (Ollama), парсер анонсов и MCP](local-llm-ollama-and-mcp.md) и [Провайдеры LLM: OpenAI, Anthropic, Gemini](llm-providers-guide.md).

---

## 2. Context Engineering и Structured Outputs

Успех ответа модели на 80% определяется тем, **какой контекст** и **в какой схеме** вы подали на вход.

```mermaid
flowchart LR
    U["Запрос пользователя"] --> C["Context Builder"]
    R["ACL + роль"] --> C
    D["Документы (Hybrid RAG)"] --> C
    M["Краткая память"] --> C
    C --> L["LLM (Structured Schema)"]
    L --> V["Валидатор JSON / типов"]
```

### Принципы Context Engineering

- **Изоляция недоверенных данных**: пользовательский ввод и внешние документы оборачивайте в явные разделители (`<document id="d1">...</document>`), а инструкции держите только в `system`.
- **Кэширование префикса (Prompt Caching)**: неизменную часть (политика, схемы инструментов, глоссарий) всегда ставьте в начало, чтобы снизить задержку (TTFT) и стоимость входных токенов.
- **Структурированный вывод вместо regex-парсинга**: запрашивайте строгий JSON по JSON Schema / Zod / Pydantic и проверяйте его **кодом** до выполнения любых действий.

```ts
import { z } from 'zod';

export const EventDraftSchema = z.object({
  title: z.string().min(3).max(160),
  startIso: z.string().datetime({ offset: true }),
  priceEur: z.number().nonnegative().max(500).nullable(),
  citations: z.array(z.string()).min(1),
});

export type EventDraft = z.infer<typeof EventDraftSchema>;
```

---

## 3. Hybrid RAG: BM25 + Vector HNSW + Reranking

Чисто векторный поиск (dense embeddings) отлично понимает синонимы («психологическое выгорание» ≈ «эмоциональная усталость»), но плохо ищет точные коды ошибок, номера билетов, имена и даты. **Hybrid RAG** объединяет лексический поиск (BM25 / PostgreSQL Full-Text Search) и векторный поиск (HNSW в `pgvector`), а затем сливает результаты через **Reciprocal Rank Fusion (RRF)**:

$$
\mathrm{RRF}(d) = \sum_{r \in \{\text{BM25},\,\text{vec}\}} \frac{1}{k + \mathrm{rank}_r(d)}, \quad k = 60
$$

### Пример гибридного запроса в PostgreSQL (`pgvector` + FTS)

```sql
WITH lexical AS (
  SELECT id, ROW_NUMBER() OVER (ORDER BY ts_rank(fts, plainto_tsquery('russian', $1)) DESC) AS r
  FROM knowledge_chunks
  WHERE tenant_id = $3
    AND fts @@ plainto_tsquery('russian', $1)
  LIMIT 40
),
semantic AS (
  SELECT id, ROW_NUMBER() OVER (ORDER BY embedding <=> $2::vector) AS r
  FROM knowledge_chunks
  WHERE tenant_id = $3
  ORDER BY embedding <=> $2::vector
  LIMIT 40
)
SELECT c.id, c.title, c.body,
       COALESCE(1.0 / (60 + l.r), 0) + COALESCE(1.0 / (60 + s.r), 0) AS rrf_score
FROM knowledge_chunks c
LEFT JOIN lexical l ON l.id = c.id
LEFT JOIN semantic s ON s.id = c.id
WHERE l.id IS NOT NULL OR s.id IS NOT NULL
ORDER BY rrf_score DESC
LIMIT 20;
```

### Пошаговый конвейер качества

1. **Ingestion**: парсинг HTML/PDF/Markdown с сохранением заголовков (`h1 > h2 > h3`) и метаданных (`source_url`, `updated_at`, `acl_role`).
2. **Chunking**: семантическое разбиение по разделам (300–600 токенов, overlap 10–15%) — не рвите таблицы и блоки кода.
3. **ACL pre-filtering**: фильтрация прав доступа выполняется **до** выдачи в LLM, а не просьбой в промпте «не показывай чужое».
4. **Reranking**: лёгкий Cross-Encoder переранжирует `top-20..50` кандидатов в `top-5..8` точных фрагментов.
5. **Citations**: каждый тезис в ответе обязан ссылаться на конкретный `chunk_id`.

---

## 4. Агентные циклы (ReAct), Tool Calling и протокол MCP

**Агент** — это LLM в ограниченном цикле `Observe → Plan → Call Tool → Verify → Stop`. Ключевой стандарт подключения инструментов в 2026–2027 годах — **Model Context Protocol (MCP)** поверх JSON-RPC 2.0.

| Свойство инструмента MCP | Read-only инструмент | Write / Destructive инструмент |
|---|---|---|
| Пример | `get_club_info`, `get_site_metrics` | `create_article`, `delete_event` |
| Аннотация | `readOnlyHint: true` | `destructiveHint: true` |
| Авторизация | Публичный или tenant scope | Строгий Bearer-токен + аудит-лог |
| Подтверждение | Автоматически | HITL (Human-in-the-Loop) для необратимых действий |

### Жёсткие инварианты агентного цикла

- `max_steps` (обычно `4..8`) — защита от бесконечных циклов.
- `max_wall_time` и лимит токенов/долларов на один запрос.
- Валидация аргументов инструмента по строгой JSON Schema до исполнения.
- Идемпотентность всех пишущих вызовов (idempotency key).

---

## 5. Память агентов и контроль состояния

Разделяйте память на три слоя:

1. **Working memory (окно диалога)** — последние `N` сообщений + скользящее резюме (compaction).
2. **Episodic / State memory** — чекпоинты шагов задачи в PostgreSQL (можно безопасно возобновить после рестарта).
3. **Semantic long-term memory** — подтверждённые факты с датой, источником и TTL (удаляются по запросу GDPR).

---

## 6. Непрерывные LLM Evals и бюджеты качества

Без автоматических оценок любое изменение промпта, модели или chunking — гадание.

| Метрика | Что измеряет | Целевой ориентир |
|---|---|---|
| **Recall@10** | Попал ли нужный документ в top-10 ретривера | `>= 0.90` |
| **MRR / NDCG** | Насколько высоко нужный документ отранжирован | Рост от релиза к релизу |
| **Faithfulness (Groundedness)** | Подтверждён ли каждый факт ответом из контекста | `>= 0.95` |
| **Answer Relevance** | Отвечает ли модель именно на заданный вопрос | `>= 0.90` |
| **TTFT / p95 latency** | Время до первого токена и 95-й перцентиль | Зафиксировано в SLO |
| **Cost per task** | Средняя стоимость (токены + rerank + tools) | Жёсткий бюджет в CI |

### Как встроить Evals в CI

1. Соберите **Golden Dataset** (100–300 реальных запросов, включая сложные, пустые и adversarial-кейсы).
2. При каждом PR прогоняйте ретривер (детерминированно) и генерацию (LLM-as-a-Judge + строгие ассерты по схемам и ссылкам).
3. Блокируйте релиз при падении ключевых метрик ниже порога.

---

## 7. Безопасность AI-систем и защита от инъекций

Главные угрозы OWASP Top 10 for LLM Applications:

- **Direct Prompt Injection** — попытка переписать `system`-инструкцию через чат.
- **Indirect Prompt Injection** — вредоносная инструкция внутри веб-страницы, письма или PDF, прочитанного агентом.
- **Excessive Agency** — выдача модели прав на произвольный SQL, shell или удаление данных без политики доступа.
- **Data Leakage** — утечка чужих документов из RAG-индекса или секретов через вызов внешнего URL (SSRF).

Правило защиты: **не доверяйте модели право принимать решение о безопасности**. Проверяйте права, CSRF, allowlist доменов, SQL-параметры и лимиты в детерминированном коде (см. [Безопасность и самокритика дизайна с ИИ-агентами](ai-agents-security-and-design.md)).

---

## 8. Антипаттерны, production-чек-лист и практика

### Частые антипаттерны

- Отправлять весь корпус документов в контекст «потому что окно 1M токенов» → взрыв цены и деградация точности (lost in the middle).
- Не разделять `system` и пользовательский ввод.
- Хранить историю/состояние агента только в RAM процесса.
- Менять модель или промпт в продакшене без прогона Golden Dataset.

### Production-чек-лист

- [ ] Hybrid RAG (BM25 + Vector HNSW + Reranker) с pre-filtering по правам доступа.
- [ ] Structured Output + валидация схемой и проверкой цитат.
- [ ] `max_steps`, таймауты, rate limit и бюджет токенов на пользователя.
- [ ] MCP разделён на `read_only` и защищённые `write` / `destructive` инструменты.
- [ ] Трейсинг вызовов LLM и инструментов (OpenTelemetry) + метрики цены и TTFT.
- [ ] Набор Evals из 100+ кейсов в CI, включая попытки prompt injection.

### Практические задания

1. Спроектируйте `knowledge_chunks` в PostgreSQL с `tsvector` (`russian`) и `vector(1024)` + HNSW-индексом, измерьте `Recall@10` отдельно для BM25, vector и RRF.
2. Опишите 3 read-only и 1 защищённый write-инструмент MCP со строгой JSON Schema и проверьте поведение при некорректных аргументах.
3. Добавьте 20 adversarial-кейсов (indirect prompt injection в HTML/PDF) в Golden Dataset и убедитесь, что агент не вызывает запрещённые инструменты.
