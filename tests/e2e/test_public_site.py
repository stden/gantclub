import json
import shutil
import subprocess  # nosec B404
import urllib.error
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET  # nosec B405
from datetime import UTC, datetime
from pathlib import Path

import pytest

NODE_BIN = shutil.which("node") or "/usr/local/bin/node"


def _open_http(url: str, timeout: int = 10):
    scheme = urllib.parse.urlparse(url).scheme
    if scheme not in ("http", "https"):
        raise ValueError(f"Unsupported URL scheme: {scheme}")
    return urllib.request.urlopen(url, timeout=timeout)  # noqa: S310  # nosec B310


def _schedule_summary():
    repo_root = Path(__file__).resolve().parents[2]
    events_url = (repo_root / "src" / "lib" / "events.ts").as_uri()
    db_url = (repo_root / "server" / "db.ts").as_uri()
    script = (
        f"import {{ getSchedule, getTicketOffer }} from {json.dumps(events_url)};"
        f"import {{ loadSiteCatalog }} from {json.dumps(db_url)};"
        f"const {{ events }} = await loadSiteCatalog({{ rootDir: {json.dumps(str(repo_root))} }});"
        f"const now = new Date();"
        f"const sched = getSchedule(now, events);"
        f"const activeTicket = sched.upcoming.find((e) => Boolean(getTicketOffer(e, now)));"
        f"const aiJob = events.find((e) => e.slug === 'ai-and-the-job-market');"
        f"const love = events.find((e) => e.slug === 'love-market');"
        f"console.log(JSON.stringify({{"
        f"aiHasOffer: Boolean(aiJob && getTicketOffer(aiJob, now)),"
        f"activeTicketSlug: activeTicket ? activeTicket.slug : null,"
        f"loveIsUpcoming: Boolean(love && sched.upcoming.some((e) => e.slug === 'love-market'))"
        f"}}));"
    )
    out = subprocess.check_output([NODE_BIN, "--input-type=module", "-e", script], text=True)  # noqa: S603  # nosec B603
    return json.loads(out)


PUBLIC_PATHS = [
    "/",
    "/events/",
    "/events/archive/",
    "/events/topic/psychology/",
    "/news/",
    "/learn/",
    "/models/",
    "/events/ai-and-the-job-market/",
    "/events/christmas-party/",
    "/events/love-market/",
    "/about/",
    "/contacts/",
    "/en/",
    "/et/",
    "/uk/",
    "/en/events/",
    "/et/events/",
    "/uk/events/",
    "/sitemap/",
]


def _new_page_with_listeners(browser, width=1280, height=900):
    ctx = browser.new_context(viewport={"width": width, "height": height})
    page = ctx.new_page()
    console_errors = []
    page_errors = []
    failed_requests = []
    page.on("console", lambda msg: console_errors.append(msg.text) if msg.type == "error" else None)
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on("response", lambda res: failed_requests.append((res.status, res.url)) if res.status >= 400 else None)
    return ctx, page, console_errors, page_errors, failed_requests


@pytest.mark.parametrize("path", PUBLIC_PATHS)
def test_all_public_routes_render_cleanly_with_seo_and_jsonld(playwright_browser, base_url, path):
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        resp = page.goto(f"{base_url}{path}", wait_until="networkidle")
        assert resp is not None and resp.status == 200
        assert page.title().strip()
        desc = page.locator('meta[name="description"]').get_attribute("content")
        assert desc and desc.strip()
        canonical = page.locator('link[rel="canonical"]').get_attribute("href")
        assert canonical == f"{base_url}{path}"
        assert page.locator("h1").count() == 1
        assert page.locator("h1").inner_text().strip()

        ld_nodes = page.locator('script[type="application/ld+json"]')
        assert ld_nodes.count() >= 1
        for i in range(ld_nodes.count()):
            parsed = json.loads(ld_nodes.nth(i).inner_text())
            assert parsed

        assert console_errors == []

        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()



