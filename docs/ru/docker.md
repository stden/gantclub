[English README](../../README.md) | [Русский README](../../README.ru.md) | [Архитектура](architecture.md) | [Развёртывание](deployment.md) | [Технологии gantclub.ee](gantclub-technologies-textbook.md) | [Локальная LLM и MCP](local-llm-ollama-and-mcp.md) | [Сравнение LLM-провайдеров](llm-providers-guide.md) | **Docker и Docker Compose**

# Docker и Docker Compose для веб-проектов на стеке `gantclub.ee`

> Практическое руководство по контейнеризации связки **Caddy + SvelteKit SSG + Rust (`gantclub-backend`) + PostgreSQL 18 + опциональная локальная LLM (Ollama)** без жёстко зашитых внутренних портов, с multi-stage сборками, hardening и безопасным хранением секретов.

---

## Содержание

1. [Docker Compose или `systemd` на VPS: что выбрать](#1-docker-compose-или-systemd-на-vps-что-выбрать)
2. [Почему конкретные внутренние порты не важны](#2-почему-конкретные-внутренние-порты-не-важны)
3. [Multi-stage `Dockerfile` для Rust (`gantclub-backend`)](#3-multi-stage-dockerfile-для-rust-gantclub-backend)
4. [Multi-stage `Dockerfile` для SvelteKit SSG + Caddy](#4-multi-stage-dockerfile-для-sveltekit-ssg--caddy)
5. [Полный `compose.yaml` (сеть, healthchecks, профиль AI, hardening)](#5-полный-composeyaml-сеть-healthchecks-профиль-ai-hardening)
6. [`.dockerignore` и работа с секретами](#6-dockerignore-и-работа-с-секретами)
7. [Локальная LLM в Docker: RAM, `num_ctx` и GPU passthrough](#7-локальная-llm-в-docker-ram-num_ctx-и-gpu-passthrough)
8. [Эксплуатация, логи, обновления и резервное копирование PostgreSQL](#8-эксплуатация-логи-обновления-и-резервное-копирование-postgresql)

---

## 1. Docker Compose или `systemd` на VPS: что выбрать

| Критерий | `systemd` + бинарник (текущий прод `gantclub.ee`) | Docker Compose |
| :--- | :--- | :--- |
| Накладные расходы CPU/RAM | Минимальные | Небольшой слой контейнеризации |
| Повторяемость окружения (dev / stage / prod) | Зависит от пакетов хоста | Высокая — одинаковый образ везде |
| Изоляция ФС, сети и прав | Через директивы `systemd` (`ProtectSystem=strict`, `NoNewPrivileges`) | Через namespaces, cgroups, `read_only`, `cap_drop`, внутренние сети |
| Удобство запуска PostgreSQL + Ollama рядом | Нужно ставить и обновлять пакеты вручную | Одна команда `docker compose --profile ai up -d` |
| Откат релиза | Атомарная смена симлинка `releases/` | Переключение тега образа |

Если проект работает на одном сервере и вы любите простоту — `systemd` + атомарная сборка отлично справляются. Если же вам нужна полная воспроизводимость между ноутбуком разработчика, CI и несколькими серверами (или нужно легко включать/выключать Ollama), **Docker Compose** — лучший выбор.

---

## 2. Почему конкретные внутренние порты не важны

В Docker контейнеры общаются по **внутренней DNS-сети** и обращаются друг к другу **по имени сервиса**, а не по магическим числам:
- В `compose.yaml` прокси Caddy обращается к приложению по переменной окружения `${APP_UPSTREAM}` (например, `http://backend:${APP_PORT}`).
- Бэкенд подключается к базе по `DATABASE_URL` (`postgresql://<USER>:<PASSWORD>@db/<DB_NAME>`), используя имя сервиса `db`.
- Бэкенд обращается к локальной LLM по `OLLAMA_URL` (`http://ollama:<OLLAMA_PORT>`).
- Наружу в интернет открыты **только** стандартные порты HTTPS/HTTP на контейнере `caddy`. **Ни PostgreSQL, ни backend, ни Ollama не публикуются через `ports:` на хост.**

Такой подход полностью исключает конфликты портов на хосте и позволяет менять привязку одной строкой в `.env`.

---

## 3. Multi-stage `Dockerfile` для Rust (`gantclub-backend`)

Идея multi-stage сборки: компилятор Rust и исходники остаются в первом слое (`builder`), а в финальный образ попадает **только** скомпилированный релизный бинарник без shell, без `curl` и без прав `root`:

```dockerfile
# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /app

COPY backend/Cargo.toml backend/Cargo.lock ./backend/
COPY backend/src ./backend/src
COPY backend/benches ./backend/benches

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/backend/target \
    cargo build --locked --release --manifest-path backend/Cargo.toml && \
    cp backend/target/release/gantclub-backend /usr/local/bin/gantclub-backend

FROM gcr.io/distroless/cc-debian12:nonroot AS runtime
COPY --from=builder /usr/local/bin/gantclub-backend /usr/local/bin/gantclub-backend
COPY server/public /app/server/public

WORKDIR /app
USER nonroot:nonroot
ENTRYPOINT ["/usr/local/bin/gantclub-backend"]
```

Преимущества:
- Образ занимает десятки мегабайт вместо гигабайтов.
- Внутри нет оболочки `/bin/sh` и пакетного менеджера — сложнее развить атаку (post-exploitation).
- Зависимости кэшируются через BuildKit `--mount=type=cache`, ускоряя повторные сборки.

---

## 4. Multi-stage `Dockerfile` для SvelteKit SSG + Caddy

Принцип «ноль Node.js в продакшене» сохраняется и в Docker: Node.js используется **только** в стадии `build`, а финальный образ строится на `caddy:2-alpine`:

```dockerfile
# syntax=docker/dockerfile:1

FROM node:24-slim AS build
WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci

COPY . .
ENV INDEXNOW_DISABLE=1
RUN npm run build

FROM caddy:2-alpine AS runtime
COPY --from=build /app/build /srv/site
COPY Caddyfile /etc/caddy/Caddyfile
```

В итоговом образе нет ни `node`, ни `node_modules`, ни исходников — только статические файлы и быстрый веб-сервер Caddy.

---

## 5. Полный `compose.yaml` (сеть, healthchecks, профиль AI, hardening)

```yaml
services:
  caddy:
    build:
      context: .
      dockerfile: Dockerfile.web
    restart: unless-stopped
    env_file:
      - .env.compose
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp" # HTTP/3 (QUIC)
    volumes:
      - caddy_data:/data
      - caddy_config:/config
    networks:
      - frontend
      - backend_net
    depends_on:
      backend:
        condition: service_started
    security_opt:
      - no-new-privileges:true
    cap_drop:
      - ALL
    cap_add:
      - NET_BIND_SERVICE

  backend:
    build:
      context: .
      dockerfile: Dockerfile.backend
    restart: unless-stopped
    env_file:
      - .env.admin
      - .env.members
    read_only: true
    tmpfs:
      - /tmp
    security_opt:
      - no-new-privileges:true
    cap_drop:
      - ALL
    depends_on:
      db:
        condition: service_healthy
    networks:
      - backend_net
      - internal_data
    mem_limit: 512m
    cpus: 1.0

  db:
    image: postgres:18-alpine
    restart: unless-stopped
    env_file:
      - .env.db
    volumes:
      - pgdata:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U $${POSTGRES_USER} -d $${POSTGRES_DB}"]
      interval: 5s
      timeout: 5s
      retries: 10
    networks:
      - internal_data
    security_opt:
      - no-new-privileges:true
    mem_limit: 1g

  # Опциональный сервис локальной LLM: запускается только с --profile ai
  ollama:
    image: ollama/ollama:latest
    profiles: ["ai"]
    restart: unless-stopped
    volumes:
      - ollama_models:/root/.ollama
    environment:
      - OLLAMA_NUM_PARALLEL=1
      - OLLAMA_MAX_LOADED_MODELS=1
    networks:
      - internal_data
    security_opt:
      - no-new-privileges:true
    mem_limit: 6g

networks:
  frontend: {}
  backend_net:
    internal: true
  internal_data:
    internal: true

volumes:
  caddy_data:
  caddy_config:
  pgdata:
  ollama_models:
```

Что важно в этом `compose.yaml`:
- Сети `backend_net` и `internal_data` помечены `internal: true` — у контейнеров внутри них нет прямого доступа в интернет, а из интернета к ним невозможно подключиться напрямую. *(Если бэкенду нужно ходить во внешние API Fienta/Google OAuth/OpenAI/Anthropic/Gemini, выделите для него отдельную сеть `egress` без `internal: true`, оставив `db` и `ollama` строго в `internal_data`!)*
- `read_only: true`, `cap_drop: [ALL]`, `no-new-privileges:true` резко ограничивают последствия любой возможной уязвимости.
- `mem_limit` на `ollama` защищает PostgreSQL от OOM Killer при пиковой нагрузке на локальную модель.

---

## 6. `.dockerignore` и работа с секретами

Создайте `.dockerignore`, чтобы секреты, кэши и артефакты Git никогда не попадали в контекст сборки Docker:

```text
.git
.env*
AGENTS.md
node_modules
backend/target
build
releases
coverage
.data-backups
bin
```

Правила работы с секретами:
- **Никогда** не передавайте API-ключи, пароли БД или `client_secret` через `ENV` или `ARG` в `Dockerfile` — они навсегда остаются в метаданных и слоях образа (`docker history`).
- Используйте внешние `.env`-файлы с правами `chmod 600` (вне Git) или **Docker Secrets** (`secrets:` с монтированием в `/run/secrets/...`).
- Регулярно сканируйте образы на уязвимости (например, `trivy image ...` или `docker scout`).

---

## 7. Локальная LLM в Docker: RAM, `num_ctx` и GPU passthrough

- **Только CPU:** задавайте `mem_limit`, `OLLAMA_NUM_PARALLEL=1` и ограничивайте `num_ctx` (например, `4096`) в каждом запросе к `/api/chat`.
- **С видеокартой NVIDIA (NVIDIA Container Toolkit):** добавьте в сервис `ollama`:
  ```yaml
  deploy:
    resources:
      reservations:
        devices:
          - driver: nvidia
            count: all
            capabilities: [gpu]
  ```
- **Скачивание модели один раз в именованный том `ollama_models`:**
  ```bash
  docker compose --profile ai up -d ollama
  docker compose exec ollama ollama pull qwen2.5:7b
  ```
  При пересоздании контейнера веса сохраняются в volume `ollama_models` и не скачиваются заново.

---

## 8. Эксплуатация, логи, обновления и резервное копирование PostgreSQL

```bash
# Сборка и запуск без локальной LLM
docker compose up -d --build

# Сборка и запуск с локальной Ollama
docker compose --profile ai up -d --build

# Проверка статуса и healthchecks
docker compose ps

# Структурированные логи конкретного сервиса
docker compose logs -f --tail=100 backend

# Логический бэкап PostgreSQL из контейнера
docker compose exec -T db sh -c 'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc' > backup.dump

# Проверка восстановления (обязательно на отдельной тестовой БД!)
docker compose exec -T db sh -c 'pg_restore -U "$POSTGRES_USER" -d postgres --create --clean --if-exists' < backup.dump
```

---

*Связанная документация в репозитории:*
- [Развёртывание на сервере (systemd + Caddy)](deployment.md)
- [Локальные LLM, OpenAI Platform, Anthropic и Google Gemini](llm-providers-guide.md)
- [Как работают Ollama, парсер анонсов и правила стиля через MCP](local-llm-ollama-and-mcp.md)
- [Учебник по всем технологиям gantclub.ee](gantclub-technologies-textbook.md)
