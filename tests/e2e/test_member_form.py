import pytest
from playwright.sync_api import expect

PROFILE = {
    "name": "Анна Волкова",
    "phone": "+372 000 000",
    "telegram": "@member_test",
    "email": "anna@example.org",
    "occupation": "Архитектура",
    "social": "https://example.org/anna",
}
ACCESS = "example-test-access-22"
GOOGLE_AUTH_URL = "https://accounts.google.com/o/oauth2/v2/auth?state=test-state"


@pytest.fixture(params=[320, 1280], ids=["mobile", "desktop"])
def member_page(playwright_browser, request):
    page = playwright_browser.new_page(viewport={"width": request.param, "height": 850}, service_workers="block")
    session = {
        "providers": [], "emailEnabled": False, "billingEnabled": False, "billingError": False, "billingSync": False,
        "profile": None, "provisional": False, "pending": None, "codeSentTo": "", "subscription": None,
    }
    posts = []
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def member_api(route):
        req = route.request
        path = req.url.split("/api/member/", 1)[1]
        if path == "metrics":
            return route.fulfill(status=204)
        if path == "session" and req.method == "GET":
            return route.fulfill(json=session)
        if req.method != "POST":
            return route.abort()
        posts.append((path, req.post_data_json))
        if path == "auth/google":
            return route.fulfill(json={"url": GOOGLE_AUTH_URL})
        if path == "checkout":
            step = "payment&email=anna%40example.org" if session["profile"] else "contacts"
            return route.fulfill(json={"url": "https://fienta.com/example?ticket=42&step=" + step})
        if path == "refresh":
            return route.fulfill(json=session)
        if path == "apply":
            return route.fulfill(json={"accessCode": ACCESS})
        if path in ("application/login", "email/verify"):
            session.update(profile=PROFILE, provisional=path == "application/login")
        elif path == "profile":
            return route.fulfill(json={"profile": req.post_data_json})
        elif path != "email/start":
            return route.abort()
        return route.fulfill(json={"ok": True})

    page.route("**/api/member/**", member_api)
    try:
        yield page, session, posts
        assert errors == []
    finally:
        page.close()


def assert_fits(page):
    assert page.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")
    assert page.locator(".membership").evaluate("(el) => el.scrollWidth <= el.clientWidth")


def test_public_application_and_personal_code(member_page, base_url):
    page, _, posts = member_page
    page.goto(f"{base_url}/account/")
    expect(page.locator("h1")).to_have_text("Заявка на участие в GANT Club")
    expect(page.locator(".member-price")).to_contain_text("45 € за год")
    expect(page.locator(".member-billing")).to_contain_text("Приоритетная посадка")
    send = page.get_by_role("button", name="Отправить", exact=True)
    expect(send).to_be_enabled()
    assert_fits(page)
    fields = page.locator(".member-form input")
    assert fields.evaluate_all("(els) => els.map(el => el.name)") == list(PROFILE)
    assert fields.evaluate_all("(els) => els.filter(el => el.required).map(el => el.name)") == [
        "name", "phone", "email", "occupation",
    ]
    expect(page.locator('input[name="phone"]')).to_have_attribute("type", "tel")
    expect(page.locator('input[name="email"]')).to_have_attribute("type", "email")
    send.click()
    expect(page.locator('input[name="name"]')).to_be_focused()
    assert not posts
    for field, value in PROFILE.items():
        page.locator(f'input[name="{field}"]').fill(value)
    send.click()
    expect(page.locator(".member-secret code")).to_have_text(ACCESS)
    assert posts == [("apply", PROFILE)]
    assert_fits(page)

    page.get_by_role("button", name="Открыть анкету").click()
    expect(page.locator("h1")).to_have_text("Личный кабинет")
    assert posts[-1] == ("application/login", {"email": PROFILE["email"], "accessCode": ACCESS})
    expect(page.locator('input[name="email"]')).not_to_be_editable()
    expect(page.locator('input[name="name"]')).to_have_value(PROFILE["name"])
    expect(page.locator(".membership")).not_to_contain_text(ACCESS)
    page.locator('input[name="occupation"]').fill("Дизайн")
    page.get_by_role("button", name="Сохранить анкету").click()
    expect(page.get_by_role("status")).to_have_text("Анкета сохранена.")
    assert posts[-1] == ("profile", dict(PROFILE, occupation="Дизайн"))


