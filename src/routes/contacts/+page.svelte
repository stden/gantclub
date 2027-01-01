<script lang="ts">
  import { ArrowRight, ArrowUpRight } from '@lucide/svelte';
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import VenuesMap from '../../lib/components/VenuesMap.svelte';
  import { contactEmail, contactPhone, getClubVenues, telegramUrl, type ClubEvent } from '../../lib/events';
  import { getSiteClock } from '../../lib/site-clock';
  import { breadcrumbsSchema, clubFounder, clubTechDirector, organizationSchema, sitePages } from '../../lib/site';

  let { data }: { data: { events: ClubEvent[] } } = $props();
  const now = getSiteClock();
  let venues = $derived(getClubVenues(data.events, now()));

  const phoneHref = `tel:${contactPhone.replace(/\s/g, '')}`;
  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'Контакты', path: sitePages.contacts },
  ];
</script>

<PageMeta title="Контакты и площадки клуба в Таллинне — GANT Club"
  description="Как связаться с дискуссионным клубом GANT Club и карта площадок в Таллинне, где проходят встречи клуба."
  path={sitePages.contacts} structuredData={[organizationSchema, breadcrumbsSchema(breadcrumbs)]} />

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>Контакты и площадки</h1>
    <p>Если хотите записаться на встречу, узнать подробности или предложить тему, напишите организаторам. Ниже отмечены площадки Таллинна, где проходят встречи GANT Club.</p>
  </div>

  <div class="contact-methods">
    <section class="detail-block" aria-labelledby="telegram-title">
      <h2 id="telegram-title">Telegram</h2>
      <p class="sitemap-note" style="margin-block-end: 10px;">Более 3000+ участников: анонсы, обсуждения кино и книг, фотоотчёты и запись на камерные встречи.</p>
      <a class="button button-primary" href={telegramUrl}>Открыть @GantClub <ArrowUpRight size={17} aria-hidden="true" /></a>
    </section>
    <section class="detail-block" aria-labelledby="email-title">
      <h2 id="email-title">Почта</h2>
      <a class="text-link" href={`mailto:${contactEmail}`}>{contactEmail}</a>
    </section>
    <section class="detail-block" aria-labelledby="phone-title">
      <h2 id="phone-title">Телефон</h2>
      <a class="text-link" href={phoneHref}>{contactPhone}</a>
    </section>
  </div>

  <section class="detail-block" style="margin-block-start: 14px;" aria-labelledby="team-title">
    <h2 id="team-title">Команда клуба</h2>
    <dl class="detail-list">
      <div><dt>Основатель</dt><dd>{clubFounder.name} — {clubFounder.role}</dd></div>
      <div>
        <dt>{clubTechDirector.responsibility}</dt>
        <dd>
          {clubTechDirector.name} ·
          <a
            class="text-link"
            href={clubTechDirector.telegramUrl}
            target="_blank"
            rel="noopener noreferrer">{clubTechDirector.telegramHandle}</a
          >
        </dd>
      </div>
    </dl>
  </section>

  {#if venues.length > 0}
    <section class="venues-page-section" id="venues" aria-labelledby="contacts-venues-title">
      <div class="section-heading">
        <div>
          <p class="eyebrow section-label"><span class="label-dot"></span>География клуба</p>
          <h2 id="contacts-venues-title">Где проходят встречи</h2>
        </div>
        <a class="text-link" href={sitePages.events}>Смотреть афишу <ArrowRight size={17} aria-hidden="true" /></a>
      </div>
      <VenuesMap {venues} />
    </section>
  {/if}
</div>
