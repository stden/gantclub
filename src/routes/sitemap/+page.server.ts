import { loadSiteCatalog } from '../../../server/db.ts';
import { toArticleSummary } from '../../lib/articles.ts';
import { toEventSummary } from '../../lib/events.ts';

export const load = async () => {
  const { events, articles } = await loadSiteCatalog();
  return {
    events: events.map(toEventSummary),
    articles: articles.map(toArticleSummary),
  };
};