def test_login_and_email_code(member_page, base_url):
    page, session, posts = member_page
    session.update(emailEnabled=True, billingEnabled=True, providers=["google", "facebook", "telegram"])
    page.goto(f"{base_url}/account/")
    page.get_by_role("button", name="Войти в кабинет").click()
    expect(page.locator("h1")).to_have_text("Вход в GANT Club")
    for provider in ("Google (Gmail)", "Facebook", "Telegram"):
        expect(page.get_by_role("button", name=f"Войти через {provider}")).to_be_enabled()
    assert_fits(page)
    page.get_by_role("button", name="У меня есть личный код анкеты").click()
    expect(page.locator('input[name="accessCode"]')).to_have_attribute("type", "password")
    page.get_by_role("button", name="Войти по коду из письма").click()
    email = page.locator('input[name="email"]')
    expect(email).to_have_attribute("type", "email")
    email.fill("not-an-email")
    page.get_by_role("button", name="Получить код").click()
    assert email.evaluate("(el) => el.validity.typeMismatch")
    assert not posts
    email.fill(PROFILE["email"])
    page.get_by_role("button", name="Получить код").click()
    code = page.locator('input[name="code"]')
    expect(code).to_be_visible()
    assert posts == [("email/start", {"email": PROFILE["email"]})]
    assert code.evaluate("(el) => el.type") == "text"
    expect(code).to_have_attribute("pattern", "[0-9]{6}")
    expect(code).to_have_attribute("autocomplete", "one-time-code")
    expect(code).to_have_attribute("inputmode", "numeric")
    assert_fits(page)
    confirm = page.get_by_role("button", name="Подтвердить", exact=True)
    code.fill("12345a")
    confirm.click()
    assert code.evaluate("(el) => el.validity.patternMismatch")
    assert len(posts) == 1
    code.fill("012345")
    confirm.click()
    expect(page.locator("h1")).to_have_text("Личный кабинет")
    assert posts[-1] == ("email/verify", {"code": "012345"})
    expect(page.get_by_role("button", name="Оплатить на Fienta")).to_be_enabled()
    assert_fits(page)


def test_google_login_can_be_retried_after_cancellation(member_page, base_url):
    page, session, posts = member_page
    session.update(providers=["google"])
    page.route("https://accounts.google.com/**", lambda route: route.fulfill(body="Google", content_type="text/html"))
    page.goto(f"{base_url}/account/?login")
    google = page.get_by_role("button", name="Войти через Google")
    expect(google).to_be_enabled()
    google.click()
    expect(page).to_have_url(GOOGLE_AUTH_URL)
    assert posts == [("auth/google", {})]

    page.goto(f"{base_url}/account/?auth=cancel")
    expect(page.get_by_role("status")).to_have_text("Вход отменён.")
    expect(google).to_be_enabled()
    google.click()
    expect(page).to_have_url(GOOGLE_AUTH_URL)
    assert posts == [("auth/google", {})] * 2

    # The successful callback redirects to /account/ with a new member session.
    session.update(profile=PROFILE)
    page.goto(f"{base_url}/account/")
    expect(page.locator("h1")).to_have_text("Личный кабинет")
    email = page.locator('input[name="email"]')
    expect(email).to_have_value(PROFILE["email"])
    expect(email).not_to_be_editable()
    expect(page.get_by_role("button", name="Выйти")).to_be_enabled()
    assert_fits(page)


