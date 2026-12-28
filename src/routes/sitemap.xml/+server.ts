import { loadSiteCatalog } from '../../../server/db.ts';
import { buildSitemapXml } from '../../lib/sitemap.ts';

export const prerender = true;

export async function GET(): Promise<Response> {
  const { events, articles } = await loadSiteCatalog();
  return new Response(buildSitemapXml(events, new Date(), articles), {
    headers: { 'content-type': 'application/xml; charset=utf-8' },
  });
}
