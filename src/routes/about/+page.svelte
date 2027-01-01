<script module lang="ts">
  import Breadcrumbs from '../../lib/components/Breadcrumbs.svelte';
  import PageMeta from '../../lib/components/PageMeta.svelte';
  import { telegramUrl } from '../../lib/events';
  import {
    breadcrumbsSchema,
    clubFaq,
    clubFormats,
    clubFounder,
    clubTechDirector,
    discussionIdeas,
    faqPageSchema,
    organizationSchema,
    sitePages,
  } from '../../lib/site';

  const breadcrumbs = [
    { name: 'Главная', path: sitePages.home },
    { name: 'О клубе', path: sitePages.about },
  ];
  const aboutStructuredData = [organizationSchema, breadcrumbsSchema(breadcrumbs), faqPageSchema(clubFaq)];

  const eveningSteps = [
    {
      title: 'Сбор и знакомство',
      summary: 'Встреча проходит за одним камерным столом в галерее, студии или кафе Таллинна. В начале вечера модератор знакомит участников, чтобы каждый чувствовал себя свободно.',
    },
    {
      title: 'Вводный тезис или история спикера',
      summary: 'Приглашённый спикер или ведущий задаёт рамку разговора: делится личным опытом, кейсом, наблюдением или спорным вопросом, с которого начинается дискуссия.',
    },
    {
      title: 'Открытая дискуссия',
      summary: 'Основная часть вечера — живой диалог с вопросами, разными точками зрения и реальными историями участников вместо сухой лекции.',
    },
    {
      title: 'Свободное общение после встречи',
      summary: 'После официальной части можно остаться, продолжить обсуждение в узком кругу и познакомиться ближе с людьми со схожими интересами.',
    },
  ];

  const dialoguePrinciples = [
    {
      title: 'Без давления',
      summary: 'В клубе можно активно говорить, задавать вопросы или просто слушать разговор за столом. Право молчать уважается так же, как и право высказаться.',
    },
    {
      title: 'Комфортно прийти одному',
      summary: 'Большинство гостей приходят поодиночке. Формат и модерация устроены так, чтобы легко влиться в разговор с первой встречи.',
    },
    {
      title: 'Спорим с идеями, а не с людьми',
      summary: 'Мы ценим разные взгляды и жизненный опыт. В разговоре нет цели «победить в споре» — важнее увидеть тему глубже и услышать другого.',
    },
    {
      title: 'Конфиденциальность личных историй',
      summary: 'То, чем участники делятся о себе за столом, остаётся в уважительном пространстве встречи и не выносится наружу без согласия.',
    },
    {
      title: 'Живой опыт вместо теории',
      summary: 'Мы говорим о том, что действительно волнует: переезд, отношения, деньги и безопасность, культура, искусство и влияние ИИ на работу.',
    },
  ];

  const audienceGroups = [
    {
      title: 'Переехавшие и давние жители Таллинна',
      summary: 'Тем, кто хочет найти содержательный русскоязычный круг общения вне узких рабочих чатов и случайных знакомств.',
    },
    {
      title: 'Специалисты разных сфер',
      summary: 'Людям из технологий, искусства, бизнеса, культуры и гуманитарных профессий, которым интересен взгляд из соседних областей.',
    },
    {
      title: 'Те, кто устал от шума и ленты',
      summary: 'Всем, кому не хватает неспешного живого разговора без светской фальши, агрессивных споров и поверхностного «нетворкинга».',
    },
  ];
</script>

