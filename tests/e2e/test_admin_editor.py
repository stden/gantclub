import base64
import json
import shutil
import subprocess  # nosec B404
import tempfile
from pathlib import Path

from playwright.sync_api import expect

NODE_BIN = shutil.which("node") or "/usr/local/bin/node"


def _expected_sidebar_counts(database_url: str):
    repo_root = Path(__file__).resolve().parents[2]
    helpers_url = (repo_root / "server" / "public" / "admin-helpers.js").as_uri()
    db_url = (repo_root / "server" / "db.ts").as_uri()
    script = (
        f"import {{ loadSiteCatalog }} from {json.dumps(db_url)};"
        f"import {{ computeDisplayStatus }} from {json.dumps(helpers_url)};"
        f"const {{ rawEvents }} = await loadSiteCatalog({{ connectionString: {json.dumps(database_url)}, forceReload: true }});"
        f"const now = new Date();"
        f"const statuses = rawEvents.map((e) => computeDisplayStatus(e, now));"
        f"console.log(JSON.stringify({{"
        f"total: statuses.length,"
        f"past: statuses.filter((s) => s === 'completed').length,"
        f"upcoming: statuses.filter((s) => s !== 'completed' && s !== 'cancelled').length"
        f"}}));"
    )
    out = subprocess.check_output([NODE_BIN, "--input-type=module", "-e", script], text=True)  # noqa: S603  # nosec B603
    return json.loads(out)

TINY_PNG_BYTES = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII="
)


def _login(page, admin_info):
    page.goto(f"{admin_info['url']}/admin/", wait_until="networkidle")
    page.wait_for_selector("#login-view:not([hidden])")
    page.fill("#login-username", admin_info["username"])
    page.fill("#login-password", admin_info["password"])
    page.click("#login-submit")
    page.wait_for_selector("#app-view:not([hidden])")
    page.wait_for_selector("#event-list .event-nav-item")


def test_login_error_success_and_logout(playwright_browser, isolated_admin_server):
    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    try:
        page.goto(f"{isolated_admin_server['url']}/admin/", wait_until="networkidle")
        page.fill("#login-username", isolated_admin_server["username"])
        page.fill("#login-password", "wrong-password")
        page.click("#login-submit")
        page.wait_for_selector("#login-error:not([hidden])")

        page.fill("#login-password", isolated_admin_server["password"])
        page.click("#login-submit")
        page.wait_for_selector("#app-view:not([hidden])")
        assert page.locator("#event-list .event-nav-item").count() == 10

        page.click("#btn-logout")
        page.wait_for_selector("#login-view:not([hidden])")

        page.reload(wait_until="networkidle")
        page.wait_for_selector("#login-view:not([hidden])")
    finally:
        ctx.close()


def test_sidebar_search_filters_and_live_card_preview(playwright_browser, isolated_admin_server):
    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    try:
        _login(page, isolated_admin_server)
        counts = _expected_sidebar_counts(isolated_admin_server["database_url"])
        assert counts["past"] > 0
        assert counts["past"] + counts["upcoming"] <= counts["total"]
        assert page.locator("#event-list .event-nav-item").count() == counts["total"]

        page.click('.filter-pill[data-filter="past"]')
        assert page.locator("#event-list .event-nav-item").count() == counts["past"]

        page.click('.filter-pill[data-filter="upcoming"]')
        assert page.locator("#event-list .event-nav-item").count() == counts["upcoming"]

        page.click('.filter-pill[data-filter="all"]')
        page.fill("#event-search", "Денис")
        assert page.locator("#event-list .event-nav-item").count() == 1

        page.locator("#event-list .event-nav-item").first.click()
        page.fill("#f-title", "Живой заголовок предпросмотра")
        assert page.locator("#card-preview .preview-title").inner_text() == "Живой заголовок предпросмотра"
    finally:
        ctx.close()


