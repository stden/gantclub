<script lang="ts">
  import { ArrowUpRight, BusFront, CarFront, Navigation, TramFront } from '@lucide/svelte';
  import { buildGoogleMapsUrl, type Locale } from '../events';

  let { locale = 'ru', compact = false }: { locale?: Locale; compact?: boolean } = $props();

  const venue = { name: 'IMO Lounge', streetAddress: 'Lootsi 8' };
  const directions = buildGoogleMapsUrl(venue, 'directions');
  const copy = {
    ru: {
      title: 'Как добраться до IMO Lounge',
      intro: 'IMO Lounge (In My Opinion) — коктейльный бар в районе Садама, рядом с терминалом D Старого порта Таллинна. Интерьер вдохновлён американскими барами 1920-х и 1930-х годов. За столиком можно попробовать авторские коктейли и сыграть в настольные игры. Здесь также проходят музыкальные квизы, стендап, караоке и вечера с диджеем.',
      bus: 'Автобусы 19, 25 и 66',
      busText: 'Выйдите на остановке Reisisadama D-terminal. От неё пройдите несколько минут по улице Lootsi до дома 8.',
      tram: 'Трамвай T2',
      tramText: 'Выйдите на остановке Vanasadam у терминала A. Перейдите по пешеходному мосту Admiralisild к терминалу D, затем пройдите к дому 8 на улице Lootsi.',
      car: 'На такси или машине',
      carText: 'Укажите в навигаторе IMO Lounge, Lootsi 8, Tallinn. Ориентир — терминал D.',
      route: 'Построить маршрут',
      contact: 'Позвонить в IMO Lounge',
      transport: 'Транспорт и расписание',
    },
    en: {
      title: 'Getting to IMO Lounge',
      intro: 'IMO Lounge (In My Opinion) is a cocktail bar in Sadama near Terminal D at Tallinn’s Old City Harbour. Inspired by American speakeasies of the 1920s and 1930s, the bar serves signature cocktails and hosts board games, music quizzes, stand-up comedy, karaoke and DJ nights.',
      bus: 'Buses 19, 25 and 66',
      busText: 'Get off at Reisisadama D-terminal. Walk along Lootsi to number 8, a few minutes from the stop.',
      tram: 'Tram T2',
      tramText: 'Get off at Vanasadam by Terminal A. Cross the Admiralisild footbridge towards Terminal D, then walk to number 8 on Lootsi.',
      car: 'By taxi or car',
      carText: 'Enter IMO Lounge, Lootsi 8, Tallinn in your navigation app. Look for Terminal D.',
      route: 'Get directions',
      contact: 'Call IMO Lounge',
      transport: 'Transport and timetables',
    },
    et: {
      title: 'Kuidas jõuda IMO Lounge’i',
      intro: 'IMO Lounge (In My Opinion) on kokteilibaar Sadama asumis Tallinna Vanasadama D-terminali lähedal. Sisekujundus on inspireeritud 1920. ja 1930. aastate Ameerika salabaaridest. Siin saab proovida autorikokteile ja mängida lauamänge. Kavas on ka muusikaviktoriinid, püstijalakomöödia, karaoke ja DJ-õhtud.',
      bus: 'Bussid 19, 25 ja 66',
      busText: 'Välju peatuses Reisisadama D-terminal. Kõnni mööda Lootsi tänavat majani nr 8. Jalutuskäik võtab mõne minuti.',
      tram: 'Tramm T2',
      tramText: 'Välju A-terminali juures Vanasadama peatuses. Mine üle Admiralisilla D-terminali poole ja sealt edasi Lootsi tänava majani nr 8.',
      car: 'Takso või autoga',
      carText: 'Sisesta sihtkohaks IMO Lounge, Lootsi 8, Tallinn. Lähedal asub D-terminal.',
      route: 'Näita teekonda',
      contact: 'Helista IMO Lounge’i',
      transport: 'Ühistransport ja sõiduplaanid',
    },
    uk: {
      title: 'Як дістатися до IMO Lounge',
      intro: 'IMO Lounge (In My Opinion) — коктейльний бар у районі Садама, поруч із терміналом D Старого порту Таллінна. Інтер’єр натхненний американськими барами 1920-х і 1930-х років. Тут можна скуштувати авторські коктейлі та пограти в настільні ігри. Також проходять музичні квізи, стендап, караоке та вечори з діджеєм.',
      bus: 'Автобуси 19, 25 та 66',
      busText: 'Вийдіть на зупинці Reisisadama D-terminal. Пройдіть кілька хвилин вулицею Lootsi до будинку 8.',
      tram: 'Трамвай T2',
      tramText: 'Вийдіть на зупинці Vanasadam біля терміналу A. Перейдіть пішохідним мостом Admiralisild до терміналу D, а потім пройдіть до будинку 8 на вулиці Lootsi.',
      car: 'На таксі або авто',
      carText: 'Вкажіть у навігаторі IMO Lounge, Lootsi 8, Tallinn. Орієнтир — термінал D.',
      route: 'Побудувати маршрут',
      contact: 'Зателефонувати до IMO Lounge',
      transport: 'Транспорт і розклад',
    },
  };
  let t = $derived(copy[locale]);
