import { loadSiteCatalog } from '../../../server/db.ts';
import { buildClubCalendarIcs } from '../../lib/calendar.ts';

export const prerender = true;

export async function GET(): Promise<Response> {
  const { events } = await loadSiteCatalog();
  return new Response(buildClubCalendarIcs(events), {
    headers: {
      'content-type': 'text/calendar; charset=utf-8',
      'content-disposition': 'inline; filename="gantclub.ics"',
    },
  });
}
