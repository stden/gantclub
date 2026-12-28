import pytest
from playwright.sync_api import expect


@pytest.mark.parametrize("width", [320, 1280])
def test_member_directory(playwright_browser, isolated_admin_server, width):
    page = playwright_browser.new_page(viewport={"width": width, "height": 800})
    member = {
        "name": "Анна",
        "phone": "+372 000 000",
        "telegram": "@member",
        "email": "anna@example.org",
        "occupation": "<b>Дизайнер</b>",
        "social": "https://example.org/" + "a" * 75,
        "verified": True,
        "status": "active",
        "periodEnd": 1893456000,
        "updatedAt": 1797200000,
    }
    signup = dict(member, name="Борис", verified=False, status=None, periodEnd=None)
    first = {"page": 1, "pages": 2, "total": 2, "members": [member]}
    second = {**first, "page": 2, "members": [signup]}
    try:
        page.route("**/api/admin/members?page=1", lambda route: route.fulfill(json=first))
        page.route("**/api/admin/members?page=2", lambda route: route.fulfill(json=second))
        page.goto(f"{isolated_admin_server['url']}/admin/")
        page.fill("#login-username", isolated_admin_server["username"])
        page.fill("#login-password", isolated_admin_server["password"])
        page.click("#login-submit")
        page.fill("#f-title", "Черновик встречи")
        page.click("#btn-members-open")

        dialog = page.get_by_role("dialog", name="Анкеты")
        listing = dialog.locator("#members-list")
        expect(listing).to_contain_text("Почта подтверждена")
        expect(listing).to_contain_text("Активна до 1 янв. 2030 г.")
        expect(listing).to_contain_text(member["occupation"])
        expect(listing.locator("b")).to_have_count(0)
        expect(dialog.get_by_text("Назад")).to_be_disabled()
        for element in (dialog, listing):
            assert element.evaluate("(el) => el.scrollWidth <= el.clientWidth")
        dialog.get_by_text("Далее").click()
        expect(listing).to_contain_text("Заявка · почта не подтверждена")
        expect(listing).to_contain_text("Нет подписки")
        expect(dialog.get_by_text("Далее")).to_be_disabled()
        dialog.get_by_text("Назад").click()
        expect(listing).to_contain_text("Анна")

        page.route("**/api/admin/members?page=1", lambda route: route.fulfill(status=401, json={}), times=1)
        dialog.get_by_text("Обновить").click()
        expect(dialog.get_by_role("status")).to_contain_text("Не удалось загрузить")
        expect(listing).to_be_empty()
        dialog.get_by_text("Обновить").click()
        expect(listing).to_contain_text("Анна")
        page.keyboard.press("Escape")
        expect(dialog).to_be_hidden()
        expect(page.locator("#members-list")).to_be_empty()
        expect(page.locator("#f-title")).to_have_value("Черновик встречи")

        empty = {"page": 1, "pages": 1, "total": 0, "members": []}
        page.route("**/api/admin/members?page=1", lambda route: route.fulfill(json=empty), times=1)
        page.click("#btn-members-open")
        expect(dialog.get_by_role("status")).to_have_text("Анкет пока нет")
        expect(dialog.locator("#members-pages")).to_be_hidden()
        dialog.get_by_text("Закрыть").click()
        expect(dialog).to_be_hidden()
    finally:
        page.close()