{#snippet arrowRight()}
  <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d="M5 12h14" /><path d="m12 5 7 7-7 7" />
  </svg>
{/snippet}

<script lang="ts">
  import ClubMetrics from '../../lib/components/ClubMetrics.svelte';
  import type { ClubMetricsSummary } from '../../lib/club-metrics';

  let { data }: { data?: { metrics?: ClubMetricsSummary } } = $props();
</script>

<PageMeta title="О дискуссионном клубе в Таллинне — GANT Club"
  description="Идея и философия дискуссионного клуба GANT Club в Таллинне: как проходят встречи, принципы диалога, форматы и участие."
  path={sitePages.about} structuredData={aboutStructuredData} />

<div class="shell content-page">
  <div class="page-intro">
    <Breadcrumbs items={breadcrumbs} />
    <h1>О клубе GANT</h1>
    <p>Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения.</p>
  </div>

  {#if data?.metrics}
    <ClubMetrics metrics={data.metrics} locale="ru" compact />
  {/if}

  <section class="detail-block" aria-labelledby="mission-title">
    <h2 id="mission-title">Зачем нужен дискуссионный клуб</h2>
    <div class="concept-prose">
      <p>В повседневной жизни общения много, но по-настоящему внимательных разговоров мало: социальные сети подталкивают к быстрым реакциям, а формальные мероприятия сводятся к обмену визитками. GANT Club создан как живой противовес поверхностному скроллингу и формальному нетворкингу.</p>
      <p>Главная идея клуба — собрать за одним столом людей, которым интересно думать, слышать чужой опыт и разбирать сложные темы без спешки, ярлыков и давления. Здесь не нужно «продавать себя» или защищать статус: достаточно любопытства и уважения к собеседникам.</p>
    </div>
  </section>

  <section class="detail-block" aria-labelledby="facts-title">
    <h2 id="facts-title">Коротко о клубе</h2>
    <dl class="detail-list">
      <div><dt>Название</dt><dd>GANT Discussion Club (GANT Club)</dd></div>
      <div><dt>Город</dt><dd>Таллинн, Эстония (районы Kristiine, Kitseküla, Kalamaja, Rotermanni, Vanalinn)</dd></div>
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
      <div><dt>Язык встреч</dt><dd>Русский (обзор клуба: <a class="text-link" href={sitePages.en} lang="en">English</a> · <a class="text-link" href={sitePages.et} lang="et">Eesti</a> · <a class="text-link" href={sitePages.uk} lang="uk">Українська</a>)</dd></div>
      <div><dt>Билеты и запись</dt><dd>Обычно 10–25 € через Fienta или по записи в Telegram @GantClub</dd></div>
    </dl>
  </section>

  <section class="about-story" aria-labelledby="formats-title">
    <img class="about-story-photo" src="/images/club-table.webp"
      srcset="/images/club-table-480.webp 480w, /images/club-table-small.webp 680w, /images/club-table.webp 1050w"
      sizes="(max-width: 759px) calc(100vw - 40px), 45vw"
      alt="Иллюстрация: чашки и блокнот на столе у окна с видом на Таллинн"
      width="1050" height="788" decoding="async" />
    <div>
      <h2 id="formats-title">Форматы встреч и направления</h2>
      <dl class="detail-list">
        {#each clubFormats as format (format.title)}
          <div><dt>{format.title}</dt><dd>{format.summary}</dd></div>
        {/each}
      </dl>
    </div>
  </section>

  <section class="detail-block" aria-labelledby="telegram-community-title">
    <h2 id="telegram-community-title">Сообщество в Telegram @GantClub</h2>
    <div class="concept-prose">
      <p>Между встречами клубная жизнь продолжается в открытом Telegram-сообществе @GantClub — более 3000+ участников из Таллинна и окрестностей.</p>
      <p>Внутри работает отдельная ветка анонсов и ранней записи, публикуются фотоотчёты прошедших вечеров, идут обсуждения кино и сериалов (киноклуб с показом «Шоу Трумана» на Техника 1, сериал «Основание / Foundation»), живые споры об искусственном интеллекте и книгах. Там же можно предложить свою тему или присоединиться к новым экспериментальным форматам — например, к встрече «Без слов».</p>
    </div>
    <div class="page-links">
      <a class="text-link" href={telegramUrl} target="_blank" rel="noopener noreferrer">Присоединиться к @GantClub {@render arrowRight()}</a>
    </div>
  </section>

  <section class="detail-block about-gallery-block" aria-labelledby="atmosphere-title">
    <h2 id="atmosphere-title">Атмосфера встреч и площадок</h2>
    <div class="about-gallery">
      <figure class="about-gallery__item">
        <img
          src="/images/gallery/article-club-philosophy.webp"
          alt="Живой диалог за одним столом — разные поколения и взгляды"
          width="1200"
          height="675"
          loading="lazy"
          decoding="async"
        />
        <figcaption>Живой диалог за одним столом — разные поколения и взгляды</figcaption>
      </figure>
      <figure class="about-gallery__item">
        <img
          src="/images/gallery/love-market-gallery.webp"
          alt="Вечерние дискуссии и лекции на камерных площадках Таллинна"
          width="1200"
          height="675"
          loading="lazy"
          decoding="async"
        />
        <figcaption>Вечерние дискуссии и лекции на камерных площадках Таллинна</figcaption>
      </figure>
      <figure class="about-gallery__item">
        <img
          src="/images/gallery/christmas-speakeasy-bar.webp"
          alt="Клубные вечера, праздники и неформальное общение в центре города"
          width="1200"
          height="675"
          loading="lazy"
          decoding="async"
        />
        <figcaption>Клубные вечера, праздники и неформальное общение в центре города</figcaption>
      </figure>
    </div>
  </section>

  <section class="detail-block" aria-labelledby="evening-title">
    <h2 id="evening-title">Как устроен типичный вечер GANT Club</h2>
    <dl class="detail-list">
      {#each eveningSteps as step (step.title)}
        <div><dt>{step.title}</dt><dd>{step.summary}</dd></div>
      {/each}
    </dl>
  </section>

  <section class="detail-block" aria-labelledby="principles-title">
    <h2 id="principles-title">Принципы и культура диалога</h2>
    <dl class="detail-list">
      {#each dialoguePrinciples as principle (principle.title)}
        <div><dt>{principle.title}</dt><dd>{principle.summary}</dd></div>
      {/each}
    </dl>
  </section>

  <section class="detail-block" aria-labelledby="audience-title">
    <h2 id="audience-title">Для кого этот клуб</h2>
    <dl class="detail-list">
      {#each audienceGroups as group (group.title)}
        <div><dt>{group.title}</dt><dd>{group.summary}</dd></div>
      {/each}
    </dl>
  </section>

  <section class="detail-block" aria-labelledby="discussion-ideas-title">
    <h2 id="discussion-ideas-title">Идеи дискуссий для будущих встреч</h2>
    <div class="concept-prose">
      <p>Темы встреч GANT Club вырастают из живых вопросов жителей Таллинна. Ниже — подборка из 15 направлений для будущих разговоров за общим столом. Любую тему можно предложить к ближайшей афише или разобрать вместе как спикер.</p>
    </div>
    <dl class="detail-list">
      {#each discussionIdeas as cluster (cluster.category)}
        <div>
          <dt>{cluster.category}</dt>
          <dd>
            <ul class="visit-steps">
              {#each cluster.topics as topic (topic.title)}
                <li><strong>{topic.title}</strong> — {topic.angle}</li>
              {/each}
            </ul>
          </dd>
        </div>
      {/each}
    </dl>
    <div class="page-links">
      <a class="text-link" href="/news/discussion-ideas/">Полная подборка из 15 тем {@render arrowRight()}</a>
      <a class="text-link" href={telegramUrl}>Предложить свою тему в Telegram {@render arrowRight()}</a>
    </div>
  </section>

  <section class="detail-block first-visit" aria-labelledby="visit-title">
    <h2 id="visit-title">Форматы участия и первый визит</h2>
    <ol class="visit-steps">
      <li>Выберите тему в афише и проверьте дату, время и адрес встречи.</li>
      <li>Для разового визита оформите билет на Fienta или запишитесь через Telegram @GantClub (на страницах событий указаны актуальные условия).</li>
      <li>Для постоянных участников доступна годовая клубная карта: 45 € за 12 месяцев, посещение всех мероприятий клуба, включая вечеринки, и приоритетная посадка. Оформление через <a class="text-link" href="/account/">личный кабинет</a>.</li>
      <li>Приходите послушать разговор, задать вопрос спикеру или поделиться своей историей.</li>
    </ol>
    <div class="page-links">
      <a class="button button-primary" href={sitePages.events}>Посмотреть афишу {@render arrowRight()}</a>
      <a class="text-link" href="/news/idea-of-discussion-club/">Подробная статья об идее клуба {@render arrowRight()}</a>
      <a class="text-link" href={sitePages.contacts}>Связаться с клубом {@render arrowRight()}</a>
    </div>
  </section>

  <section class="detail-block faq-section" id="faq" aria-labelledby="faq-title">
    <h2 id="faq-title">Частые вопросы</h2>
    <div class="faq-list">
      {#each clubFaq as item (item.question)}
        <details class="faq-item">
          <summary>{item.question}</summary>
          <p>{item.answer}</p>
        </details>
      {/each}
    </div>
  </section>
</div>
