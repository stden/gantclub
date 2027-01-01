import { loadSiteCatalog } from '../../../server/db.ts';
import { toArticleSummary } from '../../lib/articles.ts';

export const load = async () => {
  const { articles } = await loadSiteCatalog();
  return { articles: articles.map(toArticleSummary) };
};
