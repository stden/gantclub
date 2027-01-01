# Учебник: Data Engineering — PostgreSQL 18, pgvector, Streaming и Open Lakehouse

> Практическое руководство по самым востребованным технологиям работы с данными в 2026–2027 годах: глубокий PostgreSQL, надёжная доставка событий через Outbox/CDC и Kafka/Redpanda, открытый Lakehouse (Apache Iceberg + Parquet) и быстрая аналитика (ClickHouse, DuckDB, dbt).

![Data Engineering: PostgreSQL 18, Streaming и Open Lakehouse](../images/data-lakehouse-streaming-ru.svg)

## Содержание

1. [PostgreSQL 18 как универсальный фундамент](#1-postgresql-18-как-универсальный-фундамент)
2. [Индексы, JSONB, партиционирование и чтение EXPLAIN](#2-индексы-jsonb-партиционирование-и-чтение-explain)
3. [Event-Driven, Transactional Outbox и CDC (Debezium)](#3-event-driven-transactional-outbox-и-cdc-debezium)
4. [Kafka и Redpanda: партиции, гарантии и идемпотентность](#4-kafka-и-redpanda-партиции-гарантии-и-идемпотентность)
5. [Open Lakehouse: Parquet, Apache Iceberg и dbt](#5-open-lakehouse-parquet-apache-iceberg-и-dbt)
6. [OLAP на миллионы строк: ClickHouse и DuckDB](#6-olap-на-миллионы-строк-clickhouse-и-duckdb)
7. [Антипаттерны, production-чек-лист и практика](#7-антипаттерны-production-чек-лист-и-практика)

---

## 1. PostgreSQL 18 как универсальный фундамент

Перед тем как заводить пять разных баз данных, выжмите максимум из **PostgreSQL**: транзакции ACID, JSONB, полнотекстовый поиск (`tsvector`), геоданные (`PostGIS`), векторный поиск (`pgvector`) и очереди (`FOR UPDATE SKIP LOCKED`) в одном надёжном движке.

### Как устроен MVCC

Каждое `UPDATE` в PostgreSQL создаёт новую версию строки (tuple), а старая удаляется позже процессом `autovacuum`. Поэтому:

- Не держите длинные открытые транзакции — они мешают вакууму и вызывают **bloat**.
- Не обновляйте «горячий» счётчик в одной строке с тысячами RPS без батчинга или шардирования.

---

## 2. Индексы, JSONB, партиционирование и чтение EXPLAIN

| Тип индекса | Для чего подходит | Типичная ошибка |
|---|---|---|
| `B-Tree` | Равенство, диапазоны (`<`, `>`, `BETWEEN`), `ORDER BY` | Не работает для `LIKE '%abc'` |
| `GIN` | `JSONB`, массивы, полнотекстовый поиск (`tsvector`) | Дороже на частую запись |
| `BRIN` | Огромные append-only таблицы (логи, метрики по дате) | Бесполезен без физической корреляции |
| `HNSW` (`pgvector`) | Приближённый поиск похожих векторов | Не забывать про `m` и `ef_search` |

### Всегда проверяйте тяжёлые запросы через `EXPLAIN (ANALYZE, BUFFERS)`

```sql
EXPLAIN (ANALYZE, BUFFERS)
SELECT page_path, SUM(hits) AS total
FROM site_metrics_daily
WHERE metric_date >= CURRENT_DATE - 30
GROUP BY page_path
ORDER BY total DESC
LIMIT 20;
```

На что смотреть:

- **`Buffers: shared hit=... read=...`** — сколько страниц пришло из RAM (`hit`) против диска (`read`).
- **`Seq Scan`** на большой таблице вместо `Index Scan` / `Index Only Scan`.
- **`Rows Removed by Filter`** — если удаляется 99% строк, не хватает составного индекса.
- **Расхождение `estimated` vs `actual rows`** — пора обновить статистику (`ANALYZE`) или пересмотреть предикат.

---

## 3. Event-Driven, Transactional Outbox и CDC (Debezium)

Классическая распределённая ошибка **Dual Write**: сервис делает `COMMIT` в PostgreSQL, а затем пытается отправить событие в Kafka. Если сеть мигнула или процесс упал между шагами — база и шина событий разошлись навсегда.

**Решение — Transactional Outbox + CDC (Debezium)**:

```mermaid
sequenceDiagram
    participant App as Сервис
    participant PG as PostgreSQL
    participant CDC as Debezium (WAL)
    participant Bus as Kafka / Redpanda
    App->>PG: BEGIN; INSERT order; INSERT outbox_events; COMMIT
    CDC->>PG: Читает WAL-лог
    CDC->>Bus: Публикует событие (at-least-once)
```

```sql
CREATE TABLE outbox_events (
  id UUID PRIMARY KEY,
  aggregate_type TEXT NOT NULL,
  aggregate_id TEXT NOT NULL,
  event_type TEXT NOT NULL,
  payload JSONB NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

Оба изменения (`order` + `outbox_events`) фиксируются в **одной** ACID-транзакции: потерять событие невозможно.

---

## 4. Kafka и Redpanda: партиции, гарантии и идемпотентность

- **Партиция** — единица параллелизма и порядка. Порядок гарантируется **только внутри одной партиции** по ключу (например, `user_id` или `order_id`).
- **Consumer Group** — распределяет партиции между воркерами; число активных консьюмеров не может превышать число партиций.
- **Гарантия доставки**: в реальном продакшене почти всегда **at-least-once** — значит, каждый обработчик обязан быть **идемпотентным**:

```sql
INSERT INTO processed_events (event_id, processed_at)
VALUES ($1, now())
ON CONFLICT (event_id) DO NOTHING;
```

Если строка уже существовала (`rowCount = 0`), повторное событие безопасно пропускается.

---

## 5. Open Lakehouse: Parquet, Apache Iceberg и dbt

В современном Data Engineering проприетарные форматы уступают **Open Lakehouse**: дешёвое объектное хранилище (S3 / Cloudflare R2) + колоночный **Parquet** + табличный слой **Apache Iceberg**.

### Что даёт Apache Iceberg

- **ACID-транзакции** поверх S3/R2 (читатели никогда не видят полузаписанный файл).
- **Time Travel** — запрос к снимку таблицы на прошлый момент времени (отладка и воспроизводимость ML).
- **Schema & Partition Evolution** — изменение схемы и партиционирования без полной перезаписи терабайтов.

### Медальонная архитектура с dbt

1. **Bronze**: сырые неизменяемые события «как пришли».
2. **Silver**: очищенные, дедуплицированные и типизированные таблицы с контрактами.
3. **Gold**: продуктовые и финансовые витрины (`daily_revenue`, `event_conversion_funnel`).

```sql
-- models/gold/daily_page_metrics.sql (dbt)
{{ config(materialized='incremental', unique_key=['metric_date', 'page_path']) }}

SELECT
  metric_date,
  page_path,
  SUM(CASE WHEN event_kind = 'pageview' THEN hits ELSE 0 END) AS pageviews,
  SUM(CASE WHEN event_kind = 'ticket_click' THEN hits ELSE 0 END) AS ticket_clicks
FROM {{ ref('stg_site_metrics') }}
{% if is_incremental() %}
WHERE metric_date >= (SELECT COALESCE(MAX(metric_date), '1970-01-01') FROM {{ this }})
{% endif %}
GROUP BY 1, 2
```

---

## 6. OLAP на миллионы строк: ClickHouse и DuckDB

| Движок | Сильная сторона | Идеальный сценарий |
|---|---|---|
| **PostgreSQL** | OLTP, строгий ACID, точечные чтения/записи | Продуктовая база, пользователи, заказы, биллинг |
| **ClickHouse** | Колоночный OLAP, сжатие 10x, реальное время | Событийная аналитика, логи, дашборды на миллиарды строк |
| **DuckDB** | Встраиваемый (in-process) SQL без сервера | Локальный анализ Parquet/Iceberg, CI-проверки, ETL-скрипты |

---

## 7. Антипаттерны, production-чек-лист и практика

### Антипаттерны

- Dual Write в БД и Kafka без Outbox → тихая потеря событий.
- Неидемпотентные консьюмеры → двойное списание или дубли писем.
- `SELECT *` и N+1-запросы в циклах вместо батч-загрузки.
- Аналитические сканы за год прямо по горячей OLTP-базе вместо реплики / ClickHouse / витрины.

### Production-чек-лист

- [ ] Индексы подтверждены через `EXPLAIN (ANALYZE, BUFFERS)`.
- [ ] Миграции БД безопасны (expand-and-contract, без долгих `ACCESS EXCLUSIVE` блокировок).
- [ ] Для межсервисных событий настроен Outbox / CDC + DLQ + мониторинг consumer lag.
- [ ] Все консьюмеры идемпотентны и покрыты тестом на повторную доставку.
- [ ] Для витрин определены Data Contracts, тесты свежести (freshness) и retention (GDPR).

### Практические задания

1. Замерьте время и `buffers` запроса к большой таблице до и после добавления составного индекса (а также `BRIN` по дате).
2. Реализуйте таблицу `outbox_events` и тест, доказывающий, что при откате транзакции заказа событие не публикуется.
3. Посчитайте агрегацию по Parquet-файлу за один проход в `DuckDB` и сравните её скорость со строчным парсингом CSV.
