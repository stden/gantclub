import assert from 'node:assert/strict';
import test from 'node:test';
import { DEFAULT_SITE_TEXTS, resolveSiteText } from '../src/lib/site-texts.ts';

test('resolveSiteText prefers non-empty overrides and falls back to locale defaults', () => {
  assert.equal(resolveSiteText(undefined, 'hero.eyebrow', 'ru'), DEFAULT_SITE_TEXTS['hero.eyebrow'].ru);
  assert.equal(resolveSiteText({}, 'hero.eyebrow', 'en'), 'Discussion club in Tallinn');
  assert.equal(resolveSiteText({}, 'hero.eyebrow', 'et'), 'Aruteluklubi Tallinnas');
  assert.equal(resolveSiteText({}, 'hero.eyebrow', 'uk'), 'Дискусійний клуб у Таллінні');
  assert.equal(
    resolveSiteText({ 'hero.eyebrow': { en: '  Tallinn Salon  ' } }, 'hero.eyebrow', 'en'),
    'Tallinn Salon',
  );
  assert.equal(
    resolveSiteText({ 'hero.eyebrow': { en: '   ' } }, 'hero.eyebrow', 'en'),
    'Discussion club in Tallinn',
  );
  assert.equal(resolveSiteText(undefined, 'footer.skipLink'), 'К содержанию');
});