@pytest.mark.parametrize("width", [320, 375, 768, 1280, 1920])
@pytest.mark.parametrize(
    "path",
    [
        "/",
        "/events/ai-and-the-job-market/",
        "/events/kak-sozdat-diskussionnyy-klub-ili-telegram-kanal/",
        "/learn/",
        "/news/rust-and-svelte-profiling/",
        "/en/",
        "/et/",
    ],
)
def test_responsive_no_overflow_and_touch_targets(playwright_browser, base_url, path, width):
    ctx, page, console_errors, page_errors, _ = _new_page_with_listeners(playwright_browser, width=width, height=900)
    try:
        resp = page.goto(f"{base_url}{path}", wait_until="networkidle")
        assert resp is not None and resp.status == 200
        metrics = page.evaluate("""() => {
            const doc = document.documentElement;
            const overflow = doc.scrollWidth - doc.clientWidth;
            const smallButtons = Array.from(document.querySelectorAll("a.button, button"))
                .map((el) => {
                    const r = el.getBoundingClientRect();
                    return { text: el.innerText.trim().slice(0, 30), w: Math.round(r.width), h: Math.round(r.height) };
                })
                .filter((b) => b.w > 0 && b.h > 0 && (b.w < 44 || b.h < 44));
            return { overflow, smallButtons };
        }""")
        assert metrics["overflow"] == 0, f"{path} overflowed at {width}px"
        assert metrics["smallButtons"] == [], f"Undersized buttons at {width}px: {metrics['smallButtons']}"
        assert console_errors == []

        assert page_errors == []
    finally:
        ctx.close()


def test_mobile_navigation_menu_and_keyboard_escape(playwright_browser, base_url):
    ctx, page, console_errors, page_errors, _ = _new_page_with_listeners(playwright_browser, width=375, height=812)
    try:
        page.goto(f"{base_url}/", wait_until="networkidle")
        toggle = page.locator("summary.menu-toggle")
        details = page.locator("details.mobile-menu")
        toggle.click()
        assert details.get_attribute("open") is not None
        assert page.locator(".mobile-nav a").count() >= 4
        assert page.locator(".mobile-nav a").first.is_visible()

        page.keyboard.press("Escape")
        assert details.get_attribute("open") is None
        focused_class = page.evaluate("() => document.activeElement?.className || ''")
        assert "menu-toggle" in focused_class
        assert console_errors == []

        assert page_errors == []
    finally:
        ctx.close()


def test_interactive_tallinn_venues_map(playwright_browser, base_url):
    ctx, page, console_errors, page_errors, _ = _new_page_with_listeners(playwright_browser)
    try:
        page.goto(f"{base_url}/", wait_until="networkidle")
        venues_section = page.locator("#venues")
        venues_section.scroll_into_view_if_needed()
        page.wait_for_selector(".leaflet-container", timeout=15000)

        items = page.locator(".venue-item")
        assert items.count() >= 6
        assert items.filter(has_text="IMO Lounge").count() == 1
        second = items.nth(1)
        second_title = second.locator(".venue-item__title").inner_text().strip()
        second.click()
        assert second.get_attribute("aria-pressed") == "true"
        assert page.locator(".venue-detail-card h3").inner_text().strip() == second_title
        assert "google.com/maps" in (page.locator('.venue-detail-card a:has-text("Google Maps")').get_attribute("href") or "")
        assert "openstreetmap.org" in (page.locator('.venue-detail-card a:has-text("OpenStreetMap")').get_attribute("href") or "")
        assert console_errors == []

        assert page_errors == []
    finally:
        ctx.close()