def test_google_registration_from_application_form(member_page, base_url):
    page, session, posts = member_page
    session.update(providers=["google"])
    page.route("https://accounts.google.com/**", lambda route: route.fulfill(body="Google", content_type="text/html"))
    page.goto(f"{base_url}/account/")
    expect(page.locator("h1")).to_have_text("Заявка на участие в GANT Club")
    register_btn = page.get_by_role("button", name="Зарегистрироваться через Google (Gmail)")
    expect(register_btn).to_be_visible()
    expect(register_btn).to_be_enabled()
    assert_fits(page)
    register_btn.click()
    expect(page).to_have_url(GOOGLE_AUTH_URL)
    assert posts == [("auth/google", {})]

    session.update(profile=PROFILE)
    page.goto(f"{base_url}/account/")
    expect(page.locator("h1")).to_have_text("Личный кабинет")
    email = page.locator('input[name="email"]')
    expect(email).to_have_value(PROFILE["email"])
    expect(email).not_to_be_editable()
    assert_fits(page)


def test_buy_membership_without_login(member_page, base_url):
    page, session, posts = member_page
    session.update(billingEnabled=True)
    page.route("https://fienta.com/**", lambda route: route.fulfill(body="Fienta", content_type="text/html"))
    page.goto(f"{base_url}/account/")
    expect(page.locator(".member-billing")).to_contain_text("тот же email")
    checkout = page.get_by_role("button", name="Оплатить на Fienta")
    expect(checkout).to_be_enabled()
    assert_fits(page)
    page.locator('input[name="name"]').fill("Анна")
    page.once("dialog", lambda dialog: dialog.dismiss())
    checkout.click()
    expect(page.locator('input[name="name"]')).to_have_value("Анна")
    assert not posts
    page.locator('input[name="name"]').clear()
    checkout.click()
    expect(page).to_have_url("https://fienta.com/example?ticket=42&step=contacts")
    assert posts == [("checkout", {})]


def test_fienta_renewal_and_refresh(member_page, base_url):
    page, session, posts = member_page
    session.update(billingEnabled=True, billingSync=True, profile=PROFILE)
    page.goto(f"{base_url}/account/")
    billing = page.locator(".member-billing")
    expect(billing).to_contain_text("Передадим в Fienta ваш email")
    refresh = page.get_by_role("button", name="Проверить оплату")
    session["subscription"] = {"status": "active", "periodEnd": 1893456000, "canRenew": False}
    refresh.click()
    expect(billing).to_contain_text("Карта действует до 1 января 2030")
    expect(billing).to_contain_text("за 7 дней")
    expect(billing.get_by_role("button", name="на Fienta")).to_have_count(0)
    expect(page.get_by_role("status")).to_have_text("Карта активна.")
    session["subscription"]["canRenew"] = True
    refresh.click()
    renew = page.get_by_role("button", name="Продлить на Fienta")
    expect(renew).to_be_enabled()
    session["subscription"]["status"] = "expired"
    refresh.click()
    expect(billing).to_contain_text("Срок действия карты истёк")
    expect(renew).to_be_enabled()
    assert_fits(page)
    session["billingError"] = True
    refresh.click()
    expect(billing).to_contain_text("Не удалось проверить данные Fienta")
    expect(renew).to_have_count(0)
    assert posts == [("refresh", {})] * 4


def test_checkout_immediately_after_application(member_page, base_url):
    page, session, posts = member_page
    session.update(billingEnabled=True)
    page.route("https://fienta.com/**", lambda route: route.fulfill(body="Fienta", content_type="text/html"))
    page.goto(f"{base_url}/account/")
    for field, value in PROFILE.items():
        page.locator(f'input[name="{field}"]').fill(value)
    page.get_by_role("button", name="Отправить", exact=True).click()
    expect(page.locator(".member-secret code")).to_have_text(ACCESS)
    expect(page.get_by_role("button", name="Открыть анкету")).to_be_enabled()
    assert_fits(page)
    page.get_by_role("button", name="Оплатить на Fienta").click()
    expect(page).to_have_url("https://fienta.com/example?ticket=42&step=payment&email=anna%40example.org")
    assert posts == [
        ("apply", PROFILE), ("application/login", {"email": PROFILE["email"], "accessCode": ACCESS}), ("checkout", {})
    ]
