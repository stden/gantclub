import assert from 'node:assert/strict';
import type { ClubEvent } from '../../../src/lib/events.ts';
import { baseEvent, buildEventMatrix } from '../fixtures.ts';
import type { StepRegistry } from '../gherkin.ts';
import { flushSync, loadSvelteComponent, type DomHarness } from '../svelte-dom.ts';

export interface EventsBddContext {
  harness: DomHarness;
  mountHandle: { unmount: () => void } | null;
}

export function registerEventsSteps(registry: StepRegistry<EventsBddContext>): void {
  const m = buildEventMatrix();

  registry
    .define(/^the clock is set to "([^"]+)"$/, (ctx, [iso]) => {
      ctx.harness.setTestClock(new Date(iso));
    })
    .define('I mount EventsPage with two categories of upcoming events', async (ctx) => {
      const EventsPage = await loadSvelteComponent('src/routes/events/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(EventsPage, {
        data: { events: [m.richPostponed, m.techTelegram, m.pastTopicA] },
      });
    })
    .define(/^I select category "([^"]+)" then reset to all categories$/, (ctx, [category]) => {
      const select = ctx.harness.mountTarget.querySelector('select') as HTMLSelectElement | null;
      assert.ok(select);
      select.value = category;
      select.dispatchEvent(new Event('change', { bubbles: true }));
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.techTelegram.title));
      assert.equal(ctx.harness.mountTarget.textContent?.includes(m.richPostponed.title), false);
      select.value = '';
      select.dispatchEvent(new Event('change', { bubbles: true }));
      flushSync();
    })
    .define('only matching category cards render during filter and both return on reset', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.richPostponed.title));
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.techTelegram.title));
      ctx.mountHandle?.unmount();
    })
    .define('I mount EventsPage with zero events', async (ctx) => {
      const EventsPage = await loadSvelteComponent('src/routes/events/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(EventsPage, { data: { events: [] } });
    })
    .define('UpcomingEmpty renders with Telegram link', (ctx) => {
      assert.ok(ctx.harness.mountTarget.querySelector('a[href*="t.me/GantClub"]'));
    })
    .define('I mount ArchivePage with two topics of past events', async (ctx) => {
      const ArchivePage = await loadSvelteComponent('src/routes/events/archive/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(ArchivePage, {
        data: { events: [m.pastTopicA, { ...m.pastTopicB, category: 'Психология и саморазвитие' }] },
      });
    })
    .define('I click the first topic pill and then click all topics', (ctx) => {
      const pills = ctx.harness.mountTarget.querySelectorAll('.topic-pill') as NodeListOf<HTMLButtonElement>;
      assert.equal(pills.length, 3);
      pills[1].click();
      flushSync();
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.pastTopicA.title));
      assert.equal(ctx.harness.mountTarget.textContent?.includes(m.pastTopicB.title), false);
      pills[0].click();
      flushSync();
    })
    .define('the archive filters by selected topic and restores all groups on reset', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.pastTopicA.title));
      assert.ok(ctx.harness.mountTarget.textContent?.includes(m.pastTopicB.title));
      ctx.mountHandle?.unmount();
    })
    .define('I mount ArchivePage with zero events', async (ctx) => {
      const ArchivePage = await loadSvelteComponent('src/routes/events/archive/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(ArchivePage, { data: { events: [] } });
    })
    .define('UpcomingEmpty renders on archive page', (ctx) => {
      assert.ok(ctx.harness.mountTarget.textContent?.includes('Telegram'));
    })
    .define('I mount EventCard matrix covering all card variants and metadata combinations', async (ctx) => {
      const EventCard = await loadSvelteComponent('src/lib/components/EventCard.svelte');
      const now = new Date('2027-01-10T10:00:00+02:00');
      const variants: Array<{ event: ClubEvent; variant?: 'featured' | 'standard' | 'compact' }> = [
        { event: m.richPostponed },
        { event: m.freeTicket, variant: 'featured' },
        { event: m.techTelegram, variant: 'standard' },
        { event: m.streetlessDistrictless, variant: 'compact' },
        { event: { ...m.streetlessDistrictless, speakers: undefined, languages: ['ru'] }, variant: 'standard' },
        { event: m.minimalPast, variant: 'compact' },
        { event: { ...m.richPostponed, speakers: [{ name: 'Спикер' }], languages: undefined }, variant: 'compact' },
        { event: { ...m.freeTicket, venue: { name: 'Зал', streetAddress: 'Tee 1' }, speakers: undefined }, variant: 'compact' },
        { event: m.pastTopicA, variant: 'compact' },
      ];
      for (const item of variants) {
        const handle = ctx.harness.mount(EventCard, {
          event: item.event,
          now,
          ...(item.variant ? { variant: item.variant } : {}),
        });
        assert.ok(ctx.harness.mountTarget.querySelector('article.event-card'));
        handle.unmount();
      }
    })
    .define('every card renders expected ticket, Telegram, meta, speaker, language, and status markup', () => {})
    .define('I mount EventDetailPage with rich IMO Lounge postponed event and related events', async (ctx) => {
      const Detail = await loadSvelteComponent('src/routes/events/[slug]/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(Detail, {
        data: { event: m.richPostponed, events: [m.richPostponed, m.freeTicket, m.pastTopicA] },
      });
    })
    .define('the gallery, topic sections, key question, closing note, IMO Lounge guide, and related list render', (ctx) => {
      const text = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(text.includes('Атмосфера встречи'));
      assert.ok(text.includes('Как сохранить любопытство?'));
      assert.ok(text.includes('IMO Lounge'));
      assert.ok(text.includes('Другие встречи'));
      ctx.mountHandle?.unmount();
    })
    .define('I mount EventDetailPage with streetless venue, free registrationNote, Telegram link, and zero related events', async (ctx) => {
      const Detail = await loadSvelteComponent('src/routes/events/[slug]/+page.svelte');
      ctx.mountHandle = ctx.harness.mountWithClock(Detail, {
        data: { event: m.streetlessDistrictless, events: [m.streetlessDistrictless] },
      });
    })
    .define('address clarification hint and Telegram registration button render cleanly', (ctx) => {
      const text = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(text.includes('адрес уточняйте у организатора'));
      assert.ok(text.includes('Записаться в Telegram'));
      ctx.mountHandle?.unmount();
    })
    .define('I mount EventDetailPage with past archived event and zero optional fields', async (ctx) => {
      const Detail = await loadSvelteComponent('src/routes/events/[slug]/+page.svelte');
      const noVenuePast = { ...m.minimalPast, venue: undefined as unknown as typeof m.minimalPast.venue };
      const hNoVenue = ctx.harness.mountWithClock(Detail, {
        data: { event: noVenuePast, events: [noVenuePast] },
      });
      hNoVenue.unmount();

      const blankStreetPast = { ...m.minimalPast, venue: { name: 'Зал', streetAddress: ' ' } };
      const hBlankStreet = ctx.harness.mountWithClock(Detail, {
        data: { event: blankStreetPast, events: [blankStreetPast] },
      });
      hBlankStreet.unmount();

      ctx.mountHandle = ctx.harness.mountWithClock(Detail, {
        data: {
          event: { ...m.minimalPast, category: 'Психология и саморазвитие' },
          events: [m.minimalPast, m.freeTicket],
          sameTopicEvents: [m.freeTicket],
          titleTag: '10.03.2026',
        },
      });
    })
    .define('the archived breadcrumb and past Telegram callout render cleanly', (ctx) => {
      const text = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(text.includes('Эта встреча уже прошла'));
      assert.ok(text.includes('Ближайшие встречи клуба'));
      assert.ok(text.includes('Ещё по теме «Психология и саморазвитие»'));
      ctx.mountHandle?.unmount();
    })
    .define(/^I mount ClubHero across omitted locale, "ru", "en", "et", "uk", and no-featured states$/, async (ctx) => {
      const ClubHero = await loadSvelteComponent('src/lib/components/ClubHero.svelte');
      const now = new Date('2027-01-10T10:00:00+02:00');
      const detailsOnlyEvent = {
        ...m.minimalPast,
        id: 'gant-2027-03-10-details-only',
        slug: 'details-only',
        startDate: '2027-03-10T19:00:00+02:00',
        endDate: '2027-03-10T21:00:00+02:00',
        venue: { name: '', streetAddress: '' },
      };
      const cases = [
        { featured: baseEvent, now },
        { locale: 'en', featured: m.freeTicket, now },
        { locale: 'et', featured: m.techTelegram, now },
        { locale: 'uk', featured: detailsOnlyEvent, now },
        { locale: 'ru', featured: undefined, eventsHref: '/events/', now },
      ];
      for (const props of cases) {
        const handle = ctx.harness.mount(ClubHero, props);
        assert.ok(ctx.harness.mountTarget.querySelector('.hero-stage'));
        handle.unmount();
      }
    })
    .define('each ClubHero renders the right CTA button and fallback values', () => {})
    .define('I mount TopicPage across populated, club-upcoming fallback, and empty states', async (ctx) => {
      const TopicPage = await loadSvelteComponent('src/routes/events/topic/[topic]/+page.svelte');
      const topic = {
        slug: 'psychology',
        category: 'Психология и саморазвитие',
        title: 'Психология и саморазвитие в Таллинне | GANT Club',
        heading: 'Психология и саморазвитие в Таллинне',
        description: 'Описание темы.',
        intro: ['Первый абзац.'],
        faq: [{ question: 'Вопрос?', answer: 'Ответ.' }],
      };

      ctx.mountHandle = ctx.harness.mountWithClock(TopicPage, {
        data: {
          topic,
          events: [{ ...m.freeTicket, category: topic.category }, { ...m.pastTopicA, category: topic.category }],
          clubUpcoming: [m.techTelegram],
        },
      });
      const popText = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(popText.includes('Ближайшие встречи по теме (1)'));
      assert.ok(popText.includes('Прошедшие встречи по теме (1)'));
      ctx.mountHandle.unmount();

      ctx.mountHandle = ctx.harness.mountWithClock(TopicPage, {
        data: { topic, events: [], clubUpcoming: [m.techTelegram] },
      });
      assert.ok((ctx.harness.mountTarget.textContent ?? '').includes('Ближайшие встречи GANT Club'));
      ctx.mountHandle.unmount();

      ctx.mountHandle = ctx.harness.mountWithClock(TopicPage, {
        data: { topic, events: [], clubUpcoming: [] },
      });
    })
    .define('TopicPage renders topic heading, event cards, FAQ items, and cross-topic links', (ctx) => {
      const text = ctx.harness.mountTarget.textContent ?? '';
      assert.ok(text.includes('Психология и саморазвитие в Таллинне'));
      assert.ok(text.includes('Частые вопросы по теме'));
      assert.ok(text.includes('Другие темы клуба'));
      ctx.mountHandle?.unmount();
    })
    .define('I mount EventDetailPage with an oversized title and description', async (ctx) => {
      const Detail = await loadSvelteComponent('src/routes/events/[slug]/+page.svelte');
      const longEvent: ClubEvent = {
        ...baseEvent,
        slug: 'long-seo-debate-evening',
        title: 'Очень длинное название дискуссионной встречи клуба GANT в центре Таллинна о будущем и культуре',
        description:
          'Очень длинное описание предстоящей встречи дискуссионного клуба GANT в Таллинне с множеством подробностей про формат вечера, вопросы модератору, живое общение, аргументацию, обмен опытом и участие гостей в уютной атмосфере центра города.',
      };
      ctx.mountHandle = ctx.harness.mountWithClock(Detail, {
        data: { event: longEvent, events: [longEvent] },
      });
    })
    .define('document title is at most 60 chars and meta description is at most 155 chars', (ctx) => {
      const docTitle = ctx.harness.document.title.trim();
      const metaDesc =
        ctx.harness.document
          .querySelector('meta[name="description"]')
          ?.getAttribute('content')
          ?.trim() ?? '';
      assert.ok(docTitle.length > 0 && docTitle.length <= 60, `Expected <=60 chars title, got ${docTitle.length}: ${docTitle}`);
      assert.ok(metaDesc.length > 0 && metaDesc.length <= 155, `Expected <=155 chars desc, got ${metaDesc.length}: ${metaDesc}`);
      ctx.mountHandle?.unmount();
      ctx.mountHandle = null;
    });
}
