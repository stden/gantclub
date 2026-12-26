import { loadSiteCatalog } from '../../../../server/db.ts';
import { normalizeEventRecords, toEventSummary } from '../../../lib/events.ts';

export const load = async () => {
  const { rawEvents } = await loadSiteCatalog();
  return { events: normalizeEventRecords(rawEvents, 'et').map(toEventSummary) };
};
