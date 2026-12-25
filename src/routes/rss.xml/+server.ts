import { loadSiteCatalog } from '../../../server/db.ts';
import { buildRssXml } from '../../lib/ai-feeds.ts';

export const prerender = true;

export async function GET(): Promise<Response> {
  const { events, articles } = await loadSiteCatalog();
  return new Response(buildRssXml(events, new Date(), articles), {
    headers: { 'content-type': 'application/rss+xml; charset=utf-8' },
  });
}
