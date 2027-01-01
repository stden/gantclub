import { error } from '@sveltejs/kit';
import { loadSiteCatalog } from '../../../../server/db.ts';
import { getPublishedArticles } from '../../../lib/articles.ts';

export async function entries() {
  const { articles } = await loadSiteCatalog();
  return getPublishedArticles(articles).map(({ slug }) => ({ slug }));
}

export const load = async ({ params }: { params: { slug: string } }) => {
  const { articles } = await loadSiteCatalog();
  const article = getPublishedArticles(articles).find(({ slug }) => slug === params.slug);
  if (!article) error(404, 'Публикация не найдена');
  return { article };
};
