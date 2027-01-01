# Учебник по Aeneas: прямая верификация Rust-кода в Lean 4

> Практическое руководство на материале реального проекта **GANT Discussion Club (`gantclub.ee`)**. Разбираем весь конвейер от исходного safe-Rust файла [availability.rs](../../backend/src/member/availability.rs) через **Charon (LLBC)** и **Aeneas** до машинно проверяемых теорем в **Lean 4**.

---

## Содержание

1. [Глава 1. Зачем нужна прямая верификация Rust-кода](#глава-1-зачем-нужна-прямая-верификация-rust-кода)
2. [Глава 2. Архитектура конвейера: Rust → MIR → Charon (LLBC) → Aeneas → Lean 4](#глава-2-архитектура-конвейера-rust--mir--charon-llbc--aeneas--lean-4)
3. [Глава 3. Владение, заимствования и backward functions](#глава-3-владение-заимствования-и-backward-functions)
4. [Глава 4. Монада `Result`, машинные целые и отсутствие переполнений](#глава-4-монада-result-машинные-целые-и-отсутствие-переполнений)
5. [Глава 5. Разбор реальной верификации `availability.rs` в GANT Club](#глава-5-разбор-реальной-верификации-availabilityrs-в-gant-club)
6. [Глава 6. Чистый Lean 4 vs Aeneas: обзор всех модулей `formal/specs/`](#глава-6-чистый-lean-4-vs-aeneas-обзор-всех-модулей-formallean)
7. [Глава 7. Установка инструментов, локальный запуск и CI](#глава-7-установка-инструментов-локальный-запуск-и-ci)
8. [Глава 8. Паттерн Functional Core / Imperative Shell для Axum и SQLx](#глава-8-паттерн-functional-core--imperative-shell-для-axum-и-sqlx)
9. [Глава 9. Типичные ошибки и их диагностика](#глава-9-типичные-ошибки-и-их-диагностика)
10. [Глава 10. Чеклист внедрения Aeneas в реальный Rust-проект](#глава-10-чеклист-внедрения-aeneas-в-реальный-rust-проект)

---

## Глава 1. Зачем нужна прямая верификация Rust-кода

Обычные unit-, интеграционные и BDD-тесты доказывают наличие корректного поведения только на конечном числе выбранных входов. Для критической арифметики и прав доступа этого бывает недостаточно — ошибка может прятаться на границе `i64::MAX`, `-1`, високосного дня `29 февраля` или редкой последовательности переходов автомата.

В проекте `gantclub.ee` используются четыре дополняющих друг друга уровня гарантий:

| Уровень | Инструмент | Что проверяет | Где в репозитории |
|---|---|---|---|
| **Тесты и BDD** | `cargo test`, `node --test`, Playwright | Реальный HTTP, PostgreSQL, браузер, покрытие 100% | `backend/tests/`, `tests/bdd/` |
| **Контракты в комментариях** | **Rattle + AnTT** (Bazel) | Арифметические контракты `// rattle:` рядом с Rust | [availability.rs](../../backend/src/member/availability.rs), [BUILD.bazel](../../backend/BUILD.bazel) |
| **Формальная модель** | **Чистый Lean 4** | Бизнес-законы, DST `Europe/Tallinn`, RBAC, XSS/SSRF/ICS | [GantClub.lean](../../formal/specs/GantClub.lean) |
| **Прямая верификация Rust** | **Charon + Aeneas → Lean 4** | **Сам скомпилированный Rust-код** без ручного переписывания | [formal/aeneas/](../../formal/aeneas/lean/GantClubAeneas.lean) |

**Ключевое отличие Aeneas от ручной модели в Lean 4:** вы не переписываете алгоритм вручную (рискуя, что модель разойдётся с реальным кодом). **Charon** и **Aeneas** автоматически транслируют ваш настоящий Rust-код в чистые функциональные определения Lean 4. Если кто-то изменит строчку в [availability.rs](../../backend/src/member/availability.rs) и сломает инвариант, доказательство перестанет компилироваться.

---

## Глава 2. Архитектура конвейера: Rust → MIR → Charon (LLBC) → Aeneas → Lean 4

```mermaid
flowchart LR
    RS["Rust-код (#![forbid(unsafe_code)])\nbackend/src/member/availability.rs"]
    MIR["rustc MIR\n(после borrow-checker)"]
    CH["Charon\n(charon-driver)"]
    LLBC["LLBC\n(Low-Level Borrow Calculus)"]
    AE["Aeneas\n(транслятор)"]
    LEAN["Сгенерированный Lean 4\nGantclubAvailability.lean"]
    PRF["Доказательства в Lean 4\nProofs.lean (0 sorry / 0 axiom)"]

    RS --> MIR --> CH --> LLBC --> AE --> LEAN --> PRF
```

Разбор каждого этапа:

1. **`rustc` и MIR (Mid-level Intermediate Representation):** Charon подключается к `rustc` через `rustc-dev` и забирает типизированный MIR, уже прошедший проверки типов и **borrow-checker**.
2. **Charon → LLBC:** строит структурированное представление **Low-Level Borrow Calculus** — восстанавливает `if`/`else`/`match`/`loop` из графа базовых блоков CFG, сохраняя точные сведения о временах жизни, мутабельных ссылках и переполнениях.
3. **Aeneas:** устраняет ссылки и мутацию за счёт линейной семантики безопасного Rust, переводя функции в **чистый функциональный код** с явной монадой ошибок `Result α`.
4. **Lean 4 (`lake build`):** ядро Lean 4 проверяет ваши теоремы над сгенерированными функциями. В конце проверки дополнительно выполняется `#print axioms`, чтобы гарантировать отсутствие `sorryAx` и пользовательских аксиом.

### Почему это возможно именно для Rust

В C или Go два указателя могут указывать на одну и ту же область памяти (*aliasing*), поэтому доказательство приходится вести в тяжёлой логике разделения (Separation Logic). В безопасном Rust действует железный инвариант:

> **XOR-правило ссылок:** либо сколько угодно общих ссылок `&T`, либо ровно одна исключительная ссылка `&mut T`.

Благодаря этому Aeneas транслирует safe-Rust прямо в **обычные чистые функции Lean 4** — без кучи, без моделирования байтов памяти и без Separation Logic.

---

## Глава 3. Владение, заимствования и backward functions

Когда Rust-функция просто читает значения и возвращает результат (`ticket_in_stock`, `subscription_flags`), Aeneas переводит её в прямую чистую функцию.

Когда Rust-функция принимает `&mut T` (изменяет структуру по месту), Aeneas моделирует отсутствие aliasing с помощью **возвращаемого нового значения** (или *backward function* для более сложных вложенных заимствований):

```rust
pub fn bump_counter(counter: &mut u64) {
    *counter += 1;
}
```

В Lean 4 Aeneas превращает мутацию в возврат обновлённого состояния внутри монады `Result`:

```lean
def bump_counter (counter : Std.U64) : Result Std.U64 := do
  counter + 1#u64
```

Обратите внимание: операция `+` может завершиться ошибкой `Error.integerOverflow`, поэтому результат завёрнут в `Result`. Если мы докажем, что при предусловии `counter.val + 1 ≤ U64.max` функция возвращает `ok res` с `res.val = counter.val + 1`, это **одновременно** доказывает:
- отсутствие паники / переполнения во время выполнения;
- точную функциональную корректность результата.

Для функций, которые **возвращают** заимствованную ссылку `&'a mut T` (например, `get_mut_first(xs: &mut Vec<T>) -> &mut T`), Aeneas генерирует пару `(результат, backward_fn)`: вызывающий получает ссылку и обратную функцию, которая при завершении заимствования «вкладывает» изменённый элемент обратно в исходную коллекцию.

---

## Глава 4. Монада `Result`, машинные целые и отсутствие переполнений

В Aeneas стандартная библиотека `Aeneas.Std` моделирует поведение Rust с максимальной точностью:

| Тип Rust | Тип в Lean 4 (Aeneas) | Что хранит |
|---|---|---|
| `i64` | `Std.I64` | целое `.val : Int` и доказательство диапазона `I64.min ≤ val ≤ I64.max` |
| `i128` | `Std.I128` | целое `.val : Int` и доказательство диапазона `I128.min ≤ val ≤ I128.max` |
| `usize` | `Std.Usize` | платформенно-независимая граница (64-bit / 32-bit) |
| `Option<T>` | `Option T` | стандартный алгебраический тип Lean |
| `(A, B)` | `A × B` | кортеж |

Арифметическая операция `i + i1` в Aeneas имеет тип `Result Std.I128`:
- возвращает `Result.ok v`, если результат помещается в диапазон `Std.I128`;
- возвращает `Result.fail Error.integerOverflow`, если произошло переполнение.

Это принципиально лучше моделирования «идеальными» неограниченными числами `Int`: если вы забудете расширить `i64` до `i128`, **Aeneas-доказательство просто не сойдётся**, потому что вы не сможете доказать отсутствие ветки `Error.integerOverflow` для произвольных `sold, pending : Std.I64`!

---

## Глава 5. Разбор реальной верификации `availability.rs` в GANT Club

Чтобы не тянуть в Charon/Aeneas весь стек Axum + SQLx + Tokio, в проекте создан лёгкий обёрточный крейт без зависимостей:

- [formal/aeneas/rust/Cargo.toml](../../formal/aeneas/rust/Cargo.toml)
- [formal/aeneas/rust/src/lib.rs](../../formal/aeneas/rust/src/lib.rs):

```rust
#![forbid(unsafe_code)]

#[path = "../../../../backend/src/member/availability.rs"]
pub mod availability;
```

Никакого дублирования кода: директива `#[path = "..."]` ссылается **напрямую на production-файл** [availability.rs](../../backend/src/member/availability.rs).

### Шаг 1. Исходный Rust-код

```rust
pub fn ticket_in_stock(limit: Option<i64>, sold: i64, pending: i64) -> bool {
    if sold < 0 || pending < 0 {
        return false;
    }
    match limit {
        Some(n) => i128::from(sold) + i128::from(pending) < i128::from(n),
        None => true,
    }
}

pub fn subscription_flags(period_end: i64, now: i64) -> (bool, bool) {
    let remaining = i128::from(period_end) - i128::from(now);
    (remaining > 0, remaining <= 7 * 86_400)
}
```

### Шаг 2. Код, автоматически сгенерированный Aeneas

Извлечение выполняется двумя командами:

```bash
cd formal/aeneas/rust
charon cargo --preset=aeneas --dest-file ../gantclub_availability.llbc -- --manifest-path Cargo.toml
cd ../../..
aeneas -backend lean -dest formal/aeneas/lean/GantClubAeneas formal/aeneas/gantclub_availability.llbc
```

Результат ([GantclubAvailability.lean](../../formal/aeneas/lean/GantClubAeneas/GantclubAvailability.lean)):

```lean
def availability.ticket_in_stock
  (limit : Option Std.I64) (sold : Std.I64) (pending : Std.I64) :
  Result Bool
  := do
  if sold < 0#i64
  then ok false
  else
    if pending < 0#i64
    then ok false
    else
      match limit with
      | none => ok true
      | some n =>
        let i ← lift (core.convert.num.FromI128I64.from sold)
        let i1 ← lift (core.convert.num.FromI128I64.from pending)
        let i2 ← i + i1
        let i3 ← lift (core.convert.num.FromI128I64.from n)
        ok (i2 < i3)

def availability.subscription_flags
  (period_end : Std.I64) (now : Std.I64) : Result (Bool × Bool) := do
  let i ← lift (core.convert.num.FromI128I64.from period_end)
  let i1 ← lift (core.convert.num.FromI128I64.from now)
  let remaining ← i - i1
  let i2 ← 7#i128 * 86400#i128
  ok (remaining > 0#i128, remaining <= i2)
```

### Шаг 3. Как устроены доказательства в `Proofs.lean`

Файл [Proofs.lean](../../formal/aeneas/lean/GantClubAeneas/Proofs.lean) импортирует сгенерированный модуль `GantClubAeneas.GantclubAvailability` и доказывает **отсутствие ошибок и точную спецификацию** для **всех** возможных значений `i64` (включая `i64::MIN` и `i64::MAX`):

1. **`ticket_in_stock_spec`** — существует `b : Bool` такой, что `availability.ticket_in_stock limit sold pending = ok b` и:
   $$b = \text{true} \iff 0 \le \text{sold} \land 0 \le \text{pending} \land \begin{cases} \text{sold} + \text{pending} < n & \text{если } \text{limit} = \text{some } n \\ \top & \text{если } \text{limit} = \text{none} \end{cases}$$
2. **`subscription_flags_spec`** — существует пара `(active, renewable)` такая, что `availability.subscription_flags period_end now = ok (active, renewable)` и:
   - `active = true ↔ now.val < period_end.val`;
   - `renewable = true ↔ period_end.val ≤ now.val + 7 * 86400`.
3. **`expired_subscription_always_renewable`** — если `active = false`, то `renewable = true`.

Внутри доказательств используются спецификации Хоара `⦃ ... ⦄` и три главные тактики Aeneas/Lean:
- **`step` / `step*`** *(в старых версиях Aeneas называлась `progress`)* — разворачивает монадические шаги `let x ← e`, автоматически доказывая отсутствие переполнений и подставляя границы `Std.I128`;
- **`scalar_tac`** — линейная арифметика с автоматическим учётом инвариантов `Std.I64.min ≤ x.val ≤ Std.I64.max`;
- **`omega`** — решатель целочисленной арифметики Пресбургера из ядра Lean 4.

---

## Глава 6. Чистый Lean 4 vs Aeneas: обзор всех модулей `formal/specs/`

Aeneas идеально подходит для **чистых вычислительных функций на Rust**. Для высокоуровневых протоколов, фронтенд-логики на TypeScript и правил безопасности используется быстрый слой без зависимостей в [formal/specs/GantClub/](../../formal/specs/GantClub.lean) (компилируется за ~1 секунду без Mathlib):

| Модуль | Зеркало в проекте | Ключевые доказанные теоремы |
|---|---|---|
| [Availability.lean](../../formal/specs/GantClub/Availability.lean) | `availability.rs`, `access.rs` | `ticketInStock_iff`, `subscriptionFlags_active_iff`, `subscriptionFlags_renewable_iff`, `extendPeriod_strictly_extends` |
| [Schedule.lean](../../formal/specs/GantClub/Schedule.lean) | `src/lib/events.ts`, `calendar.ts` | `partitionSchedule_length`, `partitionSchedule_mem_iff`, `partitionSchedule_disjoint`, `completed_is_absorbing` |
| [TallinnDst.lean](../../formal/specs/GantClub/TallinnDst.lean) | `src/lib/events.ts` (`Europe/Tallinn` DST) | `lastSundayDay_bounds`, `lastSundayDay_is_sunday`, `tallinn_roundtrip_winter`, `tallinn_roundtrip_summer`, `spring_forward_gap_unmapped` |
| [AuthRbac.lean](../../formal/specs/GantClub/AuthRbac.lean) | `member/http.rs`, `store.rs` | `env_admin_always_admin`, `non_admin_cannot_change_role`, `admin_cannot_self_demote`, `oauth_flow_single_use`, `if_match_no_lost_update` |
| [Security.lean](../../formal/specs/GantClub/Security.lean) | `ollama.rs`/`ollama.ts`, `site.ts` | `loopback_implies_http_and_local_host`, `loopback_rejects_https`, `escapeJsonLdChars_no_lt` |
| [SessionsAndPaths.lean](../../formal/specs/GantClub/SessionsAndPaths.lean) | `admin_http.rs`, `auth.rs`, `email.rs` | `validPreviewName_no_slash`, `validPreviewName_no_backslash`, `validPreviewName_no_dotdot`, `session_expired_rejected`, `otp_cap_enforced` |
| [CatalogAndFeeds.lean](../../formal/specs/GantClub/CatalogAndFeeds.lean) | `site-texts.ts`, `calendar.ts`, `sitemap.ts`, `ollama.ts` | `resolveSiteText_nonempty`, `reset_restores_default`, `escapeIcsChars_no_raw_newline`, `publishedFeed_excludes_drafts`, `localOllamaFilter_excludes_remote_and_cloud` |

---

## Глава 7. Установка инструментов, локальный запуск и CI

### 1. Установка Lean 4 (`elan`)

```bash
curl https://elan.lean-lang.org/elan-init.sh -sSf | sh -s -- -y --default-toolchain stable
export PATH="$HOME/.elan/bin:$PATH"
```

### 2. Проверка быстрого слоя Lean 4 (без внешних пакетов)

```bash
npm run test:lean
```

Скрипт [check-lean.sh](../../scripts/check-lean.sh) проверяет отсутствие `sorry` и пользовательских `axiom`, затем запускает `lake build` в `formal/specs/`.

### 3. Установка Charon + Aeneas и прямая проверка Rust-кода

```bash
# 1. Скачайте релизный архив Aeneas (содержит совпадающую версию Charon и rust-toolchain)
#    https://github.com/AeneasVerif/aeneas/releases
# 2. Установите указанный в архиве nightly rustc с компонентами rustc-dev и llvm-tools:
rustup toolchain install nightly-2026-11-25 --profile minimal --component rustc-dev,llvm-tools

# 3. Запустите полную проверку (re-extract + diff с сохранённым Lean + lake build):
npm run test:aeneas
```

Скрипт [check-aeneas.sh](../../scripts/check-aeneas.sh):
1. Проверяет отсутствие `sorry` и пользовательских `axiom` в `formal/aeneas/lean/`.
2. Если в `PATH` есть `charon` и `aeneas`, заново извлекает [availability.rs](../../backend/src/member/availability.rs) во временную директорию и сверяет `diff -u` с закоммиченным [GantclubAvailability.lean](../../formal/aeneas/lean/GantClubAeneas/GantclubAvailability.lean) — исключая рассинхрон между Rust и доказательствами.
3. Запускает `lake build` в `formal/aeneas/lean/`.

### 4. Проверка в CI

В [.github/workflows/ci.yml](../../.github/workflows/ci.yml) настроен job `lean` с кэшированием `~/.elan` и `formal/specs/.lake`, запускающий `bash scripts/check-lean.sh` на каждом push и pull request.

---

## Глава 8. Паттерн Functional Core / Imperative Shell для Axum и SQLx

Реальный веб-бэкенд содержит асинхронные роутеры (`axum`), SQL-запросы (`sqlx`), TLS и криптографию (`scrypt`, `lettre`). Пытаться извлечь их целиком в Aeneas бессмысленно — вместо этого работает паттерн **Functional Core / Imperative Shell**:

```mermaid
flowchart TB
    SHELL["Imperative Shell (Axum, SQLx, SMTP, HTTP)\nпроверяется integration/BDD/E2E тестами"]
    CORE["Functional Core (pure safe Rust, no_std-friendly)\navailability.rs, расчёт периодов, валидация имён, DST"]
    PROOFS["Aeneas → Lean 4\nмашинное доказательство отсутствия переполнений и багов"]

    SHELL --> CORE
    CORE --> PROOFS
```

Хорошие кандидаты для переноса в *Functional Core* под Aeneas в `gantclub.ee`:
- `availability.rs` (уже верифицирован напрямую через Aeneas!);
- чистые функции расчёта наложения дат подписки (вынесение из `access.rs` / `fienta.rs` без `SystemTime` и HTTP);
- валидатор имён файлов `is_valid_preview_name(&str) -> bool` из `admin_http.rs`;
- нормализатор и компаратор сортировки моделей из `ollama.rs`.

Плохие кандидаты для Aeneas:
- `tokio`/`axum` обработчики, `sqlx` пулы, `reqwest` HTTP-клиенты, шаблоны Svelte и Canvas-анимации.

---

## Глава 9. Типичные ошибки и их диагностика

| Симптом | Причина | Решение |
|---|---|---|
| `charon` падает с ошибкой версии `rustc` | `charon-driver` слинкован с конкретным nightly `rustc-dev` | Используйте `rust-toolchain` из релизного архива Aeneas и `RUSTUP_TOOLCHAIN=...` |
| `aeneas` ругается на формат `.llbc` | Несовпадающие версии `charon` и `aeneas` | Всегда используйте `charon` и `aeneas` из одного релиза (или `charon-pin`) |
| `progress` не закрывает шаг `i + i1` | Тип результата `Std.I64`, возможно переполнение | Расширьте арифметику до `i128` в Rust или добавьте предусловие на входные значения |
| `#print axioms` показывает `sorryAx` | Осталась заглушка `sorry` или недоказанный ветвящийся случай | Запрещено скриптами `check-lean.sh` и `check-aeneas.sh`; закройте все ветки доказательства |
| `lake build` пытается собрать Mathlib с нуля | Не подтянут кэш prebuilt `.olean` | Выполните `lake exe cache get` внутри `formal/aeneas/lean/` |

---

## Глава 10. Чеклист внедрения Aeneas в реальный Rust-проект

- [ ] Включить `#![forbid(unsafe_code)]` в верифицируемом модуле.
- [ ] Выделить чистые функции (без `async`, `SystemTime::now()`, файловой системы и сети) в *Functional Core*.
- [ ] Подключить обёрточный крейт через `#[path = "..."]`, чтобы не копировать исходный Rust-код.
- [ ] Зафиксировать версии `lean-toolchain` и коммит `aeneas` (с его `charon-pin`).
- [ ] Автоматически сверять `diff` сгенерированного Lean-файла в `scripts/check-aeneas.sh`.
- [ ] Запретить `sorry` и пользовательские `axiom` в CI и проверять `#print axioms` ключевых теорем.
- [ ] Сочетать Aeneas с обычными тестами, BDD (100% покрытие), Fuzzing/Clippy и сканерами безопасности.

---

### Связанные материалы репозитория

- [Учебник по всем технологиям gantclub.ee](gantclub-technologies-textbook.md) (включая главу про Rattle + AnTT)
- [Подробное руководство по безопасности](security.md)
- [Энциклопедия веб-атак](web-attacks.md)
- [Спецификации и доказательства в чистом Lean 4](../../formal/specs/GantClub.lean)
- [Прямая верификация Rust-кода через Aeneas](../../formal/aeneas/lean/GantClubAeneas.lean)
