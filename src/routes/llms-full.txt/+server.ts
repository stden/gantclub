import { loadSiteCatalog } from '../../../server/db.ts';
import { buildLlmsFullTxt } from '../../lib/ai-feeds.ts';

export const prerender = true;

export async function GET(): Promise<Response> {
  const { events, articles } = await loadSiteCatalog();
  return new Response(buildLlmsFullTxt(events, new Date(), articles), {
    headers: { 'content-type': 'text/plain; charset=utf-8' },
  });
}