def test_full_event_lifecycle_import_upload_crud_duplicate_archive_delete_restore(
    playwright_browser, isolated_admin_server
):
    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    page_errors = []
    page.on("pageerror", lambda err: page_errors.append(str(err)))

    try:
        _login(page, isolated_admin_server)

        # 1. Announcement importer modal
        page.click("#btn-import-open")
        page.wait_for_selector("#import-modal[open]")
        page.fill(
            "#import-textarea",
            """DISCUSSION CLUB GANT представляет
E2E ЖИВАЯ ВСТРЕЧА В ТАЛЛИННЕ
Тестовый вводный абзац для полной проверки браузерного редактора.
О чём будем говорить:
• Первый вопрос повестки
• Второй вопрос повестки
Спикер вечера Станислав Круз. Основатель клуба
19 марта 2027 | 19:00-21:00
Место: Tondi 27, Tallinn
Входной билет 19 eur (https://l.facebook.com/l.php?u=https%3A%2F%2Ffienta.com%2Fet%2Fe2e-demo%3Ffbclid%3Dxyz&h=1)
""",
        )
        page.click("#btn-import-parse")
        page.wait_for_selector("#import-modal", state="hidden")
        assert page.input_value("#f-offer-url") == "https://fienta.com/et/e2e-demo"

        page.fill("#f-slug", "e2e-full-lifecycle")
        page.fill("#f-id", "gant-2027-03-19-e2e-full-lifecycle")

        # 2. Image upload & WebP preview
        with tempfile.NamedTemporaryFile(suffix=".png") as img_file:
            img_file.write(TINY_PNG_BYTES)
            img_file.flush()
            page.set_input_files("#f-image-file", img_file.name)
            page.wait_for_selector("#image-preview-box:not([hidden])", timeout=10000)
            assert page.locator("#f-image-dims").inner_text() == "1 × 1 px"

        # 3. Dynamic speakers & topicSections
        page.click("#btn-add-speaker")
        page.locator('#speakers-list [data-field="speakerName"]').last.fill("Второй спикер")
        page.click("#btn-add-topic-section")
        page.locator('#topic-sections-list [data-field="sectionTitle"]').last.fill("1. Тестовый блок")
        page.locator('#topic-sections-list [data-field="sectionItems"]').last.fill("Пункт А\nПункт Б")

        # 4. Create & verify persistence across reload
        events = page.locator("#event-list .event-nav-item")
        page.click("#btn-save")
        expect(events).to_have_count(11, timeout=10000)
        page.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)

        page.reload(wait_until="networkidle")
        page.wait_for_selector("#app-view:not([hidden])")
        expect(events).to_have_count(11)

        # 5. Select created event, update title (PUT)
        events.filter(has_text="E2e живая встреча").click()
        page.fill("#f-title", "E2E Обновлённая встреча")
        page.click("#btn-save")
        updated = events.filter(has_text="E2E Обновлённая встреча")
        expect(updated).to_have_count(1, timeout=10000)
        page.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)

        # 6. Duplicate draft check, then select real event & archive it
        page.click("#btn-duplicate")
        assert page.input_value("#f-slug").endswith("-copy")
        updated.click()
        archive = page.locator("#btn-archive")
        archive.click()
        # The form status changes immediately. Archive hides only after the PUT
        # supplies the new version that DELETE must send in If-Match.
        expect(archive).to_be_hidden(timeout=10000)
        page.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)
        assert page.input_value("#f-status") == "completed"

        # 7. Delete created event
        page.once("dialog", lambda d: d.accept())
        page.click("#btn-delete")
        expect(events).to_have_count(10, timeout=10000)
        expect(updated).to_have_count(0)
        page.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)

        # 8. Restore backup snapshot containing 11 events
        page.click("#btn-backups-open")
        page.wait_for_selector("#backups-modal[open]")
        assert page.locator("#backups-list .backup-row").count() >= 3
        page.once("dialog", lambda d: d.accept())
        page.locator('#backups-list button:has-text("Восстановить")').first.click()
        page.wait_for_selector("#backups-modal", state="hidden")
        expect(events).to_have_count(11, timeout=10000)
        expect(updated.locator('[data-status="completed"]')).to_be_visible()
        page.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)

        assert page_errors == []
    finally:
        ctx.close()


def test_admin_responsive_mobile_and_desktop_no_overflow(playwright_browser, isolated_admin_server):
    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    page_errors = []
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    try:
        _login(page, isolated_admin_server)
        for width, height in [(375, 844), (1280, 900)]:
            page.set_viewport_size({"width": width, "height": height})
            page.wait_for_timeout(150)
            overflow = page.evaluate("() => document.documentElement.scrollWidth - document.documentElement.clientWidth")
            assert overflow == 0, f"Admin UI overflowed at {width}px"
        assert page_errors == []
    finally:
        ctx.close()


def test_slug_warning_overnight_end_time_and_409_conflict_protection(playwright_browser, isolated_admin_server):
    ctx1 = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    ctx2 = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page1 = ctx1.new_page()
    page2 = ctx2.new_page()
    try:
        _login(page1, isolated_admin_server)
        _login(page2, isolated_admin_server)

        # Slug warning toggles dynamically when changing an existing event's slug
        page1.locator("#event-list .event-nav-item").first.click()
        orig_slug = page1.input_value("#f-slug")
        assert page1.locator("#slug-change-warning").is_hidden()
        page1.fill("#f-slug", f"{orig_slug}-edited")
        assert page1.locator("#slug-change-warning").is_visible()
        page1.fill("#f-slug", orig_slug)
        assert page1.locator("#slug-change-warning").is_hidden()

        # Overnight event end time without explicit end date rolls over to next day cleanly
        orig_start = page1.input_value("#f-start-time")
        orig_end = page1.input_value("#f-end-time")
        orig_end_date = page1.input_value("#f-end-date")
        page1.fill("#f-start-time", "21:30")
        page1.fill("#f-end-time", "01:15")
        page1.fill("#f-end-date", "")
        page1.click("#btn-save")
        page1.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)

        # Tab 2 has stale version -> saving in Tab 2 triggers 409 error toast
        page2.locator("#event-list .event-nav-item").first.click()
        page2.fill("#f-title", "Stale overwrite attempt")
        page2.click("#btn-save")
        page2.wait_for_selector('#toast-region .toast[data-kind="error"]', timeout=10000)

        # Restore original time in Tab 1
        page1.fill("#f-start-time", orig_start)
        page1.fill("#f-end-time", orig_end)
        page1.fill("#f-end-date", orig_end_date)
        page1.click("#btn-save")
        page1.wait_for_selector('#publish-pill[data-state="success"]', timeout=15000)
    finally:
        ctx1.close()
        ctx2.close()
