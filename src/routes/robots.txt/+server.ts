import { absoluteUrl } from '../../lib/site.ts';

export const prerender = true;

export function GET() {
  return new Response(
    `User-agent: *\nAllow: /\nDisallow: /admin/\nDisallow: /api/admin/\nDisallow: /api/member/\nDisallow: /api/mcp\nDisallow: /*__data.json\n\nSitemap: ${absoluteUrl('/sitemap.xml')}\n`,
    {
      headers: { 'content-type': 'text/plain; charset=utf-8' },
    },
  );
}
