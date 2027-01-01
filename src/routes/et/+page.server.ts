import { loadSiteCatalog } from '../../../server/db.ts';
import { countPublishedArticles } from '../../lib/club-metrics.ts';
import { normalizeEventRecords, toEventSummary } from '../../lib/events.ts';

export const load = async () => {
  const { rawEvents, articles } = await loadSiteCatalog();
  return {
    events: normalizeEventRecords(rawEvents, 'et').map(toEventSummary),
    publishedArticlesCount: countPublishedArticles(articles),
  };
};
