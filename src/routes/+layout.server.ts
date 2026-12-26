import { loadSiteCatalog } from '../../server/db.ts';

export const load = async () => {
  const { siteTexts } = await loadSiteCatalog();
  return { initialTime: Date.now(), siteTexts };
};