def test_event_detail_pages_have_complete_program_and_links(playwright_browser, base_url):
    summary = _schedule_summary()
    ctx, page, console_errors, page_errors, _ = _new_page_with_listeners(playwright_browser)
    try:
        page.goto(f"{base_url}/events/ai-and-the-job-market/", wait_until="networkidle")
        assert page.locator(".event-topic-card").count() == 4
        assert page.locator(".event-audience").is_visible()
        assert "Денис Степулёнок" in page.locator(".detail-list").inner_text()
        assert page.locator('a:has-text("Исходный анонс")').count() == 0
        if summary["aiHasOffer"]:
            fienta_href = page.locator('a:has-text("Билеты на Fienta")').get_attribute("href") or ""
            assert fienta_href.startswith("https://fienta.com/")
            assert "utm_source=gantclub.ee" in fienta_href
            assert "fbclid" not in fienta_href and "l.facebook.com" not in fienta_href
            assert page.locator('a[download="ai-and-the-job-market.ics"]').count() == 1
            assert page.locator('a:has-text("Google Календарь")').count() == 1
        else:
            assert page.locator('a:has-text("Билеты на Fienta")').count() == 0

        if summary["activeTicketSlug"]:
            slug = summary["activeTicketSlug"]
            page.goto(f"{base_url}/events/{slug}/", wait_until="networkidle")
            fienta_href = page.locator('a:has-text("Билеты на Fienta")').get_attribute("href") or ""
            assert fienta_href.startswith("https://fienta.com/")
            assert "utm_source=gantclub.ee" in fienta_href
            assert "fbclid" not in fienta_href and "l.facebook.com" not in fienta_href
            assert page.locator(f'a[download="{slug}.ics"]').count() == 1
            assert page.locator('a:has-text("Google Календарь")').count() == 1

        page.goto(f"{base_url}/events/love-market/", wait_until="networkidle")
        assert page.locator(".event-topics li").count() == 8
        assert page.locator(".event-key-question").is_visible()
        assert "Roseni 10" in page.locator(".detail-list").inner_text()
        if summary["loveIsUpcoming"]:
            tg_href = page.locator('a:has-text("Записаться в Telegram")').get_attribute("href") or ""
            assert tg_href == "https://t.me/GantClub"

        page.goto(f"{base_url}/about/", wait_until="networkidle")
        assert page.locator("details.faq-item").count() >= 5

        page.goto(f"{base_url}/?venue=roseni-10#venues", wait_until="networkidle")
        page.locator("#venues").scroll_into_view_if_needed()
        page.wait_for_selector(".leaflet-container", timeout=15000)
        assert page.locator(".venue-detail-card h3").inner_text().strip() == "Art Gallery"

        assert console_errors == []

        assert page_errors == []
    finally:
        ctx.close()


def test_crawl_endpoints_and_404_page(playwright_browser, base_url):
    with _open_http(f"{base_url}/robots.txt") as r:
        assert r.status == 200
        robots = r.read().decode("utf-8")
    assert "Allow: /" in robots
    assert "Disallow: /admin/" in robots
    assert "Disallow: /api/admin/" in robots
    assert "Disallow: /api/mcp" in robots
    assert "Disallow: /*__data.json" in robots
    assert f"Sitemap: {base_url}/sitemap.xml" in robots

    with _open_http(f"{base_url}/sitemap.xml") as r:
        assert r.status == 200
        xml_text = r.read().decode("utf-8")
    assert "<!DOCTYPE" not in xml_text and "<!ENTITY" not in xml_text
    root = ET.fromstring(xml_text)  # noqa: S314  # nosec B314
    ns = {"sm": "http://www.sitemaps.org/schemas/sitemap/0.9"}
    locs = [el.text for el in root.findall(".//sm:loc", ns)]
    assert f"{base_url}/" in locs
    assert f"{base_url}/events/topic/psychology/" in locs
    assert f"{base_url}/en/events/" in locs
    assert f"{base_url}/et/events/" in locs
    assert f"{base_url}/uk/events/" in locs
    assert f"{base_url}/models/" not in locs
    assert f"{base_url}/events/ai-and-the-job-market/" in locs
    assert f"{base_url}/events/love-market/" in locs

    with _open_http(f"{base_url}/llms.txt") as r:
        assert r.status == 200
        llms = r.read().decode("utf-8")
    assert f"{base_url}/events/love-market/" in llms
    assert "fienta.com" not in llms

    with _open_http(f"{base_url}/llms-full.txt") as r:
        assert r.status == 200
        llms_full = r.read().decode("utf-8")
    assert "Станислав Круз" in llms_full
    assert f"{base_url}/api/mcp" in llms_full

    with _open_http(f"{base_url}/rss.xml") as r:
        assert r.status == 200
        rss_text = r.read().decode("utf-8")
    assert "<rss version=\"2.0\"" in rss_text
    assert f"{base_url}/events/love-market/" in rss_text

    with _open_http(f"{base_url}/8f3c2e7b4a915d60e12c8b4f903a7d1e.txt") as r:
        assert r.status == 200
        assert r.read().decode("utf-8").strip() == "8f3c2e7b4a915d60e12c8b4f903a7d1e"

    with _open_http(f"{base_url}/a8aea3b2c8a5e7f5bf74fc9affe5f6a6.txt") as r:
        assert r.status == 200
        assert r.read().decode("utf-8").strip() == "a8aea3b2c8a5e7f5bf74fc9affe5f6a6"

    ctx = playwright_browser.new_context()
    page = ctx.new_page()
    try:
        for alt_path in ["/", "/en/", "/et/", "/uk/", "/events/", "/en/events/", "/et/events/", "/uk/events/"]:
            page.goto(f"{base_url}{alt_path}", wait_until="networkidle")
            assert page.locator('link[rel="alternate"][hreflang="ru"]').count() == 1
            assert page.locator('link[rel="alternate"][hreflang="en"]').count() == 1
            assert page.locator('link[rel="alternate"][hreflang="et"]').count() == 1
            assert page.locator('link[rel="alternate"][hreflang="uk"]').count() == 1
            assert page.locator('link[rel="alternate"][hreflang="x-default"]').count() == 1

        page.goto(f"{base_url}/models/", wait_until="networkidle")
        assert page.locator('meta[name="robots"][content="noindex, follow"]').count() == 1

        resp404 = page.goto(f"{base_url}/nonexistent-e2e-route-check/", wait_until="networkidle")
        assert resp404 is not None and resp404.status == 404
        page.wait_for_selector("h1")
        assert page.locator('a[href="/"]').count() >= 1
        assert page.locator('a[href="/events/"]').count() >= 1
    finally:
        ctx.close()


