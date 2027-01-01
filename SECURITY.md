# Security Policy

**English** | [Security Handbook](docs/security.md) | [Руководство по безопасности (RU)](docs/ru/security.md) | [Turvajuhend (ET)](docs/et/security.md)

## Supported Versions

Security fixes, dependency updates, and hardening improvements apply to the latest state of the `main` branch and the live deployment at `https://gantclub.ee`.

| Target | Supported | Notes |
| --- | --- | --- |
| `main` branch | Yes | Continuously audited on every push, PR, and weekly schedule |
| `https://gantclub.ee` | Yes | Static SvelteKit release + isolated Rust backend (`gantclub-backend`) |
| Historical commits / stale branches | No | Upgrade to `main` before reporting |

## Reporting a Vulnerability

Do **not** open a public GitHub issue, pull request, or discussion for suspected security vulnerabilities or leaked secrets.

1. Use **GitHub Private Vulnerability Reporting** (`Security` -> `Advisories` -> `New draft security advisory`) on `stden/gantclub`.
2. Include enough detail to reproduce safely:
   - Affected URL, endpoint, file path, or workflow job.
   - Step-by-step reproduction or minimal proof-of-concept request without destructive impact or accessing third-party member data.
   - Expected vs actual behavior and your assessment of severity/impact.
   - Suggested remediation if you have one.

### Response & Disclosure Expectations

- **Initial acknowledgment**: within **48 hours** of private submission.
- **Triage & severity assessment**: within **5 business days**.
- **Coordinated disclosure**: please give maintainers a reasonable remediation window before any public writeup or advisory publication.
- **Safe harbor**: good-faith testing against your own test account or non-destructive inspection (`GET`/`HEAD`/reading public headers) without automated volumetric fuzzing, brute-forcing, credential stuffing, or exfiltrating member records is welcome under coordinated disclosure.
- **Out of scope**:
  - Social engineering, phishing against club organizers, or physical attacks.
  - Denial-of-Service floods against production availability.
  - Findings solely in third-party hosted platforms (Fienta, Google OAuth, Facebook OAuth, Telegram OAuth) without a vulnerability in `stden/gantclub` itself.
  - Reports about `X-XSS-Protection: 0` (intentionally disabled per modern OWASP/MDN guidance in favor of strict CSP + Trusted Types).
  - Transitive `unmaintained` upstream RustSec notices (`chrono` / `chrono-tz` pulled by `sqlx`) tracked in [backend/deny.toml](backend/deny.toml) when no exploitable CVE exists.

## Architecture & Security Documentation

- [Security Guide (English)](docs/security.md) · [Web Attacks Encyclopedia (English)](docs/web-attacks.md)
- [Подробное руководство по безопасности (Русский)](docs/ru/security.md) · [Энциклопедия всех видов веб-атак (Русский)](docs/ru/web-attacks.md)
- [Üksikasjalik turvajuhend (Eesti)](docs/et/security.md) · [Kõigi veebirünnakute entsüklopeedia (Eesti)](docs/et/web-attacks.md)
