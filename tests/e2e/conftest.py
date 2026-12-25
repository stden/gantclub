import json
import os
import re
import secrets
import shutil
import subprocess  # nosec B404
import tempfile
from pathlib import Path

import pytest
from playwright.sync_api import sync_playwright

REPO_ROOT = Path(__file__).resolve().parents[2]
NODE_BIN = shutil.which("node") or "/usr/local/bin/node"


def _resolve_rust_binary() -> Path:
    candidates = [
        REPO_ROOT / "backend" / "target" / "release" / "gantclub-backend",
        REPO_ROOT / "backend" / "target" / "debug" / "gantclub-backend",
    ]
    cargo_target_dir = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if cargo_target_dir:
        target_root = Path(cargo_target_dir)
        candidates = [
            target_root / "release" / "gantclub-backend",
            target_root / "debug" / "gantclub-backend",
            *candidates,
        ]
    for path in candidates:
        if path.is_file() and os.access(path, os.X_OK):
            return path
    cargo_bin = shutil.which("cargo") or "cargo"
    subprocess.run(  # noqa: S603  # nosec B603
        [cargo_bin, "build", "--manifest-path", str(REPO_ROOT / "backend" / "Cargo.toml"), "--release"],
        cwd=REPO_ROOT,
        check=True,
    )
    for path in candidates:
        if path.is_file() and os.access(path, os.X_OK):
            return path
    raise RuntimeError("Could not locate compiled gantclub-backend binary")


def _create_isolated_pg_schema() -> tuple[str, str, str]:
    schema = f"e2e_{secrets.token_hex(6)}"
    db_url = (REPO_ROOT / "server" / "db.ts").as_uri()
    seed_path = str(REPO_ROOT / "db" / "seed.json")
    script = (
        f"import {{ openDatabase, resolveDatabaseUrl, seedDatabaseFromFile }} from {json.dumps(db_url)};"
        f"const raw = process.env.TEST_DATABASE_URL?.trim() || process.env.DATABASE_URL?.trim() || "
        f"resolveDatabaseUrl({json.dumps(str(REPO_ROOT))}).replace(/\\/gantclub(\\?.*)?$/, '/gantclub_test$1');"
        f"const admin = openDatabase(raw);"
        f"await admin.query('CREATE SCHEMA {schema}');"
        f"await admin.close();"
        f"const db = openDatabase(raw, {json.dumps(schema)});"
        f"await seedDatabaseFromFile(db, {json.dumps(seed_path)});"
        f"await db.close();"
        f"const u = new URL(raw);"
        f"u.searchParams.set('options', '-c search_path={schema},public');"
        f"console.log(JSON.stringify({{ baseUrl: raw, schemaUrl: u.toString() }}));"
    )
    out = subprocess.check_output(  # noqa: S603  # nosec B603
        [NODE_BIN, "--input-type=module", "-e", script],
        cwd=REPO_ROOT,
        text=True,
    )
    data = json.loads(out)
    return data["baseUrl"], data["schemaUrl"], schema


def _drop_isolated_pg_schema(base_url: str, schema: str) -> None:
    db_url = (REPO_ROOT / "server" / "db.ts").as_uri()
    script = (
        f"import {{ openDatabase }} from {json.dumps(db_url)};"
        f"const admin = openDatabase({json.dumps(base_url)});"
        f"await admin.query('DROP SCHEMA IF EXISTS {schema} CASCADE');"
        f"await admin.close();"
    )
    subprocess.run(  # noqa: S603  # nosec B603
        [NODE_BIN, "--input-type=module", "-e", script],
        cwd=REPO_ROOT,
        check=False,
    )


@pytest.fixture(scope="session")
def base_url() -> str:
    return os.environ.get("E2E_BASE_URL", "https://gantclub.ee").rstrip("/")


@pytest.fixture(scope="session")
def playwright_browser():
    pw = sync_playwright().start()
    browser = pw.chromium.launch()
    try:
        yield browser
    finally:
        browser.close()
        pw.stop()


@pytest.fixture(scope="session")
def isolated_admin_server():
    binary = _resolve_rust_binary()
    base_db_url, schema_url, schema = _create_isolated_pg_schema()
    with tempfile.TemporaryDirectory(prefix="gant-e2e-admin-") as tmp:
        root = Path(tmp)
        shutil.copytree(REPO_ROOT / "server" / "public", root / "server" / "public")

        (root / "scripts").mkdir(parents=True)
        (root / "scripts" / "atomic-build.mjs").write_text(
            "console.log('e2e-build-ok');\n",
            encoding="utf-8",
        )

        username = "e2eadmin"
        password = f"E2e-{secrets.token_hex(8)}!"
        mcp_token = f"mcp-e2e-{secrets.token_hex(12)}"
        subprocess.run(  # noqa: S603  # nosec B603
            [NODE_BIN, str(REPO_ROOT / "scripts" / "set-admin-password.mjs"), username, password],
            cwd=root,
            check=True,
        )
        env_file = root / ".env.admin"
        env_text = re.sub(r"^ADMIN_PORT=.*$", "ADMIN_PORT=0", env_file.read_text(encoding="utf-8"), flags=re.MULTILINE)
        env_text += f"DATABASE_URL={schema_url}\nMCP_ADMIN_TOKEN={mcp_token}\n"
        env_file.write_text(env_text, encoding="utf-8")

        proc = subprocess.Popen(  # noqa: S603  # nosec B603
            [str(binary)],
            cwd=REPO_ROOT,
            env={
                **os.environ,
                "GANTCLUB_ROOT": str(root),
                "DATABASE_URL": schema_url,
                "MCP_ADMIN_TOKEN": mcp_token,
                "ADMIN_PORT": "0",
            },
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        try:
            assert proc.stdout is not None
            port = None
            for _ in range(50):
                line = proc.stdout.readline()
                if not line:
                    break
                m = re.search(r"http://127\.0\.0\.1:(\d+)/admin/", line)
                if m:
                    port = int(m.group(1))
                    break
            if port is None:
                stderr = proc.stderr.read() if proc.stderr else ""
                raise RuntimeError(f"Failed to start isolated Rust admin server: {stderr}")

            yield {
                "url": f"http://127.0.0.1:{port}",
                "username": username,
                "password": password,
                "mcp_token": mcp_token,
                "root": root,
                "database_url": schema_url,
            }
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            _drop_isolated_pg_schema(base_db_url, schema)