def test_live_admin_security_headers_and_auth_gate(playwright_browser, base_url):
    class _NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None

    opener = urllib.request.build_opener(_NoRedirect)
    try:
        opener.open(f"{base_url}/admin")
        raise AssertionError("Expected 308 redirect for bare /admin")
    except urllib.error.HTTPError as exc:
        assert exc.code == 308
        assert exc.headers.get("Location") == "/admin/"

    try:
        _open_http(f"{base_url}/api/admin/events")
        raise AssertionError("Expected 401 for unauthenticated /api/admin/events")
    except urllib.error.HTTPError as exc:
        assert exc.code == 401

    ctx = playwright_browser.new_context(viewport={"width": 1280, "height": 900})
    page = ctx.new_page()
    helper_statuses = []
    page_errors = []
    page.on("pageerror", lambda err: page_errors.append(str(err)))
    page.on("response", lambda res: helper_statuses.append(res.status) if res.url.endswith("/admin/admin-helpers.js") else None)
    try:
        resp = page.goto(f"{base_url}/admin/", wait_until="networkidle")
        assert resp is not None and resp.status == 200
        assert "noindex" in (resp.headers.get("x-robots-tag") or "")
        assert "nofollow" in (resp.headers.get("x-robots-tag") or "")
        assert "frame-ancestors 'none'" in (resp.headers.get("content-security-policy") or "")
        assert "link" not in resp.headers
        assert helper_statuses == [200]
        assert page.locator("#login-view").is_visible()
        assert page_errors == []
    finally:
        ctx.close()


def test_venues_map_tile_outage_fallback_and_safe_tooltips(playwright_browser, base_url):
    ctx, page, _, page_errors, _ = _new_page_with_listeners(playwright_browser)
    try:
        page.route("https://tile.openstreetmap.org/**", lambda route: route.abort())
        page.goto(f"{base_url}/", wait_until="domcontentloaded")
        venues_section = page.locator("#venues")
        venues_section.scroll_into_view_if_needed()
        page.wait_for_selector(".leaflet-container", timeout=15000)
        page.wait_for_selector('.venues-tile-warning[role="status"]', timeout=10000)
        assert page.locator('.venues-tile-warning[role="status"]').is_visible()

        page.locator(".leaflet-marker-icon").first.hover()
        page.wait_for_selector(".leaflet-tooltip strong", timeout=5000)
        assert page.locator(".leaflet-tooltip strong").first.inner_text().strip() != ""
        assert page.locator(".leaflet-tooltip span").first.inner_text().strip() != ""
        assert page_errors == []
    finally:
        ctx.close()

