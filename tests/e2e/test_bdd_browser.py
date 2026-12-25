import re
from collections.abc import Callable
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path

import pytest
from playwright.sync_api import Page, expect

REPO_ROOT = Path(__file__).resolve().parents[2]
FEATURE_PATH = REPO_ROOT / "features" / "browser_e2e.feature"


@dataclass
class GherkinScenario:
    name: str
    steps: list[str] = field(default_factory=list)


def parse_feature_scenarios(path: Path = FEATURE_PATH) -> list[GherkinScenario]:
    scenarios: list[GherkinScenario] = []
    current: GherkinScenario | None = None
    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if not line or line.startswith(("#", "Feature:")):
            continue
        if line.startswith("Scenario:"):
            if current is not None:
                scenarios.append(current)
            current = GherkinScenario(name=line.removeprefix("Scenario:").strip())
            continue
        for prefix in ("Given ", "When ", "Then ", "And ", "But "):
            if line.startswith(prefix):
                if current is not None:
                    current.steps.append(line.removeprefix(prefix).strip())
                break
    if current is not None:
        scenarios.append(current)
    return scenarios


@dataclass
class BrowserWorld:
    page: Page
    base_url: str
    errors: list[str] = field(default_factory=list)


STEP_PATTERNS: list[tuple[re.Pattern[str], Callable[[BrowserWorld, re.Match[str]], None]]] = []


def step(pattern: str):
    compiled = re.compile(f"^{pattern}$")

    def decorator(fn: Callable[[BrowserWorld, re.Match[str]], None]):
        STEP_PATTERNS.append((compiled, fn))
        return fn

    return decorator


@step(r"(desktop|mobile) browser viewport setup|a (desktop|mobile) browser viewport of (\d+) by (\d+)( with mocked member API)?")
def _setup_viewport(world: BrowserWorld, match: re.Match[str]) -> None:
    width = int(match.group(3))
    height = int(match.group(4))
    mocked = bool(match.group(5))
    world.page.set_viewport_size({"width": width, "height": height})
    if mocked:
        session = {
            "providers": ["google"],
            "emailEnabled": False,
            "billingEnabled": False,
            "billingError": False,
            "billingSync": False,
            "profile": None,
            "provisional": False,
            "pending": None,
            "codeSentTo": "",
            "subscription": None,
        }
        profile_payload = {
            "name": "Анна Волкова",
            "phone": "+372 5550 1122",
            "telegram": "@anna_bdd",
            "email": "anna@example.org",
            "occupation": "Архитектор",
            "social": "https://example.org/anna",
        }

        def handle_member(route):
            req = route.request
            sub_path = req.url.split("/api/member/", 1)[1]
            if sub_path == "session" and req.method == "GET":
                return route.fulfill(json=session)
            if sub_path == "apply" and req.method == "POST":
                return route.fulfill(json={"accessCode": "BDD-CODE-2026"})
            if sub_path == "application/login" and req.method == "POST":
                session["profile"] = profile_payload
                session["provisional"] = True
                return route.fulfill(json={"ok": True})
            return route.fulfill(json={"ok": True})

        world.page.route("**/api/member/**", handle_member)


@step(r'the browser clock is fixed to "([^"]+)"')
def _fix_clock(world: BrowserWorld, match: re.Match[str]) -> None:
    iso = match.group(1)
    dt = datetime.fromisoformat(iso).astimezone(UTC)
    world.page.clock.set_fixed_time(dt)


@step(r'I visit "([^"]+)"')
def _visit_path(world: BrowserWorld, match: re.Match[str]) -> None:
    target = f"{world.base_url}{match.group(1)}"
    resp = world.page.goto(target, wait_until="networkidle")
    assert resp is not None and resp.status == 200


@step(r'the holiday layer is visible in phase "([^"]+)" with active canvas')
def _verify_holiday_layer(world: BrowserWorld, match: re.Match[str]) -> None:
    layer = world.page.locator(".holiday-layer")
    expect(layer).to_be_attached(timeout=10000)
    expect(layer).to_have_attribute("data-holiday-phase", match.group(1))
    expect(world.page.locator(".holiday-controls")).to_be_visible()
    expect(world.page.locator("html")).to_have_class(re.compile(r"holiday-active"))
    expect(world.page.locator("canvas.holiday-canvas")).to_be_visible()


@step(r"I click the holiday toggle button to (disable|enable) effects")
def _toggle_holiday(world: BrowserWorld, _match: re.Match[str]) -> None:
    btn = world.page.locator("button.holiday-toggle-btn")
    expect(btn).to_be_visible()
    btn.click()


@step(r'localStorage "([^"]+)" is "([^"]+)" and canvas is (removed|visible)')
def _verify_holiday_toggle_state(world: BrowserWorld, match: re.Match[str]) -> None:
    key, expected_val, canvas_state = match.group(1), match.group(2), match.group(3)
    actual = world.page.evaluate("(k) => window.localStorage.getItem(k)", key)
    assert actual == expected_val
    canvas = world.page.locator("canvas.holiday-canvas")
    if canvas_state == "removed":
        expect(canvas).to_have_count(0)
    else:
        expect(canvas).to_be_visible()


