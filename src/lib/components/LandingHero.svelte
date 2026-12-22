<script lang="ts">
  import { ArrowDown, ArrowUpRight } from '@lucide/svelte';
  import type { ClubEvent, Locale } from '../events';
  import { sitePages } from '../site';
  import MeetingTicket from './MeetingTicket.svelte';

  let { locale, featured, now }: { locale: Locale; featured?: ClubEvent; now: Date } = $props();

  const labels = {
    ru: {
      kicker: 'Дискуссионный клуб в Таллинне', title: 'Хороший разговор', accent: 'меняет всё.',
      intro: 'Вечерние встречи о культуре, отношениях и жизни.',
      choose: 'Выбрать встречу', join: 'Вступить в клуб', all: 'Вся афиша',
    },
    en: {
      kicker: 'Discussion club in Tallinn', title: 'A good conversation', accent: 'changes everything.',
      intro: 'Evenings in Russian about culture, relationships and life.',
      choose: 'Choose an event', join: 'Join the club', all: 'All events',
    },
    et: {
      kicker: 'Aruteluklubi Tallinnas', title: 'Hea vestlus', accent: 'muudab kõike.',
      intro: 'Venekeelsed vestlusõhtud kultuurist, suhetest ja elust.',
      choose: 'Vali kohtumine', join: 'Liitu klubiga', all: 'Kogu kava',
    },
  };
  let copy = $derived(labels[locale]);
</script>

<section class="hero-stage" aria-labelledby="hero-title" lang={locale}>
  <div class="hero">
    <picture>
      <source media="(max-width: 759px)" srcset="/images/tallinn-evening-mobile.webp" />
      <img class="hero-photo" src="/images/tallinn-evening.webp"
        srcset="/images/tallinn-evening-1120.webp 1120w, /images/tallinn-evening.webp 1774w"
        sizes="100vw" width="1774" height="887" fetchpriority="high" alt="" />
    </picture>
    <div class="hero-content">
      <p class="hero-kicker">{copy.kicker}</p>
      <h1 id="hero-title">{copy.title} <em>{copy.accent}</em></h1>
      <p class="hero-description">{copy.intro}</p>
      <div class="hero-actions">
        <a class="button button-gold" href={featured ? '#events' : sitePages.events}>
          {copy.choose} <ArrowDown aria-hidden="true" />
        </a>
        <a class="text-link" href="/account/">
          {copy.join} <ArrowUpRight aria-hidden="true" />
        </a>
      </div>
    </div>
  </div>
  <div id="events" class="hero-events">
    {#if featured}
      <MeetingTicket event={featured} {now} {locale} />
    {/if}
    <a class="text-link schedule-link" href={sitePages.events}>{copy.all} <ArrowUpRight aria-hidden="true" /></a>
  </div>
</section>
