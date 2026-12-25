#!/usr/bin/env bash
set -euo pipefail

STRICT=0
HEADERS_URL="${SECURITY_CHECK_URL:-}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --strict)
      STRICT=1
      shift
      ;;
    --headers)
      if [[ $# -lt 2 || -z ${2:-} ]]; then
        echo "Missing URL argument for --headers" >&2
        exit 2
      fi
      HEADERS_URL="$2"
      shift 2
      ;;
    *)
      echo "Unknown option: $1" >&2
      echo "Usage: $0 [--strict] [--headers <https-url>]" >&2
      exit 2
      ;;
  esac
done

ROOT_DIR=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT_DIR"

PASSED=0
FAILED=0
SKIPPED=0

run_cmd() {
  local label="$1"
  shift
  echo "=== [SECURITY] ${label} ==="
  if "$@"; then
    PASSED=$((PASSED + 1))
    echo "[PASS] ${label}"
  else
    FAILED=$((FAILED + 1))
    echo "[FAIL] ${label}" >&2
  fi
}

run_if_available() {
  local bin="$1"
  local label="$2"
  shift 2
  if command -v "$bin" >/dev/null 2>&1; then
    run_cmd "$label" "$@"
  elif [[ "$STRICT" -eq 1 ]]; then
    FAILED=$((FAILED + 1))
    echo "[FAIL] ${label}: required tool '$bin' not installed (--strict)" >&2
  else
    SKIPPED=$((SKIPPED + 1))
    echo "[SKIP] ${label}: tool '$bin' not found"
  fi
}

if [[ -d build ]]; then
  run_cmd "Static repository + build security scan" node scripts/check-security.mjs --root . --build build
else
  run_cmd "Static repository security scan" node scripts/check-security.mjs --root .
fi

run_cmd "ESLint security rules" npm run lint
run_cmd "npm dependency vulnerability audit" npm audit --audit-level=moderate

run_if_available cargo "Rust Clippy (-D warnings)" \
  cargo clippy --locked --manifest-path backend/Cargo.toml --all-targets -- -D warnings
run_if_available cargo-audit "RustSec cargo-audit" \
  cargo audit --file backend/Cargo.lock
run_if_available cargo-deny "Rust dependency/license/ban/source policy (cargo-deny)" \
  cargo deny --manifest-path backend/Cargo.toml check

if command -v gitleaks >/dev/null 2>&1; then
  run_cmd "Gitleaks Git history secret scan" \
    gitleaks git --config .gitleaks.toml --redact --no-banner
  run_cmd "Gitleaks workspace secret scan" \
    gitleaks dir --config .gitleaks.toml --redact --no-banner .
elif [[ "$STRICT" -eq 1 ]]; then
  FAILED=$((FAILED + 1))
  echo "[FAIL] Gitleaks: required tool 'gitleaks' not installed (--strict)" >&2
else
  SKIPPED=$((SKIPPED + 1))
  echo "[SKIP] Gitleaks secret scan: tool 'gitleaks' not found"
fi

run_if_available ruff "Python SAST (Ruff S/B/I)" ruff check tests/e2e
run_if_available bandit "Python SAST (Bandit)" bandit -c .bandit.yaml -q -r tests/e2e
run_if_available shellcheck "Shell script lint (ShellCheck)" shellcheck scripts/*.sh
run_if_available actionlint "GitHub Actions lint (actionlint)" actionlint
run_if_available yamllint "Workflow YAML lint (yamllint)" yamllint --strict .github

if [[ -n "$HEADERS_URL" ]]; then
  run_cmd "Live HTTP security headers (${HEADERS_URL})" \
    node scripts/check-security.mjs --headers "$HEADERS_URL"
fi

echo
echo "Security summary: ${PASSED} passed, ${FAILED} failed, ${SKIPPED} skipped"
[[ "$FAILED" -eq 0 ]]
