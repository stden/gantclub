from datetime import datetime, timezone
from urllib.parse import parse_qs, urlparse

import pytest
from playwright.sync_api import expect


@pytest.mark.parametrize("width", [375, 1280])
@pytest.mark.parametrize("path", ["/", "/events/", "/events/christmas-party/", "/en/", "/et/"])
def test_christmas_party_metadata_links(playwright_browser, base_url, path, width):
    context = playwright_browser.new_page(viewport={"width": width, "height": 900})
    try:
        # Keep the seeded overnight party upcoming regardless of the run date.
        context.clock.set_fixed_time(datetime(2026, 12, 22, 12, tzinfo=timezone.utc))
        response = context.goto(f"{base_url}{path}", wait_until="networkidle")
        assert response is not None and response.status == 200
        if path == "/events/christmas-party/":
            row = context.locator(".detail-list").first
            city = "Таллинн"
        elif path in ["/en/", "/et/"]:
            row = context.locator(".detail-list > div").filter(
                has=context.locator('strong a[href="/events/christmas-party/"]')
            ).first
            city = "Tallinn"
        else:
            row = context.locator("article").filter(
                has=context.locator('h2 a[href="/events/christmas-party/"], h3 a[href="/events/christmas-party/"]')
            ).first
            city = "Таллинн"

        calendar = row.locator('a[data-event-meta="calendar"]').first
        maps = row.locator('a[data-event-meta="map"]').first
        for link in (calendar, maps):
            expect(link).to_be_visible(timeout=10000)
            expect(link).to_have_attribute("target", "_blank")
            expect(link).to_have_attribute("rel", "noopener noreferrer")
            link.focus()
            expect(link).to_be_focused()
            box = link.bounding_box()
            assert box is not None and box["height"] >= 24
            assert box["x"] >= 0 and box["x"] + box["width"] <= width

        calendar_url = urlparse(calendar.get_attribute("href") or "")
        assert calendar_url.netloc == "calendar.google.com"
        params = parse_qs(calendar_url.query)
        assert params["action"] == ["TEMPLATE"]
        assert params["text"][0].strip()
        assert params["dates"] == ["20261223T170000Z/20261224T000000Z"]
        assert params["ctz"] == ["Europe/Tallinn"]
        assert params["location"] == [f"IMO Lounge, Lootsi 6, {city}"]
        assert params["details"][0].endswith("https://gantclub.ee/events/christmas-party/")

        maps_url = urlparse(maps.get_attribute("href") or "")
        assert maps_url.netloc == "www.google.com"
        assert maps_url.path == "/maps/search/"
        assert parse_qs(maps_url.query)["query"] == ["IMO Lounge, Lootsi 6, Tallinn, Estonia"]
        assert "IMO Lounge" in maps.inner_text()
        assert "Lootsi 6" in maps.inner_text()
        assert context.evaluate("document.documentElement.scrollWidth === document.documentElement.clientWidth")
    finally:
        context.close()
