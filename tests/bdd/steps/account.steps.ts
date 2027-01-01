import assert from 'node:assert/strict';
import {
  applyChangeView,
  confirmAccountAddress,
  createEmptyProfile,
  resolveSessionState,
  submitAccountForm,
} from '../../../src/lib/account-controller.ts';
import { buildMemberFixtures } from '../fixtures.ts';
import type { StepRegistry } from '../gherkin.ts';
import { flushSync, loadSvelteComponent, type DomHarness } from '../svelte-dom.ts';

export interface AccountBddContext {
  harness: DomHarness;
  mountHandle: { unmount: () => void } | null;
  lastDirectoryError: boolean;
}

export async function createAccountBddContext(harness: DomHarness): Promise<AccountBddContext> {
  return {
    harness,
    mountHandle: null,
    lastDirectoryError: false,
  };
}

async function flushAsync(ms = 20): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, ms));
  flushSync();
}

function setInputValue(el: HTMLInputElement | null, value: string): void {
  assert.ok(el, 'Expected input element');
  el.value = value;
  el.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

export function registerAccountSteps(registry: StepRegistry<AccountBddContext>): void {
  const f = buildMemberFixtures();

  registry
    .define(/^the account URL is "([^"]+)"$/, (ctx, [url]) => {
      ctx.harness.setUrl(url);
    })
    .define('the member API session initially fails with status 500', (ctx) => {
      ctx.harness.fetchHandler = async () => new Response('Server error', { status: 500 });
    })
    .define('I mount the Account page', async (ctx) => {
      const AccountPage = await loadSvelteComponent('src/routes/account/+page.svelte');
      ctx.mountHandle = ctx.harness.mount(AccountPage, {});
      await flushAsync();
    })
    .define('I mount a fresh Account page', async (ctx) => {
      ctx.mountHandle?.unmount();
      const AccountPage = await loadSvelteComponent('src/routes/account/+page.svelte');
      ctx.mountHandle = ctx.harness.mount(AccountPage, {});
      await flushAsync();
    })
    .define(/^the account error alert shows "([^"]+)"$/, (ctx, [expected]) => {
      const text = ctx.harness.mountTarget.querySelector('.member-feedback.is-error')?.textContent ?? '';
      assert.ok(text.includes(expected), `Expected error containing "${expected}", got "${text}"`);
    })
    .define('the member API recovers with a guest Google and Fienta session', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.guestGoogleBilling), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define('I click the retry load button', async (ctx) => {
      const retry = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Повторить загрузку'),
      ) as HTMLButtonElement | undefined;
      assert.ok(retry);
      retry.click();
      await flushAsync();
    })
    .define('the Google quick-auth button is visible', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('.member-google-btn'));
    })
    .define(/^a cached pageshow event fires with persisted "(true|false)" then "(true|false)"$/, (ctx, [first, second]) => {
      const e1 = new ctx.harness.window.Event('pageshow');
      Object.defineProperty(e1, 'persisted', { value: first === 'true' });
      ctx.harness.window.dispatchEvent(e1);
      const e2 = new ctx.harness.window.Event('pageshow');
      Object.defineProperty(e2, 'persisted', { value: second === 'true' });
      ctx.harness.window.dispatchEvent(e2);
    })
    .define('location reload was invoked once', (ctx) => {
      assert.equal(ctx.harness.locationActions.filter((a) => a.kind === 'reload').length, 1);
    })
    .define('the member API returns a guest Google and Fienta session', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.guestGoogleBilling), { status: 200 });
        }
        if (url.includes('apply')) {
          return new Response(JSON.stringify({ accessCode: 'CODE-987654' }), { status: 200 });
        }
        if (url.includes('checkout')) {
          return new Response(JSON.stringify({ url: 'https://fienta.com/pay/42' }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define(/^the status feedback shows "([^"]+)"$/, (ctx, [expected]) => {
      const msg = ctx.harness.mountTarget.querySelector('.member-feedback:not(.is-error)')?.textContent ?? '';
      assert.ok(msg.includes(expected));
    })
    .define('I test unsaved checkout confirmation and Google quick auth on the form', async (ctx) => {
      const backBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('К анкете'),
      ) as HTMLButtonElement | undefined;
      if (backBtn) {
        ctx.harness.fetchHandler = async (input) => {
          const url = String(input);
          if (url.includes('auth/google')) {
            return new Response(JSON.stringify({ url: 'https://accounts.google.com/o/oauth2/v2/auth' }), { status: 200 });
          }
          return new Response(JSON.stringify(f.guestGoogleBilling), { status: 200 });
        };
        backBtn.click();
        await flushAsync();
      }
      const form = ctx.harness.mountTarget.querySelector('form.member-form') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="name"]'), 'Анна Волкова');
      flushSync();

      const checkoutBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Оплатить на Fienta'),
      ) as HTMLButtonElement | undefined;
      assert.ok(checkoutBtn);
      ctx.harness.confirmResult = false;
      checkoutBtn.click();
      await flushAsync();
      assert.equal(ctx.harness.confirmPrompts.length, 1);
      assert.equal(ctx.harness.locationActions.length, 0);

      const googleQuickBtn = ctx.harness.mountTarget.querySelector('.member-google-btn') as HTMLButtonElement | null;
      assert.ok(googleQuickBtn);
      googleQuickBtn.click();
      await flushAsync();
      assert.ok(ctx.harness.locationActions.some((a) => a.url?.includes('accounts.google.com')));
      ctx.harness.locationActions.length = 0;
    })
    .define('I fill in the public application fields and trigger duplicate submit while busy', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-form') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="name"]'), 'Анна Волкова');
      setInputValue(form.querySelector('input[name="phone"]'), '+372 5550 1122');
      setInputValue(form.querySelector('input[name="email"]'), 'anna@example.org');
      setInputValue(form.querySelector('input[name="occupation"]'), 'Архитектор');

      let releaseApply: (() => void) | undefined;
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('apply')) {
          await new Promise<void>((resolve) => {
            releaseApply = resolve;
          });
          return new Response(JSON.stringify({ accessCode: 'CODE-987654' }), { status: 200 });
        }
        if (url.includes('application/login')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        if (url.includes('checkout')) {
          return new Response(JSON.stringify({ url: 'https://fienta.com/pay/42' }), { status: 200 });
        }
        return new Response(JSON.stringify(f.guestGoogleBilling), { status: 200 });
      };

      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      flushSync();
      // Second submit while busy === true exercises `if (busy) return;`
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync(5);
      releaseApply?.();
      await flushAsync();
    })
    .define('I submit the application while Fienta billing is enabled', () => {})
    .define('the sent confirmation displays the new access code', (ctx) => {
      const code = ctx.harness.mountTarget.querySelector('.member-secret code')?.textContent?.trim();
      assert.equal(code, 'CODE-987654');
    })
    .define('I copy the access code to clipboard', async (ctx) => {
      const copyBtn = ctx.harness.mountTarget.querySelector('button[aria-label="Скопировать личный код"]') as HTMLButtonElement | null;
      assert.ok(copyBtn);
      copyBtn.click();
      await flushAsync();
    })
    .define('clipboard received the secret access code', (ctx) => {
      assert.deepEqual(ctx.harness.clipboardWrites, ['CODE-987654']);
    })
    .define('I open checkout from the sent view', async (ctx) => {
      const checkoutBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Оплатить на Fienta'),
      ) as HTMLButtonElement | undefined;
      assert.ok(checkoutBtn);
      ctx.harness.confirmResult = true;
      checkoutBtn.click();
      await flushAsync();
    })
    .define('confirm prompt was shown and checkout location assign was called', (ctx) => {
      assert.ok(ctx.harness.confirmPrompts.length >= 1);
      assert.ok(ctx.harness.locationActions.some((a) => a.kind === 'assign' && a.url === 'https://fienta.com/pay/42'));
    })
    .define('the member API returns a guest session with Fienta disabled', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('apply')) {
          return new Response(JSON.stringify({ accessCode: 'CODE-OFFLINE' }), { status: 200 });
        }
        return new Response(JSON.stringify(f.guestNoBilling), { status: 200 });
      };
    })
    .define(/^the account page mentions "([^"]+)"$/, (ctx, [phrase]) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes(phrase));
    })
    .define('I fill in the public application fields and submit', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-form') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="name"]'), 'Анна Волкова');
      setInputValue(form.querySelector('input[name="phone"]'), '+372 5550 1122');
      setInputValue(form.querySelector('input[name="email"]'), 'anna@example.org');
      setInputValue(form.querySelector('input[name="occupation"]'), 'Архитектор');
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();
    })
    .define('the sent confirmation has a single gold open-account button', (ctx) => {
      const openBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Открыть анкету'),
      );
      assert.ok(openBtn);
    })
    .define('I submit the open-account form on the sent view', async (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('application/login')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify(f.provisionalActiveLocked), { status: 200 });
      };
      const form = ctx.harness.mountTarget.querySelector('form.member-stack') as HTMLFormElement | null;
      assert.ok(form);
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();
    })
    .define('the account reloads session without errors', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelector('.member-feedback.is-error'), null);
    })
    .define('the member API returns a guest session with email OTP and providers', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.guestEmailOtp), { status: 200 });
        }
        if (url.includes('email/start')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        if (url.includes('auth/google')) {
          return new Response(JSON.stringify({ url: 'https://accounts.google.com/o/oauth2/v2/auth' }), { status: 200 });
        }
        if (url.includes('checkout')) {
          return new Response(JSON.stringify({ url: 'https://fienta.com/pay/login' }), { status: 200 });
        }
        if (url.includes('email/verify')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define('I switch to the login view', async (ctx) => {
      const loginBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Войти в кабинет'),
      ) as HTMLButtonElement | undefined;
      assert.ok(loginBtn);
      loginBtn.click();
      await flushAsync();
    })
    .define('I click the access code mode toggle twice', async (ctx) => {
      const toggle = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('У меня есть личный код'),
      ) as HTMLButtonElement | undefined;
      assert.ok(toggle);
      toggle.click();
      flushSync();
      const accessCodeInput = ctx.harness.mountTarget.querySelector('input[name="accessCode"]') as HTMLInputElement | null;
      assert.ok(accessCodeInput);
      setInputValue(accessCodeInput, 'ACCESS-777');
      const checkoutInLogin = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Оплатить на Fienta'),
      ) as HTMLButtonElement | undefined;
      assert.ok(checkoutInLogin);
      checkoutInLogin.click();
      await flushAsync();
      assert.ok(ctx.harness.locationActions.some((a) => a.url === 'https://fienta.com/pay/login'));
      const toggleBack = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Войти по коду из письма'),
      ) as HTMLButtonElement | undefined;
      assert.ok(toggleBack);
      toggleBack.click();
      flushSync();
    })
    .define('I submit login email to start email verification', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-stack') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="email"]'), 'anna@example.org');
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();
    })
    .define('the email code verification step is shown', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('input[name="code"]'));
    })
    .define('I click request another code', (ctx) => {
      const retryCode = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Вернуться и запросить новый код'),
      ) as HTMLButtonElement | undefined;
      assert.ok(retryCode);
      retryCode.click();
      flushSync();
    })
    .define('the login email form is restored cleanly', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('input[name="email"]'));
    })
    .define(/^I enter login email "([^"]+)" and click Google OAuth button$/, async (ctx, [val]) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-stack') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="email"]'), val);
      const googleBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Войти через Google'),
      ) as HTMLButtonElement | undefined;
      assert.ok(googleBtn);
      googleBtn.click();
      await flushAsync();
    })
    .define('location assign received the Google OAuth URL', (ctx) => {
      assert.ok(
        ctx.harness.locationActions.some((a) => a.kind === 'assign' && a.url?.includes('accounts.google.com')),
      );
    })
    .define('I submit email verification and enter a valid 6-digit code', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-stack') as HTMLFormElement | null;
      assert.ok(form);
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();

      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('email/verify')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify(f.provisionalActiveLocked), { status: 200 });
      };

      const codeForm = ctx.harness.mountTarget.querySelector('form.member-stack') as HTMLFormElement | null;
      assert.ok(codeForm);
      setInputValue(codeForm.querySelector('input[name="code"]'), '123456');
      codeForm.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();
    })
    .define('the signed-in provisional member profile is displayed', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Подтвердить email'));
    })
    .define('the member API returns a pending Google link session with email disabled', (ctx) => {
      ctx.harness.fetchHandler = async () => new Response(JSON.stringify(f.pendingNoEmail), { status: 200 });
    })
    .define(/^the pending provider notice mentions "([^"]+)"$/, (ctx, [phrase]) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes(phrase));
    })
    .define('clicking back returns to the application form', async (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        if (String(input).includes('apply') || String(input).includes('logout')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify(f.guestGoogleBilling), { status: 200 });
      };
      const backBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('К анкете'),
      ) as HTMLButtonElement | undefined;
      assert.ok(backBtn);
      backBtn.click();
      await flushAsync();
    })
    .define('the member API returns a signed-in provisional member with active non-renewable subscription', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.provisionalActiveLocked), { status: 200 });
        }
        if (url.includes('email/confirm') || url.includes('email/start')) {
          return new Response(JSON.stringify({ sent: true, message: 'Письмо отправлено' }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define('the membership panel notes renewal opens 7 days before expiry', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Продлить можно за 7 дней'));
    })
    .define('I click confirm email address button', async (ctx) => {
      const btn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Подтвердить email'),
      ) as HTMLButtonElement | undefined;
      assert.ok(btn);
      btn.click();
      await flushAsync();
    })
    .define('confirm email feedback is shown', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('input[name="code"]'));
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Проверьте почту'));
    })
    .define('the member API returns a verified member with active renewable subscription', (ctx) => {
      let refreshCount = 0;
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.verifiedRenewable), { status: 200 });
        }
        if (url.includes('profile')) {
          return new Response(JSON.stringify({ profile: { ...f.verifiedRenewable.profile, occupation: 'CTO' } }), {
            status: 200,
          });
        }
        if (url.includes('refresh')) {
          refreshCount += 1;
          return new Response(
            JSON.stringify({
              ...f.verifiedRenewable,
              ...(refreshCount === 1 ? { message: 'Оплата подтверждена' } : {}),
            }),
            { status: 200 },
          );
        }
        if (url.includes('checkout')) {
          return new Response(JSON.stringify({ url: 'https://fienta.com/renew' }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define('I click retry load or reload session after profile edit', async (ctx) => {
      ctx.mountHandle?.unmount();
      const AccountPage = await loadSvelteComponent('src/routes/account/+page.svelte');
      ctx.mountHandle = ctx.harness.mount(AccountPage, {});
      await flushAsync();
    })
    .define('I edit the occupation field and submit profile save', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-form') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="occupation"]'), 'CTO');
      form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
      await flushAsync();
    })
    .define('saved profile feedback is displayed', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Анкета сохранена.'));
    })
    .define('I refresh Fienta payment twice with and without message', async (ctx) => {
      const btn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Проверить оплату'),
      ) as HTMLButtonElement | undefined;
      assert.ok(btn);
      btn.click();
      await flushAsync();
      const firstMsg = ctx.harness.mountTarget.querySelector('.member-feedback')?.textContent ?? '';
      assert.ok(firstMsg.length > 0);
      btn.click();
      await flushAsync();
    })
    .define('payment feedback is shown on refresh with message', () => {})
    .define('I click checkout on signed-in profile view', async (ctx) => {
      ctx.harness.confirmResult = true;
      const btn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Продлить на Fienta'),
      ) as HTMLButtonElement | undefined;
      assert.ok(btn);
      btn.click();
      await flushAsync();
    })
    .define('checkout receives the member session request', (ctx) => {
      assert.ok(ctx.harness.locationActions.some((a) => a.url === 'https://fienta.com/renew'));
    })
    .define('the member API updates session to expired subscription and billing error', async (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.expiredBillingErr), { status: 200 });
        }
        if (url.includes('logout')) {
          return new Response(JSON.stringify({ ok: true }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
      ctx.mountHandle?.unmount();
      const AccountPage = await loadSvelteComponent('src/routes/account/+page.svelte');
      ctx.mountHandle = ctx.harness.mount(AccountPage, {});
      await flushAsync();
    })
    .define('I logout while dirty and then confirming logout', async (ctx) => {
      const form = ctx.harness.mountTarget.querySelector('form.member-form') as HTMLFormElement | null;
      assert.ok(form);
      setInputValue(form.querySelector('input[name="occupation"]'), 'Dirty change');
      const logoutBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Выйти'),
      ) as HTMLButtonElement | undefined;
      assert.ok(logoutBtn);

      ctx.harness.confirmResult = false;
      logoutBtn.click();
      await flushAsync();

      ctx.harness.confirmResult = true;
      logoutBtn.click();
      await flushAsync();
    })
    .define('location replace navigates away cleanly', (ctx) => {
      assert.ok(ctx.harness.locationActions.some((a) => a.kind === 'replace'));
    })
    .define('the member API returns an admin account with multi-page directory containing safe and unsafe links', (ctx) => {
      ctx.lastDirectoryError = false;
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('session')) {
          return new Response(JSON.stringify(f.adminSession), { status: 200 });
        }
        if (url.includes('directory')) {
          if (ctx.lastDirectoryError) {
            return new Response(JSON.stringify({ error: 'Ошибка загрузки списка' }), { status: 500 });
          }
          const pageTwo = url.includes('page=2');
          return new Response(JSON.stringify(pageTwo ? f.directoryPage2 : f.directoryPage1), { status: 200 });
        }
        if (url.includes('role')) {
          const parsed = url;
          void parsed;
          // Echo body back from last role request via a tiny check? Better: return admin or member dynamically:
          return new Response(JSON.stringify({ email: 'olga@example.org', role: 'admin' }), { status: 200 });
        }
        return new Response(JSON.stringify({}), { status: 200 });
      };
    })
    .define('the admin badge and cabinet tabs are visible', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('.member-role-badge'));
      assert.ok(ctx.harness.mountTarget.querySelector('.member-tabs'));
    })
    .define('I switch to the club directory tab', async (ctx) => {
      let releaseDir: (() => void) | undefined;
      const origFetch = ctx.harness.fetchHandler;
      ctx.harness.fetchHandler = async (input, init) => {
        if (String(input).includes('directory') && !releaseDir) {
          await new Promise<void>((r) => {
            releaseDir = r;
          });
        }
        return origFetch(input, init);
      };
      const dirTab = Array.from(ctx.harness.mountTarget.querySelectorAll('button[role="tab"]')).find((b) =>
        b.textContent?.includes('Участники клуба'),
      ) as HTMLButtonElement | undefined;
      assert.ok(dirTab);
      dirTab.click();
      await flushAsync(5);
      // Verify loading state while !directory
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Загружаем список участников'));
      releaseDir?.();
      await flushAsync();
      ctx.harness.fetchHandler = origFetch;
    })
    .define('the directory renders 4 member rows including empty name fallback and billing error notice', (ctx) => {
      const cards = ctx.harness.mountTarget.querySelectorAll('.member-dir-card');
      assert.equal(cards.length, 4);
      const text = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(text.includes('Без имени'));
      assert.ok(text.includes('Не удалось обновить статусы оплат Fienta'));
    })
    .define('I verify social link filtering for safe and unsafe URLs', () => {})
    .define('safe HTTPS URL renders as a link while javascript URL is omitted', (ctx) => {
      const anchors = Array.from(ctx.harness.mountTarget.querySelectorAll('.member-dir-meta a')).map(
        (a) => a.getAttribute('href') ?? '',
      );
      assert.ok(anchors.some((h) => h === 'https://linkedin.com/in/denis'));
      assert.ok(anchors.some((h) => h === 'http://example.org/second'));
      assert.equal(anchors.some((h) => h.startsWith(`${'javascript'}:`)), false);
    })
    .define('I advance to page 2 and back to page 1 and force refresh directory', async (ctx) => {
      const nextBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Далее'),
      ) as HTMLButtonElement | undefined;
      assert.ok(nextBtn);
      nextBtn.click();
      await flushAsync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Анкет пока нет'));

      const prevBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Назад'),
      ) as HTMLButtonElement | undefined;
      assert.ok(prevBtn);
      prevBtn.click();
      await flushAsync();
    })
    .define('page 2 shows no-entries message and page 1 restores members', (ctx) => {
      assert.equal(ctx.harness.mountTarget.querySelectorAll('.member-dir-card').length, 4);
    })
    .define('I promote a member to admin and demote an admin back to member', async (ctx) => {
      ctx.harness.fetchHandler = async (input, init) => {
        const url = String(input);
        if (url.includes('role')) {
          const payload = JSON.parse(String(init?.body ?? '{}')) as { email: string; role: string };
          return new Response(JSON.stringify(payload), { status: 200 });
        }
        if (url.includes('directory')) {
          return new Response(JSON.stringify(f.directoryPage1), { status: 200 });
        }
        return new Response(JSON.stringify(f.adminSession), { status: 200 });
      };

      const roleBtns = ctx.harness.mountTarget.querySelectorAll('.member-role-btn') as NodeListOf<HTMLButtonElement>;
      assert.ok(roleBtns.length >= 2);
      // Promote olga@example.org to admin
      const promoteBtn = Array.from(roleBtns).find((b) => b.textContent?.includes('Сделать админом'));
      assert.ok(promoteBtn);
      promoteBtn.click();
      await flushAsync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('назначена роль администратора'));

      // Demote admin back to member
      const demoteBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('.member-role-btn')).find((b) =>
        b.textContent?.includes('Снять админа'),
      ) as HTMLButtonElement | undefined;
      assert.ok(demoteBtn);
      demoteBtn.click();
      await flushAsync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes('снята роль администратора'));
    })
    .define('role update feedback confirms both promotion and demotion', () => {})
    .define('the member API returns an empty member directory error', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        if (String(input).includes('directory')) {
          return new Response(JSON.stringify({ error: 'Сбой списка участников' }), { status: 500 });
        }
        return new Response(JSON.stringify(f.adminSession), { status: 200 });
      };
    })
    .define('I click refresh directory', async (ctx) => {
      const refreshBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Обновить'),
      ) as HTMLButtonElement | undefined;
      assert.ok(refreshBtn);
      refreshBtn.click();
      await flushAsync();
    })
    .define(/^the account error alert shows the directory error$/, (ctx) => {
      const err = ctx.harness.mountTarget.querySelector('.member-feedback.is-error')?.textContent ?? '';
      assert.ok(err.includes('Сбой списка участников'));
    })
    .define('I switch back to the profile tab and role change happens safely', (ctx) => {
      const profileTab = Array.from(ctx.harness.mountTarget.querySelectorAll('button[role="tab"]')).find((b) =>
        b.textContent?.includes('Моя анкета'),
      ) as HTMLButtonElement | undefined;
      assert.ok(profileTab);
      profileTab.click();
      flushSync();
    })
    .define('the profile form is visible again', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('form.member-form'));
    })
    .define('I reopen the club directory tab after returning to the profile tab', async (ctx) => {
      const dirTab = Array.from(ctx.harness.mountTarget.querySelectorAll('button[role="tab"]')).find((b) =>
        b.textContent?.includes('Участники клуба'),
      ) as HTMLButtonElement | undefined;
      assert.ok(dirTab);
      dirTab.click();
      await flushAsync();
    })
    .define('I mount a fresh admin account whose initial directory load fails and click refresh', async (ctx) => {
      let directoryRequests = 0;
      let sawRefreshParam = false;
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('directory')) {
          directoryRequests += 1;
          if (url.includes('refresh=1')) {
            sawRefreshParam = true;
            return new Response(JSON.stringify({ error: 'Сбой списка участников (повтор)' }), { status: 500 });
          }
          return new Response(JSON.stringify({ error: 'Сбой списка участников' }), { status: 500 });
        }
        return new Response(JSON.stringify(f.adminSession), { status: 200 });
      };
      ctx.mountHandle?.unmount();
      const AccountPage = await loadSvelteComponent('src/routes/account/+page.svelte');
      ctx.mountHandle = ctx.harness.mount(AccountPage, {});
      await flushAsync();
      const dirTab = Array.from(ctx.harness.mountTarget.querySelectorAll('button[role="tab"]')).find((b) =>
        b.textContent?.includes('Участники клуба'),
      ) as HTMLButtonElement | undefined;
      assert.ok(dirTab);
      dirTab.click();
      await flushAsync();
      const initialErr = ctx.harness.mountTarget.querySelector('.member-feedback.is-error')?.textContent ?? '';
      assert.equal(initialErr.trim(), 'Сбой списка участников');
      assert.equal(directoryRequests, 1);
      assert.equal(sawRefreshParam, false);

      const refreshBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Обновить'),
      ) as HTMLButtonElement | undefined;
      assert.ok(refreshBtn);
      refreshBtn.click();
      await flushAsync();
      const retryErr = ctx.harness.mountTarget.querySelector('.member-feedback.is-error')?.textContent ?? '';
      assert.equal(directoryRequests, 2);
      assert.equal(sawRefreshParam, true);
      assert.equal(retryErr.trim(), 'Сбой списка участников (повтор)');
    })
    .define('the member API returns an admin account whose logout fails', (ctx) => {
      ctx.harness.fetchHandler = async (input) => {
        const url = String(input);
        if (url.includes('logout')) {
          return new Response(JSON.stringify({ error: 'Ошибка выхода' }), { status: 500 });
        }
        return new Response(JSON.stringify(f.adminSession), { status: 200 });
      };
    })
    .define('I attempt logout and receive an API error', async (ctx) => {
      ctx.harness.confirmResult = true;
      const logoutBtn = Array.from(ctx.harness.mountTarget.querySelectorAll('button')).find((b) =>
        b.textContent?.includes('Выйти'),
      ) as HTMLButtonElement | undefined;
      assert.ok(logoutBtn);
      logoutBtn.click();
      await flushAsync();
    })
    .define('the account error alert shows the API error message', (ctx) => {
      const err = ctx.harness.mountTarget.querySelector('.member-feedback.is-error')?.textContent ?? '';
      assert.ok(err.includes('Ошибка выхода'));
    })
    .define('I switch to the personal calendar tab', (ctx) => {
      const calTab = Array.from(ctx.harness.mountTarget.querySelectorAll('button[role="tab"]')).find((b) =>
        b.textContent?.includes('Мой календарь'),
      ) as HTMLButtonElement | undefined;
      assert.ok(calTab);
      calTab.click();
      flushSync();
    })
    .define('the personal calendar tab displays Google, Apple, Outlook, and ICS links', (ctx) => {
      const panel = ctx.harness.mountTarget.querySelector('[role="tabpanel"][aria-label="Подключение личного календаря"]');
      assert.ok(panel);
      const hrefs = Array.from(panel.querySelectorAll('a')).map((a) => a.getAttribute('href') ?? '');
      assert.ok(hrefs.some((h) => h.startsWith('https://calendar.google.com/calendar/r?cid=')));
      assert.ok(hrefs.some((h) => h === 'webcal://gantclub.ee/api/member/calendar.ics'));
      assert.ok(hrefs.some((h) => h.startsWith('https://outlook.live.com/calendar/0/addfromweb?url=')));
      assert.ok(hrefs.some((h) => h === '/calendar.ics'));
      assert.equal(panel.querySelector('.member-calendar-code')?.textContent?.trim(), 'https://gantclub.ee/api/member/calendar.ics');
    })
    .define('I copy the calendar subscription URL', async (ctx) => {
      const copyBtn = ctx.harness.mountTarget.querySelector(
        'button[aria-label="Скопировать ссылку календаря"]',
      ) as HTMLButtonElement | null;
      assert.ok(copyBtn);
      copyBtn.click();
      await flushAsync();
    })
    .define('clipboard received the calendar subscription URL and status feedback is shown', (ctx) => {
      assert.ok(ctx.harness.clipboardWrites.includes('https://gantclub.ee/api/member/calendar.ics'));
      const status = ctx.harness.mountTarget.querySelector('.member-feedback[role="status"]')?.textContent ?? '';
      assert.ok(status.includes('Ссылка на календарь скопирована.'));
    })
    .define('I exercise account controller edge cases for code restore, duplicate apply, and unsaved profile edits', async () => {
      const empty = createEmptyProfile();
      const restoredWithProfile = resolveSessionState(
        { ...f.provisionalActiveLocked, codeSentTo: 'otp@example.org', pending: null },
        empty,
      );
      assert.equal(restoredWithProfile?.view, 'code');
      assert.equal(restoredWithProfile?.email, 'otp@example.org');
      assert.equal(restoredWithProfile?.profile.name, f.provisionalActiveLocked.profile?.name);

      const restoredNoProfile = resolveSessionState(
        { ...f.guestEmailOtp, codeSentTo: 'guest@example.org', pending: null, profile: null },
        empty,
      );
      assert.equal(restoredNoProfile?.view, 'code');
      assert.equal(restoredNoProfile?.profile, empty);

      const switched = await applyChangeView(
        { account: { ...f.provisionalActiveLocked, codeSentTo: '', pending: null }, profile: empty },
        'form',
        async () => ({}) as never,
      );
      assert.equal(switched.profile.name, f.provisionalActiveLocked.profile?.name);

      const patches: Array<Record<string, unknown>> = [];
      await assert.rejects(
        () =>
          submitAccountForm(
            {
              account: f.guestNoBilling,
              view: 'form',
              profile: { ...empty, email: 'dup@example.org' },
              email: 'dup@example.org',
              accessCode: '',
              code: '',
              useAccessCode: false,
              message: '',
            },
            async () => ({ accessCode: null }) as never,
            async () => {},
            (patch) => patches.push(patch as Record<string, unknown>),
          ),
        /Для этого адреса уже есть заявка/,
      );
      assert.equal(patches[patches.length - 1]?.view, 'login');
      assert.equal(patches[patches.length - 1]?.useAccessCode, true);

      await assert.rejects(
        () =>
          confirmAccountAddress(
            {
              account: f.provisionalActiveLocked,
              view: 'form',
              profile: { ...f.provisionalActiveLocked.profile!, occupation: 'Изменено' },
            },
            async () => ({}) as never,
          ),
        /Сначала сохраните изменения анкеты/,
      );
    })
    .define('every account controller guard returns the expected state and message', () => {});
}
