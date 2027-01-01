# Учебник по надёжности ПО и формальной проверке технического задания

> Исчерпывающее практическое руководство по инструментам проверки **технического задания (ТЗ)** и **качества/корректности кода** — на реальном стеке **GANT Discussion Club (`gantclub.ee`)**: **Rust (Axum + SQLx)**, **TypeScript / SvelteKit 5**, **PostgreSQL** и **Lean 4 / Aeneas / Rattle**.

---

## Содержание

1. [Глава 1. Пирамида надёжности: почему 100% покрытия кода недостаточно](#глава-1-пирамида-надёжности-почему-100-покрытия-кода-недостаточно)
2. [Глава 2. Формальная проверка ТЗ на конкурентность: TLA+, PlusCal и Quint](#глава-2-формальная-проверка-тз-на-конкурентность-tla-pluscal-и-quint)
3. [Глава 3. Реляционная проверка ТЗ и поиск контрпримеров: Alloy 6](#глава-3-реляционная-проверка-тз-и-поиск-контрпримеров-alloy-6)
4. [Глава 4. Проверка матриц прав и бизнес-правил: Z3 (SMT), Cedar и OPA Rego](#глава-4-проверка-матриц-прав-и-бизнес-правил-z3-smt-cedar-и-opa-rego)
5. [Глава 5. Исполняемые спецификации: Gherkin/BDD, OpenAPI 3.1, JSON Schema и Schemathesis](#глава-5-исполняемые-спецификации-gherkinbdd-openapi-31-json-schema-и-schemathesis)
6. [Глава 6. Мутационное тестирование: `cargo-mutants` и StrykerJS](#глава-6-мутационное-тестирование-cargo-mutants-и-strykerjs)
7. [Глава 7. Property-Based Testing (`proptest`, `fast-check`) и Fuzzing (`cargo-fuzz`)](#глава-7-property-based-testing-proptest-fast-check-и-fuzzing-cargo-fuzz)
8. [Глава 8. Символьная и дедуктивная верификация Rust: Kani, Verus, Creusot, Prusti, Miri, Rattle и Aeneas → Lean 4](#глава-8-символьная-и-дедуктивная-верификация-rust-kani-verus-creusot-prusti-miri-rattle-и-aeneas--lean-4)
9. [Глава 9. Конкурентность и отказоустойчивость: Loom, Deterministic Simulation Testing и Fault Injection](#глава-9-конкурентность-и-отказоустойчивость-loom-deterministic-simulation-testing-и-fault-injection)
10. [Глава 10. Проектирование без невозможных состояний: «Parse, don't validate», Newtypes и Typestate](#глава-10-проектирование-без-невозможных-состояний-parse-dont-validate-newtypes-и-typestate)
11. [Глава 11. Дифференциальное тестирование: Lean 4 ↔ Rust ↔ TypeScript](#глава-11-дифференциальное-тестирование-lean-4--rust--typescript)
12. [Глава 12. Сводная матрица выбора, глоссарий и дорожная карта для `gantclub.ee`](#глава-12-сводная-матрица-выбора-глоссарий-и-дорожная-карта-для-gantclubee)
13. [Приложение А. Расширенный каталог формальных инструментов проверки ТЗ](#приложение-а-расширенный-каталог-формальных-инструментов-проверки-тз)
14. [Приложение Б. Статический анализ, цепочка поставок, инварианты PostgreSQL, отказоустойчивость и UI-регрессия](#приложение-б-статический-анализ-цепочка-поставок-инварианты-postgresql-отказоустойчивость-и-ui-регрессия)
15. [Приложение В. Формальная проверка и надёжность SEO и GEO (AI Search)](#приложение-в-формальная-проверка-и-надёжность-seo-и-geo-ai-search)

---

## Глава 1. Пирамида надёжности: почему 100% покрытия кода недостаточно

Даже идеальное **100% покрытие строк, веток и функций** отвечает лишь на один вопрос: *«выполнилась ли каждая строчка во время тестов?»*. Оно **не** отвечает на три гораздо более важных вопроса:

1. **Проверено ли само техническое задание (ТЗ)?** Код может безукоризненно реализовывать противоречивое или неполное требование (например, гонку между двумя администраторами или забытое состояние подписки).
2. **Проверяют ли тесты реальные свойства, а не просто проходят мимо?** Если убрать проверку `if !is_admin()` или заменить `<` на `<=`, тест без точной проверки эффекта может остаться зелёным.
3. **Нет ли бага на непроверенном входе?** Миллиарды комбинаций `i64`, дат перехода летнего/зимнего времени, вложенного HTML или переключений потоков физически невозможно перечислить примерами.

```mermaid
flowchart TB
    L6["Уровень 6: Дедуктивные доказательства (Lean 4, Aeneas, Verus, Rattle)"]
    L5["Уровень 5: Модел-чекинг ТЗ и кода (TLA+, Quint, Alloy 6, Z3, Kani, Loom)"]
    L4["Уровень 4: Мета-качество тестов (cargo-mutants, StrykerJS)"]
    L3["Уровень 3: Генеративные проверки (proptest, fast-check, cargo-fuzz, Schemathesis)"]
    L2["Уровень 2: Типы и приёмочные спецификации (Newtypes, Typestate, OpenAPI, Gherkin BDD)"]
    L1["Уровень 1: Unit/Integration/E2E тесты, 100% покрытие, линтеры и сканеры безопасности"]

    L6 --> L5 --> L4 --> L3 --> L2 --> L1
```

**Два главных принципа надёжной инженерии:**
- **Разделяйте проверку ТЗ и проверку кода:** сначала убедитесь, что само требование не противоречиво (TLA+, Quint, Alloy, Z3, OpenAPI), и только потом доказывайте, что реализация ему соответствует.
- **Комбинируйте уровни:** ни один инструмент не заменяет остальные. Формальное доказательство `availability.rs` не поймает опечатку в CSS или обрыв сети к PostgreSQL, а Playwright E2E не переберёт весь диапазон `i64`.

---

## Глава 2. Формальная проверка ТЗ на конкурентность: TLA+, PlusCal и Quint

### Зачем это нужно

Самые дорогие ошибки в веб-приложениях возникают при **одновременной работе** нескольких акторов:
- редактор в админке сохраняет событие, пока AI-агент вызывает MCP `update_event`, а фоновый `fienta_sync` перезаписывает афишу;
- два параллельных запроса пытаются использовать один и тот же одноразовый токен OAuth `state`;
- пользователь нажимает «Оплатить» в момент, когда истекла подписка и идёт синхронизация заказов.

В таких системах проверяют два класса свойств:
- **Safety («плохое никогда не случится»):** невозможен *lost update*, один OAuth-токен нельзя обменять дважды, обычный участник не получает права администратора.
- **Liveness («хорошее когда-нибудь произойдёт»):** каждая начатая публикация статического сайта рано или поздно переходит из состояния `building` в `succeeded` или `failed` (не зависает навсегда).

### Классический TLA+ / PlusCal

**TLA+** (автор — Лесли Лэмпорт) описывает систему как множество состояний и допустимых переходов (*Next-state relation*). Проверяется двумя движками:
- **TLC** — явный модел-чекер, обходящий пространство состояний в ширину (BFS) и выдающий **минимальную трассу контрпримера** при нарушении инварианта;
- **Apalache** — символьный модел-чекер поверх SMT-решателя **Z3** (масштабируется на большие и параметризованные состояния).

**PlusCal** — процедурная надстройка над TLA+, напоминающая псевдокод, которая транслируется в TLA+.

### Современный язык Quint (синтаксис в стиле TypeScript/Rust)

**Quint** работает поверх той же экосистемы (Apalache + встроенный симулятор), но выглядит привычно для веб- и бэкенд-разработчиков.

Пример модели оптимистичной блокировки `If-Match` и одноразового `take_oauth_flow` для `gantclub.ee`:

```quint
module gantclub_concurrency {
  type Writer = "admin_ui" | "mcp_client"

  var catalogVersion: int
  var lastWriteBy: str
  var acceptedVersion1: bool
  var acceptedVersion2: bool

  action init = all {
    catalogVersion' = 1,
    lastWriteBy' = "seed",
    acceptedVersion1' = false,
    acceptedVersion2' = false,
  }

  // Два писателя прочитали версию 1 и одновременно пытаются сохранить изменения.
  action writeAdmin(expected: int) = all {
    expected == catalogVersion,
    catalogVersion' = catalogVersion + 1,
    lastWriteBy' = "admin_ui",
    acceptedVersion1' = true,
    acceptedVersion2' = acceptedVersion2,
  }

  action writeMcp(expected: int) = all {
    expected == catalogVersion,
    catalogVersion' = catalogVersion + 1,
    lastWriteBy' = "mcp_client",
    acceptedVersion1' = acceptedVersion1,
    acceptedVersion2' = true,
  }

  action step = any {
    writeAdmin(1),
    writeMcp(1),
  }

  // Safety-инвариант: при общем стартовом If-Match: 1
  // НЕ могут успешно завершиться ОБЕ записи одновременно.
  val noLostUpdate: bool = not(acceptedVersion1 and acceptedVersion2)
}
```

Команды проверки:

```bash
# Случайная симуляция (быстрый дымовой поиск багов)
quint run gantclub_concurrency.qnt --invariant=noLostUpdate --max-samples=10000

# Полная формальная проверка через Apalache / Z3
quint verify gantclub_concurrency.qnt --invariant=noLostUpdate --max-steps=5
```

Если убрать проверку `expected == catalogVersion` в любом из действий, Quint/TLC мгновенно покажет точную пошаговую трассу, как вторая запись затёрла первую.

---

## Глава 3. Реляционная проверка ТЗ и поиск контрпримеров: Alloy 6

**Alloy 6** идеально подходит для **моделирования предметной области и связей между сущностями** — ещё до того, как вы создали таблицы в PostgreSQL. Под капотом работает SAT-решатель (Kodkod/MiniSat/Z3), который перебирает все возможные «маленькие миры» до заданного размера (*small scope hypothesis*: большинство ошибок логики проявляется уже на 3–6 сущностях).

Пример модели участников, ролей, заявок и правила «администратор не может снять роль сам с себя» для `gantclub.ee`:

```alloy
enum Role { Member, Admin }

sig MemberAccount {
  var role: one Role,
  verified: one Bool,
  envAdmin: one Bool
}

// Инвариант: все адреса из MEMBER_ADMIN_EMAILS всегда считаются администраторами.
fact EnvAdminsAlwaysAdmin {
  always all m: MemberAccount | m.envAdmin = True => m.role = Admin
}

// Операция изменения роли актором actor над целью target.
pred setRole[actor, target: MemberAccount, next: Role] {
  actor.role = Admin
  not (actor = target and next = Member)
  target.envAdmin = False
  target.role' = next
  all other: MemberAccount - target | other.role' = other.role
}

// Проверка (assertion): существует ли контрпример, в котором
// последний администратор теряет права и клуб остаётся без админа?
assert AlwaysSomeAdmin {
  some m: MemberAccount | m.role = Admin
  implies
  always some m: MemberAccount | m.role = Admin
}

check AlwaysSomeAdmin for 4 MemberAccount, 5 steps
```

**Что умеет Alloy, чего не видно в обычном ТЗ:**
- **Непротиворечивость (`run`):** проверяет, что существует *хотя бы один* валидный сценарий, удовлетворяющий всем требованиям сразу (если правила случайно запрещают друг друга, Alloy скажет *unsatisfiable*).
- **Отсутствие дыр (`check`):** ищет контрпримеры и рисует наглядный граф объектов и связей, в котором ваше правило ломается.

---

## Глава 4. Проверка матриц прав и бизнес-правил: Z3 (SMT), Cedar и OPA Rego

Когда в ТЗ есть таблица решений с 5–8 булевыми и числовыми условиями, человек неизбежно забывает какую-нибудь комбинацию (например, «неподтверждённый участник + `billingError` + активная старая подписка»).

### 4.1. Проверка полноты и непротиворечивости через Z3 (SMT-решатель)

```python
from z3 import Bool, And, Or, Not, Solver, sat

plan_available = Bool("plan_available")
verified = Bool("verified")
orders_synced = Bool("orders_synced")
has_sub = Bool("has_sub")
can_renew = Bool("can_renew")

# Ветки правила checkout_decision из бэкенда
r_503 = Or(Not(plan_available), And(verified, Not(orders_synced)))
r_409 = And(plan_available, verified, orders_synced, has_sub, Not(can_renew))
r_200 = And(plan_available, Or(Not(verified), orders_synced), Or(Not(verified), Not(has_sub), can_renew))

s = Solver()
# 1. Проверка ПОЛНОТЫ: нет ни одной комбинации, не попавшей ни в одну ветку
s.add(Not(Or(r_503, r_409, r_200)))
assert s.check() != sat, f"Найдена забытая ветка: {s.model()}"

# 2. Проверка НЕОДНОЗНАЧНОСТИ (пересечений): никакие два кода не истинны одновременно
for a, b in [(r_503, r_409), (r_503, r_200), (r_409, r_200)]:
    s = Solver()
    s.add(And(a, b))
    assert s.check() != sat, f"Найдено противоречие: {s.model()}"

print("Матрица checkout_decision полна и непротиворечива!")
```

### 4.2. Языки политик доступа: Cedar и OPA Rego

- **AWS Cedar** — язык политик RBAC/ABAC с **встроенной формальной верификацией на Z3** (*automated reasoning*): позволяет доказывать теоремы вида «никакой пользователь с `role == member` не может выполнить действие `deleteEvent`» прямо по тексту политики.
- **OPA / Rego** — стандарт для политик авторизации и Kubernetes/CI-гвардов с удобным декларативным синтаксисом и тестами.

---

## Глава 5. Исполняемые спецификации: Gherkin/BDD, OpenAPI 3.1, JSON Schema и Schemathesis

Чтобы ТЗ не устаревало в Google Docs, оно должно **выполняться автоматически при каждом изменении кода**:

| Инструмент | Роль | Как применяется в `gantclub.ee` |
|---|---|---|
| **Gherkin / BDD** | Человекочитаемое приёмочное ТЗ (`Given / When / Then`) | Уже работает в `features/*.feature` (Svelte 100%, Rust BDD, Chromium E2E) |
| **OpenAPI 3.1** | Формальный контракт всех REST-маршрутов, статусов, заголовков и форматов | Описывает `/api/admin/*` и `/api/member/*` (включая `If-Match`, `409`, `403`, `401`) |
| **JSON Schema** | Строгая валидация структур запросов и ответов | Описывает входные/выходные схемы 20 MCP-инструментов и `db/seed.json` |
| **Schemathesis** | Автоматический property-based фаззер по OpenAPI-схеме | Генерирует сотни невалидных/граничных HTTP-запросов, проверяет отсутствие `500`, утечек стектрейсов и нарушений схемы |

Пример запуска Schemathesis против тестового сервера (только локальное тестовое окружение):

```bash
schemathesis run openapi.yaml --url "$TEST_SERVER_URL" --checks all --hypothesis-max-examples=100
```

> **Почему это важно:** Schemathesis проверяет соответствие *реального* Axum-сервера заявленному ТЗ — находит неожиданные `500 Internal Server Error` при пустых строках, Unicode, огромных числах, неверных типах JSON и пропущенных полях.

---

## Глава 6. Мутационное тестирование: `cargo-mutants` и StrykerJS

### Как это работает

Инструмент намеренно **ломает ваш собственный код** (создаёт *мутантов*) и на каждом мутанте прогоняет тесты:
- тест **упал** → мутант **убит** (тест действительно проверяет этот кусок логики);
- тест **прошёл** → мутант **выжил** (у вас слепая зона, даже при 100% покрытии строк!).

Типичные мутации:
- `>` → `>=`, `<` → `<=`, `==` → `!=` (проверка граничных значений);
- `&&` → `||`, удаление `!` (проверка условий безопасности и RBAC);
- замена тела функции на `Ok(true)`, `Ok(vec![])`, `None`, `0` (проверка, что результат реально проверяется ассертом);
- пропуск оператора `+` → `-` или `+= 1` → `-= 1`.

**Метрика Mutation Score:**

$$\text{Mutation Score} = \frac{\text{Убитые мутанты}}{\text{Всего мутантов} - \text{Эквивалентные мутанты}} \times 100\%$$

*(Эквивалентный мутант не меняет наблюдаемое поведение — например, замена `x >= 0` на `x > -1` для целых чисел.)*

### Практическое применение

**Для Rust (`cargo-mutants`):**

```bash
cargo install cargo-mutants
# Точечный быстрый прогон по критическим модулям
cargo mutants --manifest-path backend/Cargo.toml -f src/member/availability.rs -f src/auth.rs
```

**Для TypeScript / Svelte (StrykerJS):**

```bash
npx stryker run --mutate "src/lib/events.ts,src/lib/calendar.ts,src/lib/ollama.ts"
```

> **Совет по стоимости:** не гоняйте мутационное тестирование на всём репозитории на каждом коммите. Запускайте его точечно на изменённых модулях (`--in-diff`) или раз в неделю в ночном CI.

---

## Глава 7. Property-Based Testing (`proptest`, `fast-check`) и Fuzzing (`cargo-fuzz`)

### 7.1. Шесть универсальных алгебраических свойств

Вместо того чтобы придумывать 3 примера руками, вы формулируете **свойство для всех входов**:

| Свойство | Формула | Пример в `gantclub.ee` |
|---|---|---|
| **Round-trip** | `decode(encode(x)) == x` | `toTallinnIsoDateTime` ↔ `parseTallinnDateTimeMs` |
| **Идемпотентность** | `f(f(x)) == f(x)` | `strip_legal_entities`, нормализация email/slug |
| **Инвариант** | `∀ x, P(f(x))` | `escapeJsonLd` не содержит `<`; `escapeIcsText` не содержит `\n`/`\r` |
| **Монотонность** | `x ≤ y → f(x) ≤ f(y)` | Увеличение лимита билетов не делает доступный билет недоступным |
| **Оракул** | `fast(x) == slow_ref(x)` | Zero-ICU `formatLocalizedDate` ↔ `Intl.DateTimeFormat` |
| **No-panic / No-crash** | `f(arbitrary_bytes)` не паникует | `parse_announcement`, `html_to_paragraphs`, `parseArticleBlocks` |

### 7.2. Пример на Rust (`proptest`)

```rust
use proptest::prelude::*;

proptest! {
    #[test]
    fn strip_legal_entities_is_idempotent(input in "\\PC{0,200}") {
        let once = strip_legal_entities(&input);
        let twice = strip_legal_entities(&once);
        prop_assert_eq!(once, twice);
    }

    #[test]
    fn ticket_stock_never_allows_negative_counts(
        limit in any::<Option<i64>>(),
        sold in i64::MIN..0,
        pending in any::<i64>(),
    ) {
        prop_assert!(!ticket_in_stock(limit, sold, pending));
    }
}
```

### 7.3. Пример на TypeScript (`fast-check`)

```ts
import fc from 'fast-check';
import { formatLocalizedDate } from './events.ts';
import { serializeJsonLd } from './site.ts';

// Оракул: проверяем zero-ICU форматтер на тысячах случайных дат против эталонного Intl
fc.assert(
  fc.property(
    fc.date({ min: new Date('2020-01-01'), max: new Date('2035-12-31') }),
    (d) => {
      const iso = d.toISOString();
      const got = formatLocalizedDate(iso, 'en', true);
      return /^\d{1,2} [A-Z][a-z]+ \d{4}$/.test(got);
    },
  ),
);

// Инвариант XSS: сериализованный JSON-LD никогда не содержит символ '<'
fc.assert(
  fc.property(fc.string(), (text) => !serializeJsonLd({ title: text }).includes('<')),
);
```

### 7.4. Fuzzing (`cargo-fuzz` / libFuzzer)

В отличие от `proptest`, **libFuzzer** использует обратную связь по покрытию веток (*coverage-guided*): сам мутирует байты, чтобы пробраться в самые глубокие ветки парсера, и находит **паники, OOM и катастрофический откат regex (ReDoS)**.

```rust
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = gantclub_backend::announcement::parse_announcement_text(text, &[]);
    }
});
```

Обязательные цели для фаззинга в `gantclub.ee`:
1. `parse_announcement_text` (произвольный текст из Telegram/MCP);
2. `html_to_paragraphs` и `strip_legal_entities` (внешний HTML от Fienta);
3. `save_uploaded_image` (недоверенные `dataUrl`-изображения);
4. JSON-RPC парсер MCP-сервера.

---

## Глава 8. Символьная и дедуктивная верификация Rust: Kani, Verus, Creusot, Prusti, Miri, Rattle и Aeneas → Lean 4

Экосистема формальной верификации Rust — одна из самых сильных в мире. Все инструменты решают близкие, но разные задачи:

| Инструмент | Подход | Уровень ручных усилий | Сильные стороны | Ограничения |
|---|---|---|---|---|
| **Miri** | Интерпретатор MIR (проверка UB) | Минимальный (запуск тестов) | Находит UB, гонки данных, утечки в `unsafe`/зависимостях | Не доказывает отсутствие багов на всех входах |
| **Kani** | Bounded Model Checking (CBMC/SMT) | Низкий (`#[kani::proof]`) | Автоматически проверяет паники, переполнения, `assert!` на всех входах | Ограничен размером циклов (`unwind`) |
| **Rattle + AnTT** | Контракты в комментариях + проверка типов | Средний | Лёгкий, уже работает в [availability.rs](../../backend/src/member/availability.rs) и [BUILD.bazel](../../backend/BUILD.bazel) | Ограничен узким подмножеством Rust |
| **Verus** | SMT-верификация (Z3) с `requires`/`ensures` | Средний/высокий | Поддерживает `unsafe` и конкурентность, высокая скорость | Специальный синтаксис макроса `verus! { ... }` |
| **Creusot / Prusti** | Дедуктивная верификация (Why3 / Viper) | Средний/высокий | Используют Rust ownership/prophecy для доказательств | Чувствительны к сложным Rust-идиомам |
| **Charon + Aeneas → Lean 4** | Трансляция safe-Rust в чистый Lean 4 | Средний/высокий | **Максимальная выразительность:** полная логика Lean 4 + Mathlib | Только safe-Rust (`#![forbid(unsafe_code)]`), без async/FFI |

### Пример Kani для `gantclub.ee`

```rust
#[cfg(kani)]
#[kani::proof]
fn proof_ticket_in_stock_never_panics() {
    let limit: Option<i64> = kani::any();
    let sold: i64 = kani::any();
    let pending: i64 = kani::any();

    let ok = ticket_in_stock(limit, sold, pending);
    if sold < 0 || pending < 0 {
        assert!(!ok);
    }
    if let Some(n) = limit {
        if sold >= 0 && pending >= 0 {
            assert_eq!(ok, i128::from(sold) + i128::from(pending) < i128::from(n));
        }
    }
}
```

> **Реальная связка в этом репозитории:** подробный разбор того, как [availability.rs](../../backend/src/member/availability.rs) напрямую извлекается через Charon + Aeneas в Lean 4 и проверяется тактиками `step*` / `scalar_tac` / `omega`, вынесен в отдельный учебник: [aeneas-rust-lean4-textbook.md](aeneas-rust-lean4-textbook.md).

---

## Глава 9. Конкурентность и отказоустойчивость: Loom, Deterministic Simulation Testing и Fault Injection

### 9.1. `loom`: исчерпывающий перебор переключений потоков

Обычные многопоточные тесты почти никогда не ловят редкие *race conditions* на `Atomic*`, `Mutex` и `Arc`. **`loom`** подменяет примитивы синхронизации и проверяет **каждое возможное** чередование потоков (DPOR — *Dynamic Partial Order Reduction*). Подходит для:
- кэша заказов Fienta (`AccessCache` в `member/access.rs`);
- состояния сборки `publish_state` в `store.rs`;
- счётчика попыток `KeyedRateLimiter` в `auth.rs`.

### 9.2. Deterministic Simulation Testing (DST) и Fault Injection

Подход, прославленный FoundationDB и TigerBeetle:
- все источники недетерминизма (время `now()`, генератор случайных чисел, сеть, БД) передаются через интерфейсы с **фиксированным `seed`**;
- при сбое любой тест воспроизводится **на 100% детерминированно** по одному числу `seed`;
- внедряются сбои (*fault injection*): HTTP `503` от Fienta, обрыв SMTP, зависание Ollama, конфликт `409` в PostgreSQL, неполный файл бэкапа — с проверкой, что данные не теряются и повторные запросы **идемпотентны**.

---

## Глава 10. Проектирование без невозможных состояний: «Parse, don't validate», Newtypes и Typestate

Самая дешёвая верификация — та, которую бесплатно выполняет **сам компилятор** при каждой сборке.

### 10.1. «Parse, don't validate» и Newtypes в Rust

Вместо того чтобы передавать сырой `String` и надеяться, что кто-то раньше проверил его:

```rust
/// Невозможно создать без прохождения валидатора: конструктор приватный.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeWebpFilename(String);

impl SafeWebpFilename {
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let ok = raw.ends_with(".webp")
            && !raw.contains("..")
            && raw.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
        if ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err("Некорректное имя изображения.")
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
```

После этого функция `serve_preview(name: SafeWebpFilename)` **на уровне системы типов** не может получить путь с `../` или `\`.

### 10.2. Typestate Pattern для аутентификации и RBAC

```rust
pub struct Guest;
pub struct VerifiedMember { pub email: String }
pub struct Admin { pub email: String }

pub struct Session<State> {
    state: State,
}

impl Session<Admin> {
    /// Этот метод ФИЗИЧЕСКИ НЕЛЬЗЯ вызвать для Guest или VerifiedMember —
    /// код просто не скомпилируется.
    pub fn list_directory(&self) { /* ... */ }
}
```

### 10.3. Branded Types в TypeScript

```ts
declare const __brand: unique symbol;
export type TallinnIsoDate = string & { readonly [__brand]: 'TallinnIsoDate' };
export type LoopbackOllamaUrl = string & { readonly [__brand]: 'LoopbackOllamaUrl' };
```

---

## Глава 11. Дифференциальное тестирование: Lean 4 ↔ Rust ↔ TypeScript

Когда одно правило существует сразу в трёх местах (формальная модель в Lean 4, бэкенд на Rust и фронтенд на TypeScript), возникает риск **дрейфа реализаций** (*specification drift*):

```mermaid
flowchart LR
    GEN["Генератор граничных и случайных входов\n(proptest / fast-check)"]
    LEAN["Lean 4 оракул\n(эталонная спецификация)"]
    RS["Rust реализация\n(backend/)"]
    TS["TypeScript реализация\n(src/lib/)"]
    CMP["Проверка равенства:\nLean == Rust == TS"]

    GEN --> LEAN --> CMP
    GEN --> RS --> CMP
    GEN --> TS --> CMP
```

Идеальные кандидаты для дифференциальной сверки в `gantclub.ee`:
1. **`fienta_payment_url`** (`member/fienta.rs` ↔ `src/lib/membership.ts` ↔ спецификация);
2. **`isLoopbackOllamaUrl`** (`ollama.rs` ↔ `src/lib/ollama.ts` ↔ [Security.lean](../../formal/specs/GantClub/Security.lean));
3. **Расписание и статусы** (`src/lib/events.ts` ↔ [Schedule.lean](../../formal/specs/GantClub/Schedule.lean));
4. **Календарные даты `Europe/Tallinn` DST** (`src/lib/events.ts` ↔ [TallinnDst.lean](../../formal/specs/GantClub/TallinnDst.lean));
5. **Разрешение и сброс текстов сайта** (`site_texts.rs` ↔ `src/lib/site-texts.ts` ↔ [CatalogAndFeeds.lean](../../formal/specs/GantClub/CatalogAndFeeds.lean)).

---

## Глава 12. Сводная матрица выбора, глоссарий и дорожная карта для `gantclub.ee`

### Сводная таблица инструментов

| Задача | Лучший инструмент | Стоимость внедрения | Что даёт |
|---|---|---|---|
| Проверить ТЗ на гонки и зависания | **Quint** / **TLA+** | Средняя | Safety и Liveness трассы контрпримеров |
| Проверить сущности, роли и связи в ТЗ | **Alloy 6** | Низкая/средняя | Поиск противоречий и дыр в требованиях |
| Проверить таблицу бизнес-правил / RBAC | **Z3** / **Cedar** | Низкая | Полнота и непротиворечивость веток |
| Проверить соответствие HTTP/MCP-схемам | **OpenAPI 3.1 + Schemathesis** | Низкая | Автоматический контрактный фаззинг |
| Проверить, насколько сильны наши тесты | **`cargo-mutants` + StrykerJS** | Низкая | Находит «выживших мутантов» (слепые зоны) |
| Проверить парсеры и инварианты на случайных входах | **`proptest` + `fast-check`** | Низкая | Автоматический shrinking до минимального бага |
| Найти паники/ReDoS/OOM на мусорных байтах | **`cargo-fuzz` (libFuzzer)** | Средняя | Непрерывный coverage-guided фаззинг |
| Автоматически проверить Rust на overflow/паники | **Kani** | Низкая/средняя | Bounded model checking без ручных доказательств |
| Доказать теоремы о **настоящем** Rust-коде | **Charon + Aeneas → Lean 4** | Высокая | Математическая гарантия без границ на размер |
| Перебрать все переключения потоков | **`loom`** | Средняя | Исчерпывающий поиск гонок в `Arc`/`Mutex` |
| Убрать целые классы багов через компилятор | **Newtypes + Typestate** | Низкая | Невозможные состояния не компилируются |
| Исключить расхождение Lean ↔ Rust ↔ TS | **Дифференциальное тестирование** | Низкая/средняя | Единый эталон для всех слоёв |

### Короткий глоссарий

- **Safety («безопасность»)** — плохое состояние *никогда* не наступает.
- **Liveness («живучесть»)** — ожидаемое хорошее состояние *рано или поздно* наступает.
- **Контрпример (counterexample)** — минимальная последовательность шагов или входных данных, нарушающая свойство.
- **Shrinking** — автоматическое упрощение найденного случайного бага (например, строка длиной 500 байт сжимается до `"OÜ"`).
- **Mutation Score** — доля внесённых в код искусственных багов, обнаруженных тестами.
- **Soundness (корректность)** — если доказательство прошло, нарушение свойства математически невозможно (в рамках модели).
- **Functional Core / Imperative Shell** — архитектура, где чистая логика отделена от ввода-вывода (сети, БД, времени) для лёгкого тестирования и верификации.

### Поэтапная дорожная карта для `gantclub.ee`

1. **Шаг 1 (быстрый эффект, высокая отдача):** запустить `cargo-mutants` на `backend/src/member/` и `backend/src/auth.rs`, а также StrykerJS на `src/lib/events.ts`, `src/lib/calendar.ts`, `src/lib/ollama.ts`.
2. **Шаг 2 (парсеры и внешние входы):** добавить `proptest` и `cargo-fuzz` для `parse_announcement_text`, `html_to_paragraphs`, `strip_legal_entities`, и `fast-check` для `escapeIcsText`, `serializeJsonLd`, `formatLocalizedDate`.
3. **Шаг 3 (автоматический model checking Rust):** добавить `#[kani::proof]` для чистых валидаторов и денежных/временных расчётов.
4. **Шаг 4 (проверка ТЗ до кода):** завести компактные модели **Quint** для `If-Match`/OAuth/OTP и **Alloy 6** для прав доступа, плюс OpenAPI + **Schemathesis** для REST API.
5. **Шаг 5 (типы и дифференциальная сверка):** внедрить Newtypes (`SafeWebpFilename`, `LoopbackOllamaUrl`, `VerifiedEmail`) и дифференциальный тест между `formal/specs/` (Lean 4), `backend/` (Rust) и `src/lib/` (TypeScript).
6. **Шаг 6 (математическая гарантия ядра):** расширять покрытие прямой верификации **Charon + Aeneas → Lean 4** (уже работает на [availability.rs](../../backend/src/member/availability.rs)) по мере выделения новых чистых функций в *Functional Core*.

---

## Приложение А. Расширенный каталог формальных инструментов проверки ТЗ

Помимо TLA+/Quint, Alloy 6, Z3, OpenAPI/Schemathesis и Gherkin/BDD, существуют специализированные инструменты для временных, вероятностных, межсервисных и пошаговых спецификаций:

| Инструмент | Класс задач в ТЗ | Сильные стороны | Где полезен в `gantclub.ee` |
|---|---|---|---|
| **Event-B / B-Method** (**Rodin + ProB**) | Пошаговое уточнение (*refinement*) | Доказывает, что детальное ТЗ сохраняет инварианты абстрактного ТЗ; **ProB** анимирует модель и ищет deadlock | Эволюция системы членства от заявок к подтверждённым подпискам |
| **UPPAAL** *(Timed Automata)* | **Временные требования** и таймауты | Точно проверяет интервалы и гонки по часам | TTL OTP (10 минут), окно продления (7 дней), интервалы ретраев и rate-limit |
| **SPIN (Promela)** | Протоколы обмена сообщениями | Классический LTL-модел-чекер конкурентных процессов | Очередь сборок `publish`, вебхуки и протоколы авторизации |
| **NASA FRET + nuXmv** | Перевод **текстового ТЗ** в LTL/CTL | Структурированные шаблоны фраз (*«после X в течение T наступит Y»*) + проверка непротиворечивости | Автоматическая формализация требований безопасности и SLA |
| **Dafny** | Исполняемый верифицируемый прототип | Спецификация с `requires`/`ensures`/`invariant` (Z3) сразу запускается и компилируется в Go/C#/Python/JS | Эталонный прототип алгоритма расчёта календарных подписок |
| **PRISM** | Вероятностный модел-чекинг | Считает вероятность сбоя, потерь или исчерпания лимита при заданных вероятностях ошибок сети | Оценка SLA и поведения ретраев при деградации Fienta / SMTP |
| **Coq (Rocq) / Isabelle/HOL / F\*** | Промышленные пруверы теорем | Уровень компиляторов и криптографии; **Aeneas** поддерживает экспорт в Lean 4, Rocq и F\* | Альтернатива Lean 4 для команд с опытом в OCaml/Rocq |
| **Pact** *(Consumer-Driven Contracts)* | Межсервисные контракты | Потребитель (SvelteKit / MCP-клиент) фиксирует ожидания, провайдер (Rust Axum) проверяет их в CI | Гарантия, что изменения API не сломают личный кабинет и AI-агентов |

Готовая исполняемая Quint-спецификация основных правил конкурентности, OAuth и RBAC для `gantclub.ee` добавлена в [gantclub_spec.qnt](../../formal/specs/quint/gantclub_spec.qnt).

---

## Приложение Б. Статический анализ, цепочка поставок, инварианты PostgreSQL, отказоустойчивость и UI-регрессия

### Б.1. Глубокий статический анализ и цепочка поставок

- **CodeQL** и **Semgrep** — межпроцедурный анализ потоков данных (*taint analysis*) от HTTP-входа до SQL/HTML/файловой системы и собственные архитектурные правила репозитория. Для `gantclub.ee` подготовлен набор правил [gantclub-rules.yml](../../.semgrep/gantclub-rules.yml), запрещающий:
  - динамическую конкатенацию SQL через `sqlx::query(&format!(...))`;
  - блоки `unsafe { ... }` в `backend/src/`;
  - `eval(...)`, `new Function(...)`, `.innerHTML`/`.outerHTML` в `src/` и `server/public/`;
  - внешние ссылки `<a target="_blank">` без `rel="noopener"`.
- **`cargo-geiger`** — подсчёт транзитивного `unsafe`-кода в зависимостях (даже когда собственный код помечен `#![forbid(unsafe_code)]`).
- **`cargo-vet` + SBOM (CycloneDX)** — аудит обновлений зависимостей и полная опись пакетов для быстрого реагирования на новые CVE.

### Б.2. Инварианты на уровне PostgreSQL (последняя линия обороны)

Даже если ошибка прорвалась через приложение, СУБД не должна допустить порчу данных:
- строгие `CHECK`, `NOT NULL`, `UNIQUE` и `FOREIGN KEY` на таблицах событий, статей и участников;
- **`EXCLUDE USING gist`** — запрет пересекающихся временных интервалов на уровне таблицы;
- **Row-Level Security (RLS)** — изоляция строк участников на уровне самой базы;
- **Expand-Contract миграции** (совместимые с откатом) и регулярный автотест полного восстановления из бэкапа на чистой БД.

### Б.3. Отказоустойчивость в рантайме (Runtime & Resilience)

- **`Idempotency-Key`** на мутирующих `POST`-запросах — повторный клик или ретрай сети не создаёт дубль заявки/события.
- **Circuit Breaker, Bulkhead и Exponential Backoff + Jitter** для внешних сервисов (Fienta, Google OAuth, SMTP, Ollama), чтобы сбой одного провайдера не блокировал весь бэкенд.
- **Runtime Verification (RV)** — проверка инвариантов (монотонность `version`, допустимые переходы `publish_state`) на реальных трассах staging.
- **Shadow Traffic / Canary + Synthetic Monitoring** — постепенная выкладка и непрерывные проверки живого сайта.

### Б.4. Надёжность фронтенда и UI

- **Visual Regression Testing** в Playwright (снимки ключевых страниц на desktop/mobile) — автоматически ловит сползшую вёрстку, обрезанные кнопки и сбои шрифтов.
- **Автоматический аудит доступности (`axe-core`)** — проверяет контрастность, `aria-*`-атрибуты, заголовки и клавиатурную навигацию в реальном Chromium.

---

## Приложение В. Формальная проверка и надёжность SEO и GEO (AI Search)

Для публичного сайта клуба **SEO** (классический поиск Google/Bing) и **GEO** (*Generative Engine Optimization* — видимость и цитируемость в ChatGPT Search, Perplexity, Google AI Overviews, Claude и Gemini) — это не маркетинг «на глаз», а набор **строго проверяемых контрактов и инвариантов**, которые можно доказывать и тестировать в CI точно так же, как безопасность и бизнес-логику.

```mermaid
flowchart LR
    DB["PostgreSQL (Single Source of Truth)\nevents, articles, site_texts"]
    HTML["HTML + meta + hreflang + canonical"]
    LD["JSON-LD Schema.org\n(Event, Article, FAQPage, Organization)"]
    FEEDS["robots.txt, sitemap.xml,\nrss.xml, llms.txt, llms-full.txt"]
    MCP["MCP API (/api/mcp,\n/.well-known/mcp.json)"]
    CI["Контрактные тесты SEO/GEO\n(tests/seo.test.ts, E2E, Lean 4)"]

    DB --> HTML --> CI
    DB --> LD --> CI
    DB --> FEEDS --> CI
    DB --> MCP --> CI
```

### В.1. Формальные инварианты технического SEO

| Инвариант SEO | Точная формулировка | Как проверяется в `gantclub.ee` |
|---|---|---|
| **Симметрия и рефлексивность `hreflang`** | Если страница `A` ссылается на `B` через `hreflang`, то `B` ссылается на `A` и на саму себя (`ru`/`en`/`et`/`uk` + `x-default`) | Автотесты `tests/seo.test.ts` и `tests/page-meta.test.ts` |
| **Единственность `canonical`** | У каждой индексируемой страницы ровно один `canonical`, абсолютный HTTPS URL с завершающим `/` | `tests/seo.test.ts`, проверка сборки `build/` |
| **Согласованность `sitemap.xml` ↔ HTML** | Каждый URL в `sitemap.xml` отдаёт `200 OK`, не содержит `noindex`, совпадает со своим `canonical` и не является редиректом | `tests/seo.test.ts` + `pytest tests/e2e/test_public_site.py` |
| **Исключение черновиков из фидов** | `∀ a: a.status = draft → a ∉ sitemap ∧ a ∉ rss ∧ a ∉ llms-full` | Доказано в [CatalogAndFeeds.lean](../../formal/specs/GantClub/CatalogAndFeeds.lean) (`publishedFeed_excludes_drafts`) + тесты |
| **Жёсткие лимиты сниппетов** | `title.length ≤ 60`, `description.length ≤ 155` для каждого события и статьи | `buildEventPageTitle`, `buildArticlePageTitle`, `buildMetaDescription` + BDD-тесты |
| **Безопасность JSON-LD** | Внутри `<script type="application/ld+json">` не встречается `<` / `</script>` | Доказано в [Security.lean](../../formal/specs/GantClub/Security.lean) (`escapeJsonLdChars_no_lt`) |
| **Отсутствие страниц-сирот и битых ссылок** | Каждая индексируемая страница достижима из навигации/хабов/карты сайта; 0 внутренних `404` | `tests/docs-integrity.test.ts` + E2E-обход |
| **Core Web Vitals как инвариант** | `width`/`height` на всех изображениях (CLS = 0), `preload` hero-картинки (LCP), zero-ICU рендер дат (INP) | `npm run bench:quick`, Lighthouse / PageSpeed |

### В.2. Формальные инварианты и инженерия GEO (Generative Engine Optimization)

AI-поисковики и LLM-агенты оценивают сайт иначе, чем классический краулер: им критичны **непротиворечивость фактов**, **машиночитаемая структура** и **доступность для краулинга**.

1. **Единый источник истины (Single Source of Truth):**
   - HTML-страница, JSON-LD, `llms.txt`, `llms-full.txt`, `rss.xml` и MCP-ответы (`/api/mcp`, `/.well-known/mcp.json`) строятся из **одних и тех же** записей PostgreSQL.
   - **Инвариант консистентности фактов:** дата, время, цена, площадка, статус (`upcoming`/`past`/`postponed`), отсутствие названий юридических лиц и корректные ссылки обязаны совпадать во всех 4 каналах вывода. Расхождение между HTML и JSON-LD/`llms-full.txt` снижает доверие AI-движков и провоцирует галлюцинации.
2. **Ясность сущностей (*Entity Clarity*):**
   - На каждой ключевой странице явно связаны сущности `Organization` (`GANT Discussion Club`), `Event`, `Place`, `Person` (спикеры, команда) и `Article`.
   - Консистентное именование на всех 4 языках (`ru`, `en`, `et`, `uk`) без смешения языков внутри локализованного URL.
3. **Answer-First структура для цитирования в AI-ответах:**
   - Короткий прямой ответ в первом абзаце, списки фактов (`<dl>`), FAQ-блоки с `FAQPage` JSON-LD, оглавления (`TOC`) в длинных учебниках/статьях и явные даты `publishedAt`/`updatedAt` (сигнал свежести для RAG-индекса).
4. **Осознанная политика `robots.txt` для AI-краулеров:**
   - Явные правила для поисковых и ассистентных ботов (`OAI-SearchBot`, `PerplexityBot`, `ClaudeBot`, `Google-Extended`), чтобы не заблокировать цитирование случайно и при этом контролировать приватные разделы (`/api/`, `/admin/`, `/account/`).
5. **Автоматический мониторинг и обратная связь:**
   - **IndexNow** + **Google Search Console** — мгновенное уведомление о новых/обновлённых страницах и контроль ошибок индексации.
   - **Регулярные проверки цитируемости (AI Visibility Checks)** — периодический прогон контрольных вопросов (например, *«дискуссионные клубы в Таллинне»*, *«GANT Club Tallinn»*) в AI-поисковиках и проверка, что бот возвращает актуальные даты, цены и рабочие ссылки на `gantclub.ee`.
   - **Инвариант доступности в CI:** ни один PR не должен ломать `build/robots.txt`, `build/sitemap.xml`, `build/llms.txt`, `build/llms-full.txt`, `build/rss.xml` и JSON-LD-парсинг (`JSON.parse` каждого блока на всех собранных HTML-страницах).

Подробное практическое руководство по SEO и GEO вынесено в профильный [Учебник по техническому, контентному и AI SEO](seo-textbook.md).

---

### Связанные материалы репозитория

- [Учебник по Aeneas: прямая верификация Rust-кода в Lean 4](aeneas-rust-lean4-textbook.md)
- [Учебник по техническому, контентному и AI SEO (GEO)](seo-textbook.md)
- [Учебник по всем технологиям gantclub.ee](gantclub-technologies-textbook.md)
- [Подробное руководство по безопасности](security.md)
- [Полная энциклопедия веб-атак (38 классов)](web-attacks.md)
- [Исполняемая Quint-спецификация ТЗ (`If-Match`, OAuth, RBAC)](../../formal/specs/quint/gantclub_spec.qnt)
- [Пользовательские правила Semgrep для `gantclub.ee`](../../.semgrep/gantclub-rules.yml)
- [Автономные спецификации Lean 4 (`formal/specs/`)](../../formal/specs/GantClub.lean)
- [Прямая верификация Rust через Aeneas (`formal/aeneas/`)](../../formal/aeneas/lean/GantClubAeneas.lean)
- [Формальные контракты Rattle + AnTT](../../backend/BUILD.bazel)
