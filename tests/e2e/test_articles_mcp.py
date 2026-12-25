import json
import urllib.parse
import urllib.request

from playwright.sync_api import expect


def _open_http(url_or_req, timeout: int = 10):
    target = url_or_req.full_url if isinstance(url_or_req, urllib.request.Request) else url_or_req
    scheme = urllib.parse.urlparse(target).scheme
    if scheme not in ("http", "https"):
        raise ValueError(f"Unsupported URL scheme: {scheme}")
    return urllib.request.urlopen(url_or_req, timeout=timeout)  # noqa: S310  # nosec B310


def _mcp_post(url: str, payload: dict, token: str | None = None) -> dict:
    target = f"{url}/api/mcp"
    scheme = urllib.parse.urlparse(target).scheme
    if scheme not in ("http", "https"):
        raise ValueError(f"Unsupported URL scheme: {scheme}")
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    req = urllib.request.Request(  # noqa: S310
        target,
        data=json.dumps(payload).encode("utf-8"),
        headers=headers,
        method="POST",
    )
    with _open_http(req, timeout=10) as resp:
        return json.loads(resp.read().decode("utf-8"))


def test_mcp_articles_edit_auth_and_admin_ui(playwright_browser, isolated_admin_server):
    url = isolated_admin_server["url"]
    token = isolated_admin_server["mcp_token"]

    # 1. Public tools/list exposes all 20 tools
    tools_res = _mcp_post(url, {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
    tool_names = [t["name"] for t in tools_res["result"]["tools"]]
    assert "list_articles" in tool_names
    assert "create_article" in tool_names
    assert "update_article" in tool_names
    assert "delete_article" in tool_names
    assert "list_site_texts" in tool_names
    assert "get_site_text" in tool_names
    assert "update_site_text" in tool_names
    assert "reset_site_text" in tool_names
    assert "list_ollama_models" in tool_names
    assert len(tool_names) == 20

    # 2. Unauthenticated write must be rejected
    unauth = _mcp_post(
        url,
        {
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "create_article",
                "arguments": {
                    "slug": "blocked-news",
                    "title": "Blocked",
                    "summary": "Blocked",
                    "body": "Blocked",
                },
            },
        },
    )
    assert unauth["result"]["isError"] is True

    # 3. Authenticated create_article succeeds
    created = _mcp_post(
        url,
        {
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "create_article",
                "arguments": {
                    "slug": "e2e-mcp-news",
                    "kind": "news",
                    "status": "published",
                    "title": "E2E новость из MCP",
                    "summary": "Краткий анонс E2E",
                    "body": "Текст новости из E2E проверки.",
                },
            },
        },
        token=token,
    )
    assert not created["result"].get("isError")

    # 4. Admin SPA opens Articles & News modal and shows the MCP-created item
    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    try:
        page.goto(f"{url}/admin/", wait_until="networkidle")
        page.fill("#login-username", isolated_admin_server["username"])
        page.fill("#login-password", isolated_admin_server["password"])
        page.click("#login-submit")
        page.wait_for_selector("#app-view:not([hidden])")

        page.click("#btn-articles-open")
        dialog = page.locator("#articles-modal")
        expect(dialog).to_be_visible()
        expect(dialog.locator("#articles-list")).to_contain_text("E2E новость из MCP")

        dialog.locator('#articles-list button:has-text("E2E новость из MCP")').click()
        expect(dialog.locator("#art-title")).to_have_value("E2E новость из MCP")
        dialog.locator("#art-title").fill("E2E обновлённая новость")
        dialog.locator("#btn-article-save").click()
        expect(dialog.locator("#articles-list")).to_contain_text("E2E обновлённая новость")
        dialog.locator("#btn-articles-close").click()
        expect(dialog).to_be_hidden()
    finally:
        ctx.close()

    # 5. Authenticated delete_article cleans up
    deleted = _mcp_post(
        url,
        {
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {"name": "delete_article", "arguments": {"slug": "e2e-mcp-news"}},
        },
        token=token,
    )
    assert deleted["result"]["structuredContent"]["deletedId"] == "gant-news-e2e-mcp-news"
