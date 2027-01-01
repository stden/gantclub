import { loadSiteCatalog } from '../../server/db.ts';
import { countPublishedArticles } from '../lib/club-metrics.ts';
import { toEventSummary } from '../lib/events.ts';

export const load = async () => {
  const { events, articles } = await loadSiteCatalog();
  return {
    events: events.map(toEventSummary),
    publishedArticlesCount: countPublishedArticles(articles),
  };
};