@step(r"upcoming events load and any category filter narrows and resets cleanly")
def _verify_upcoming_filter(world: BrowserWorld, _match: re.Match[str]) -> None:
    cards = world.page.locator(".event-list article.event-card")
    expect(cards.first).to_be_visible()
    initial_count = cards.count()
    assert initial_count >= 1
    select = world.page.locator("label.event-filter select")
    if select.count() > 0:
        expect(select).to_be_enabled()
        second_value = select.locator("option").nth(1).get_attribute("value") or ""
        if second_value:
            select.select_option(second_value)
            assert 1 <= cards.count() <= initial_count
            select.select_option("")
            expect(cards).to_have_count(initial_count)


@step(r"clicking a topic pill narrows archive groups and resetting restores all topics")
def _verify_archive_pills(world: BrowserWorld, _match: re.Match[str]) -> None:
    groups = world.page.locator(".archive-topic-group")
    expect(groups.first).to_be_visible()
    total_groups = groups.count()
    pills = world.page.locator(".topic-nav button.topic-pill")
    if pills.count() > 1:
        pills.nth(1).click()
        expect(groups).to_have_count(1)
        pills.nth(0).click()
        expect(groups).to_have_count(total_groups)


@step(r'I switch languages via the header switcher across "([^"]+)", "([^"]+)", "([^"]+)", and "([^"]+)"')
def _switch_languages(world: BrowserWorld, match: re.Match[str]) -> None:
    for lang in match.groups():
        link = world.page.locator(f'.lang-switcher a[lang="{lang}"]').first
        expect(link).to_be_visible()
        link.click()
        world.page.wait_for_load_state("networkidle")
        expect(world.page.locator(".hero-stage")).to_have_attribute("lang", lang)
        assert world.page.evaluate(
            "document.documentElement.scrollWidth <= document.documentElement.clientWidth"
        )


@step(r"each localized landing page sets the matching hero language cleanly")
def _noop_lang_ok(_world: BrowserWorld, _match: re.Match[str]) -> None:
    pass


@step(r'I submit the public membership form for "([^"]+)"')
def _submit_member_form(world: BrowserWorld, match: re.Match[str]) -> None:
    form = world.page.locator("form.member-form")
    expect(form).to_be_visible()
    form.locator('input[name="name"]').fill("Анна Волкова")
    form.locator('input[name="phone"]').fill("+372 5550 1122")
    form.locator('input[name="telegram"]').fill("@anna_bdd")
    form.locator('input[name="email"]').fill(match.group(1))
    form.locator('input[name="occupation"]').fill("Архитектор")
    form.locator('input[name="social"]').fill("https://example.org/anna")
    world.page.get_by_role("button", name="Отправить", exact=True).click()


@step(r'the secret access code card displays "([^"]+)"')
def _verify_secret_code(world: BrowserWorld, match: re.Match[str]) -> None:
    expect(world.page.locator(".member-secret code")).to_have_text(match.group(1))


@step(r"I submit the open-account form on the confirmation view")
def _submit_open_account(world: BrowserWorld, _match: re.Match[str]) -> None:
    world.page.get_by_role("button", name="Открыть анкету").click()


@step(r'the member cabinet opens with profile heading "([^"]+)"')
def _verify_cabinet_heading(world: BrowserWorld, match: re.Match[str]) -> None:
    expect(world.page.locator("h1")).to_have_text(match.group(1))


@step(r"the page has no horizontal overflow or page errors")
def _verify_clean_viewport(world: BrowserWorld, _match: re.Match[str]) -> None:
    assert world.page.evaluate(
        "document.documentElement.scrollWidth <= document.documentElement.clientWidth"
    )
    assert world.errors == []


SCENARIOS = parse_feature_scenarios()


def _run_step(world: BrowserWorld, text: str) -> None:
    for pattern, fn in STEP_PATTERNS:
        matched = pattern.match(text)
        if matched is not None:
            fn(world, matched)
            return
    raise AssertionError(f"Unmatched Gherkin step: {text!r}")


def test_browser_feature_has_no_unmatched_steps() -> None:
    assert len(SCENARIOS) == 5
    for sc in SCENARIOS:
        for step_text in sc.steps:
            assert any(p.match(step_text) for p, _ in STEP_PATTERNS), f"Missing step: {step_text}"


@pytest.mark.parametrize("scenario", SCENARIOS, ids=[sc.name for sc in SCENARIOS])
def test_browser_bdd_scenario(playwright_browser, base_url: str, scenario: GherkinScenario) -> None:
    page = playwright_browser.new_page(viewport={"width": 1280, "height": 900}, service_workers="block")
    world = BrowserWorld(page=page, base_url=base_url)
    page.on("pageerror", lambda err: world.errors.append(str(err)))
    try:
        for step_text in scenario.steps:
            _run_step(world, step_text)
    finally:
        page.close()
