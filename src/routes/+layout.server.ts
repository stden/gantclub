import { loadSiteCatalog } from '../../server/db.ts';

export const load = async () => {
  const { events, rawEvents, venues, articles, siteTexts } = await loadSiteCatalog();
  return { initialTime: Date.now(), events, rawEvents, venues, articles, siteTexts };
};