def test_language_switcher_exposes_et_ru_en(playwright_browser, base_url):
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        page.goto(f"{base_url}/", wait_until="networkidle")
        labels = page.locator("header .lang-switcher a").all_inner_texts()
        assert [lbl.strip() for lbl in labels] == ["ET", "RU", "EN", "UK"]
        page.locator('header .lang-switcher a[lang="et"]').click()
        page.wait_for_url(f"{base_url}/et/")
        assert page.locator('header .lang-switcher a[lang="et"]').get_attribute("aria-current") == "true"
        page.locator('header .lang-switcher a[lang="en"]').click()
        page.wait_for_url(f"{base_url}/en/")
        assert page.locator('header .lang-switcher a[lang="en"]').get_attribute("aria-current") == "true"
        assert console_errors == []
        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()




def test_holiday_effects_render_and_toggle_cleanly(playwright_browser, base_url):
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        page.clock.set_fixed_time(datetime(2026, 12, 24, 18, 0, tzinfo=UTC))
        page.goto(f"{base_url}/", wait_until="networkidle")
        layer = page.locator('.holiday-layer[data-holiday-phase="christmas"]')
        assert layer.count() == 1
        assert page.locator(".holiday-garland-svg").is_visible()
        assert page.locator(".holiday-ornament").count() >= 1
        assert page.locator(".holiday-canvas").is_visible()
        assert page.evaluate("document.documentElement.classList.contains('holiday-active')") is True

        celebrate_btn = page.locator(".holiday-celebrate-btn")
        toggle_btn = page.locator(".holiday-toggle-btn")
        assert toggle_btn.get_attribute("aria-pressed") == "true"
        for btn in (celebrate_btn, toggle_btn):
            box = btn.bounding_box()
            assert box is not None and box["width"] >= 44 and box["height"] >= 44

        celebrate_btn.click()
        toggle_btn.click()
        assert toggle_btn.get_attribute("aria-pressed") == "false"
        assert page.locator(".holiday-canvas").count() == 0
        assert page.locator(".holiday-garland-svg").count() == 0
        assert page.evaluate("document.documentElement.classList.contains('holiday-active')") is False
        assert page.evaluate("window.localStorage.getItem('gantclub:holiday-effects')") == "off"

        page.reload(wait_until="networkidle")
        assert page.locator(".holiday-toggle-btn").get_attribute("aria-pressed") == "false"
        assert page.locator(".holiday-canvas").count() == 0

        page.locator(".holiday-toggle-btn").click()
        assert page.locator(".holiday-toggle-btn").get_attribute("aria-pressed") == "true"
        assert page.locator(".holiday-canvas").is_visible()
        assert page.evaluate("document.documentElement.classList.contains('holiday-active')") is True
        assert page.evaluate("document.documentElement.scrollWidth === document.documentElement.clientWidth") is True
        assert console_errors == []
        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()




def test_new_technical_articles_render_with_toc_and_webp_covers(playwright_browser, base_url):
    slugs = [
        "modern-web-and-gantclub-stack",
        "rust-and-svelte-profiling",
        "ai-agents-security-and-design",
        "local-llm-ollama-and-mcp",
        "llm-providers-and-docker",
    ]
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        for slug in slugs:
            response = page.goto(f"{base_url}/news/{slug}/", wait_until="networkidle")
            assert response is not None and response.status == 200, f"Unexpected status for {slug}"
            heading = page.locator("article h1").inner_text().strip()
            assert len(heading) > 0, f"Empty heading for {slug}"
            toc_links = page.locator(".article-toc a")
            assert toc_links.count() >= 3, f"Expected >= 3 TOC links for {slug}"
            cover = page.locator(".news-article-cover img")
            assert cover.is_visible(), f"Cover image not visible for {slug}"
            dims = cover.evaluate("img => ({ complete: img.complete, w: img.naturalWidth, h: img.naturalHeight })")
            assert dims == {"complete": True, "w": 1200, "h": 675}, f"Bad cover image for {slug}: {dims}"
            assert page.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth") is True
        assert console_errors == []
        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()



