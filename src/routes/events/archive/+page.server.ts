import { loadSiteCatalog } from '../../../../server/db.ts';
import { toEventSummary } from '../../../lib/events.ts';

export const load = async () => {
  const { events } = await loadSiteCatalog();
  return { events: events.map(toEventSummary) };
};
