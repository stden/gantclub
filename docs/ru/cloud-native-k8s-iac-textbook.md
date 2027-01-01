# Учебник: Cloud-Native, Kubernetes, OpenTofu, GitOps и Edge Computing

> Полное иллюстрированное руководство по современной платформенной инженерии: как надёжно и воспроизводимо поставлять сервисы от Git-коммита до глобального Edge и отказоустойчивого Kubernetes-кластера.

![Cloud-Native, Kubernetes, OpenTofu и GitOps архитектура](../images/cloud-native-k8s-gitops-ru.svg)

## Содержание

1. [Контейнеризация и безопасные OCI-образы](#1-контейнеризация-и-безопасные-oci-образы)
2. [Архитектура Kubernetes без мифов](#2-архитектура-kubernetes-без-мифов)
3. [Infrastructure as Code: Terraform / OpenTofu](#3-infrastructure-as-code-terraform--opentofu)
4. [GitOps (Argo CD / Flux) и Progressive Delivery](#4-gitops-argo-cd--flux-и-progressive-delivery)
5. [Безопасность кластера, секреты и NetworkPolicy](#5-безопасность-кластера-секреты-и-networkpolicy)
6. [Edge Workers, WebAssembly и FinOps](#6-edge-workers-webassembly-и-finops)
7. [Антипаттерны, production-чек-лист и практика](#7-антипаттерны-production-чек-лист-и-практика)

---

## 1. Контейнеризация и безопасные OCI-образы

Docker-образ — это лишь частный случай стандарта **OCI (Open Container Initiative)**. Хороший production-образ должен быть:

- **минимальным** (multi-stage build, `distroless` или `scratch` для Rust/Go-бинарников);
- **непривилегированным** (non-root UID, `readOnlyRootFilesystem: true`);
- **проверяемым** (SBOM через Syft, скан CVE через Trivy, подпись через Cosign);
- **воспроизводимым** (фиксация digest `@sha256:...`, а не плавающего `:latest`).

```dockerfile
FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --locked --release

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /app/target/release/service /usr/local/bin/service
USER 65532:65532
ENTRYPOINT ["/usr/local/bin/service"]
```

---

## 2. Архитектура Kubernetes без мифов

Kubernetes — это **декларативный цикл согласования (reconciliation loop)**: вы описываете желаемое состояние (`spec`), контроллеры непрерывно приводят к нему фактическое (`status`).

| Объект K8s | Назначение | Ключевые настройки в prod |
|---|---|---|
| `Deployment` | Stateless API и воркеры | `replicas >= 2`, `readinessProbe`, `PodDisruptionBudget` |
| `StatefulSet` | Базы, очереди, брокеры | Стабильные имена, `PersistentVolumeClaim`, topology spread |
| `Gateway` / `HTTPRoute` | Современная замена Ingress | TLS, weight-маршрутизация (Canary), таймауты |
| `HPA` / `KEDA` | Автомасштабирование | По CPU/RAM, очереди (Kafka lag), RPS |
| `NetworkPolicy` | L3/L4-файрвол внутри кластера | Default-deny + явный allowlist сервисов |

### Пример безопасного `Deployment`

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: api-service
spec:
  replicas: 3
  selector:
    matchLabels:
      app: api-service
  template:
    metadata:
      labels:
        app: api-service
    spec:
      automountServiceAccountToken: false
      securityContext:
        runAsNonRoot: true
        runAsUser: 65532
        seccompProfile:
          type: RuntimeDefault
      containers:
        - name: api
          image: ghcr.io/example/api-service@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
          securityContext:
            allowPrivilegeEscalation: false
            readOnlyRootFilesystem: true
            capabilities:
              drop: ["ALL"]
          resources:
            requests:
              cpu: "100m"
              memory: "128Mi"
            limits:
              memory: "256Mi"
          readinessProbe:
            httpGet:
              path: /health/ready
              port: http
            periodSeconds: 5
          livenessProbe:
            httpGet:
              path: /health/live
              port: http
            periodSeconds: 15
```

> **Правило ресурсов**: всегда задавайте `requests` (влияет на планирование и HPA) и `limits.memory` (защищает ноду от OOM), а `limits.cpu` ставьте осторожно, чтобы не вызывать лишний CFS throttling и скачки p99.

---

## 3. Infrastructure as Code: Terraform / OpenTofu

Ручные клики в консоли облака невоспроизводимы и ломают аудит. **Terraform** и его открытый форк **OpenTofu** описывают облачную сеть, базы данных, IAM и кластеры как версионируемый код.

- **Remote State + State Locking**: храните state в S3/GCS с шифрованием и блокировкой (никогда в Git!).
- **Разделение контуров**: отдельные директории/workspaces для `dev`, `staging`, `prod` — радиус поражения ошибки остаётся минимальным.
- **Drift Detection**: регулярный `tofu plan` в CI ловит ручные изменения в облаке.

```hcl
terraform {
  required_version = ">= 1.8"
  backend "s3" {
    bucket  = "platform-tfstate-prod"
    key     = "network/terraform.tfstate"
    region  = "eu-north-1"
    encrypt = true
  }
}

resource "aws_vpc" "main" {
  cidr_block           = "10.20.0.0/16"
  enable_dns_hostnames = true
  tags = {
    Environment = "prod"
    ManagedBy   = "opentofu"
  }
}
```

---

## 4. GitOps (Argo CD / Flux) и Progressive Delivery

В модели **GitOps** кластер сам «тянет» (pull) изменения из Git, а не принимает небезопасные `kubectl apply` с ноутбука или CI-раннера.

```mermaid
flowchart LR
    DEV["PR в Git"] --> CI["CI: Test + Build + Sign"]
    CI --> REG["OCI Registry"]
    CI --> GIT["GitOps repo (manifest bump)"]
    GIT --> ARGO["Argo CD / Flux"]
    ARGO --> K8S["Kubernetes (Canary 5% → 25% → 100%)"]
```

### Стратегии выкатки

| Стратегия | Как работает | Когда выбирать |
|---|---|---|
| RollingUpdate | Постепенная замена подов | Обычные stateless-релизы |
| Blue-Green | Два окружения, мгновенное переключение маршрута | Нужен моментальный откат |
| **Canary** | 5% → 25% → 100% трафика с автооткатом по 5xx/p99 | Критичные публичные API |

---

## 5. Безопасность кластера, секреты и NetworkPolicy

- **Секреты**: храните в Vault / cloud KMS и синхронизируйте в K8s через `External Secrets Operator` (в Git — только ссылки, никогда открытые пароли).
- **Pod Security Standards**: включайте профиль `restricted` на уровне namespace.
- **Zero-trust сеть**: `default-deny-all` NetworkPolicy и явное разрешение только нужных маршрутов (например, `frontend -> api`, `api -> postgres`).
- **Egress-фильтрация**: закрывайте произвольный исходящий интернет из подов (защита от SSRF и эксфильтрации).

---

## 6. Edge Workers, WebAssembly и FinOps

Не всякой задаче нужен Kubernetes! В 2026–2027 годах активно растёт гибридная модель:

- **Статический фронтенд + CDN (HTTP/3, Brotli)** — как на [gantclub.ee](architecture.md): нулевая нагрузка на origin и мгновенный TTFB.
- **Edge Workers / WASM (WebAssembly)** — проверки токенов, A/B-тесты, редиректы и лёгкая логика ближе к пользователю с практически нулевым cold start.
- **FinOps**: тегирование всех ресурсов по сервису/окружению, правайзинг `requests` по реальному p95 (VPA), spot-ноды для stateless-воркеров, автоматическое выключение `staging` ночью.

---

## 7. Антипаттерны, production-чек-лист и практика

### Антипаттерны

- Тег `:latest` в prod-манифестах — невозможность откатиться и недетерминированный запуск.
- Запуск контейнера от `root` и без `readOnlyRootFilesystem`.
- Отсутствие `readinessProbe` (трафик уходит в ещё не прогретый сервис).
- Перенос простого монолита в Kubernetes из-за моды — рост сложности без окупаемости.

### Production-чек-лист

- [ ] Multi-stage non-root OCI-образы с digest `@sha256:...`, SBOM и сканом CVE.
- [ ] `Deployment` с `requests`/`limits.memory`, probes, PDB и `topologySpreadConstraints`.
- [ ] Вся инфраструктура в OpenTofu / Terraform с remote state и lock.
- [ ] GitOps-доставка (Argo CD / Flux) с drift detection.
- [ ] Default-deny `NetworkPolicy`, External Secrets и `Pod Security: restricted`.
- [ ] Бюджеты и дашборды FinOps (стоимость на 1M запросов / tenant).

### Практические задания

1. Перепишите любой Dockerfile на multi-stage `distroless:nonroot` и сравните размер образа и число CVE до/после.
2. Напишите манифест `default-deny` `NetworkPolicy` и разрешите доступ только от `ingress-gateway` к `api` и от `api` к `postgres`.
3. Настройте `tofu plan` в CI для отдельного `staging`-окружения без автоматического `apply`.