</script>

{#snippet guide()}
  <div class="guide">
    <p>{t.intro}</p>
    <div class="actions">
      <a class="text-link" href="https://www.instagram.com/imo.lounge/" target="_blank" rel="noopener noreferrer">
        Instagram @imo.lounge <ArrowUpRight size={16} aria-hidden="true" />
      </a>
      <a class="text-link" href="tel:+37253964055" aria-label={`${t.contact} +372 5396 4055`}>+372 5396 4055</a>
    </div>
    <ul>
      {#each [{ Icon: BusFront, title: t.bus, text: t.busText }, { Icon: TramFront, title: t.tram, text: t.tramText }, { Icon: CarFront, title: t.car, text: t.carText }] as { Icon, title, text } (title)}
        <li>
          <Icon size={20} aria-hidden="true" />
          <div><strong>{title}</strong><p>{text}</p></div>
        </li>
      {/each}
    </ul>
    <div class="actions">
      <a class="button button-primary" href={directions} target="_blank" rel="noopener noreferrer">
        <Navigation size={17} aria-hidden="true" />{` ${t.route}`}
      </a>
      <a class="text-link" href={locale === 'et' ? 'https://www.ts.ee/uhistransport/' : 'https://www.ts.ee/en/public-transport/'} target="_blank" rel="noopener noreferrer">
        {`${t.transport} `}<ArrowUpRight size={15} aria-hidden="true" />
      </a>
    </div>
  </div>
{/snippet}

{#if compact}
  <details>
    <summary>{t.title}</summary>
    {@render guide()}
  </details>
{:else}
  <section class="detail-block" id="venue-guide" aria-labelledby="venue-guide-title">
    <p class="eyebrow">Lootsi 8 · 10151 Tallinn</p>
    <h2 id="venue-guide-title">{t.title}</h2>
    {@render guide()}
  </section>
{/if}

<style>
  section, details, .guide { min-inline-size: 0; overflow-wrap: anywhere; }
  .eyebrow { color: var(--blue); margin-block-end: 6px; }
  summary { cursor: pointer; color: var(--blue); font-weight: 600; padding-block: 12px; }
  .guide { margin-block-start: 14px; font-size: 16px; line-height: 1.55; color: var(--ink); }
  details .guide { font-size: 15px; margin-block-start: 0; }
  .actions { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 20px; margin-block-start: 8px; }
  .actions .text-link { color: var(--blue); }
  ul { margin: 10px 0 16px; padding: 0; list-style: none; }
  li { border-block-start: 1px solid var(--line); display: grid; grid-template-columns: 20px minmax(0, 1fr); gap: 12px; padding-block: 14px; }
  li :global(svg) { color: var(--blue); margin-block-start: 3px; }
  li p { color: var(--muted); margin-block-start: 3px; }
</style>
