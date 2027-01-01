import { loadSiteCatalog } from '../../../server/db.ts';
import { getPublishedArticles } from '../../lib/articles.ts';

export const load = async () => {
  const { articles } = await loadSiteCatalog();
  return {
    articles: getPublishedArticles(articles),
  };
};