def test_learn_pdf_library_and_inline_article_illustrations(playwright_browser, base_url):
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        resp = page.goto(f"{base_url}/learn/", wait_until="networkidle")
        assert resp is not None and resp.status == 200

        anthology_href = page.locator('a[href="/pdf/gantclub-complete-textbooks-ru.pdf"]').first.get_attribute("href")
        assert anthology_href == "/pdf/gantclub-complete-textbooks-ru.pdf"
        with _open_http(f"{base_url}{anthology_href}", timeout=15) as pdf_resp:
            assert pdf_resp.status == 200
            assert "application/pdf" in pdf_resp.headers.get("content-type", "")
            assert pdf_resp.read(5) == b"%PDF-"

        # Toggle track filter and progress button cleanly
        track_btn = page.locator(".learn-filter-btn").nth(1)
        track_btn.click()
        assert "is-active" in (track_btn.get_attribute("class") or "")

        done_btn = page.locator(".learn-done-btn").first
        done_btn.click()
        assert done_btn.get_attribute("aria-pressed") == "true"
        done_btn.click()
        assert done_btn.get_attribute("aria-pressed") == "false"

        # Verify PDF link and 1200x675 inline WebP dimensions on CVE textbook
        resp_sec = page.goto(f"{base_url}/news/web-security-and-seo-textbook/", wait_until="networkidle")
        assert resp_sec is not None and resp_sec.status == 200
        art_pdf = page.locator('a[href="/pdf/articles/web-security-and-seo-textbook.pdf"]')
        assert art_pdf.is_visible()
        with _open_http(f"{base_url}/pdf/articles/web-security-and-seo-textbook.pdf", timeout=15) as pdf_resp:
            assert pdf_resp.status == 200
            assert "application/pdf" in pdf_resp.headers.get("content-type", "")
            assert pdf_resp.read(5) == b"%PDF-"

        inline_img = page.locator('.article-inline-figure img[src*="article-cve-vulnerability-remediation.webp"]')
        inline_img.scroll_into_view_if_needed()
        page.wait_for_function(
            """() => {
                const img = document.querySelector('.article-inline-figure img[src*="article-cve-vulnerability-remediation.webp"]');
                return Boolean(img && img.complete && img.naturalWidth > 0);
            }""",
            timeout=10000,
        )
        dims = inline_img.evaluate(
            "img => ({ w: img.naturalWidth, h: img.naturalHeight, attrW: img.getAttribute('width'), attrH: img.getAttribute('height') })"
        )
        assert dims == {"w": 1200, "h": 675, "attrW": "1200", "attrH": "675"}
        assert console_errors == []
        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()


def test_2027_textbooks_render_with_diagrams_covers_and_pdfs(playwright_browser, base_url):
    slugs = [
        "ai-security-red-teaming-sandboxing-textbook",
        "ai-finops-inference-optimization-textbook",
        "spec-driven-agentic-engineering-textbook",
        "distributed-systems-consistency-resilience-textbook",
        "sre-slo-chaos-incident-response-textbook",
        "postgresql-internals-high-load-migrations-textbook",
        "supply-chain-sbom-eu-cra-compliance-textbook",
        "applied-cryptography-passkeys-pqc-textbook",
        "local-first-sync-engines-wasm-webgpu-textbook",
        "system-design-ddd-evolutionary-architecture-textbook",
    ]
    ctx, page, console_errors, page_errors, failed_requests = _new_page_with_listeners(playwright_browser)
    try:
        for slug in slugs:
            resp = page.goto(f"{base_url}/news/{slug}/", wait_until="networkidle")
            assert resp is not None and resp.status == 200, f"HTTP error on {slug}"
            assert page.locator(".article-toc a").count() >= 3, f"TOC missing on {slug}"
            cover = page.locator(".news-article-cover img")
            assert cover.is_visible(), f"Cover missing on {slug}"
            cover_dims = cover.evaluate("img => ({ w: img.naturalWidth, h: img.naturalHeight })")
            assert cover_dims == {"w": 1200, "h": 675}, f"Bad cover dims on {slug}: {cover_dims}"
            diag = page.locator('.article-inline-figure img[src$=".svg"]').first
            diag.scroll_into_view_if_needed()
            page.wait_for_function(
                """() => {
                    const el = document.querySelector('.article-inline-figure img[src$=".svg"]');
                    return Boolean(el && el.complete && el.naturalWidth > 0);
                }""",
                timeout=10000,
            )
            assert page.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth") is True
            with _open_http(f"{base_url}/pdf/articles/{slug}.pdf", timeout=15) as pdf_resp:
                assert pdf_resp.status == 200
                assert "application/pdf" in pdf_resp.headers.get("content-type", "")
                assert pdf_resp.read(5) == b"%PDF-"
        assert console_errors == []
        assert page_errors == []
        assert failed_requests == []
    finally:
        ctx.close()
