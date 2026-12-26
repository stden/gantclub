import { loadSiteCatalog } from '../../../server/db.ts';
import { articlePath, getPublishedArticles } from '../../lib/articles.ts';
import { eventPath, telegramUrl } from '../../lib/events.ts';
import { absoluteUrl, siteName, sitePages } from '../../lib/site.ts';

export const prerender = true;

export async function GET(): Promise<Response> {
  const { events, articles } = await loadSiteCatalog();
  const eventLinks = events.map((event) => `- [${event.title}](${absoluteUrl(eventPath(event.slug))})`);
  const articleLinks = getPublishedArticles(articles).map(
    (article) => `- [${article.title}](${absoluteUrl(articlePath(article.slug))})`,
  );
  const content = `# ${siteName}

> Дискуссионный клуб в Таллинне. Клуб проводит встречи, открытые дискуссии и культурные мероприятия.

## Сайт

- [Главная](${absoluteUrl(sitePages.home)})
- [Афиша](${absoluteUrl(sitePages.events)}): ближайшие встречи и ссылки на билеты.
- [Архив](${absoluteUrl(sitePages.archive)}): прошедшие встречи.
- [Новости и статьи](${absoluteUrl(sitePages.news)}): анонсы и заметки клуба.
- [О клубе](${absoluteUrl(sitePages.about)})
- [Контакты](${absoluteUrl(sitePages.contacts)})
- [English overview](${absoluteUrl(sitePages.en)})
- [Eesti ülevaade](${absoluteUrl(sitePages.et)})
- [Український огляд](${absoluteUrl(sitePages.uk)})
- [Официальный Telegram](${telegramUrl}): анонсы клуба.

## Полный контекст и ленты

- [llms-full.txt](${absoluteUrl('/llms-full.txt')}): полное содержание афиши, новостей, площадок, программ и FAQ одним файлом.
- [rss.xml](${absoluteUrl('/rss.xml')}): RSS 2.0 лента встреч и новостей клуба.

## Страницы встреч

${eventLinks.join('\n')}

## Новости и статьи

${articleLinks.join('\n')}

## MCP

- Endpoint: ${absoluteUrl('/api/mcp')} (Streamable HTTP, JSON-RPC 2.0)
- Публичные инструменты чтения: \`get_club_info\`, \`list_events\`, \`get_event\`, \`list_venues\`, \`search_site\`, \`get_event_calendar\`, \`parse_announcement\`, \`list_articles\`, \`get_article\`
- Инструменты редактирования (требуют \`Authorization: Bearer <token>\`): \`create_article\`, \`update_article\`, \`delete_article\`, \`create_event\`, \`update_event\`, \`delete_event\`
`;
  return new Response(content, { headers: { 'content-type': 'text/plain; charset=utf-8' } });
}
