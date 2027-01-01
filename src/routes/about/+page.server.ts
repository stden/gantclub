import { loadSiteCatalog } from '../../../server/db.ts';
import { computeClubMetrics, countPublishedArticles } from '../../lib/club-metrics.ts';

export const load = async () => {
  const { events, articles } = await loadSiteCatalog();
  return {
    metrics: computeClubMetrics(events, countPublishedArticles(articles), new Date()),
  };
};
