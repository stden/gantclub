import { loadSiteCatalog } from '../../server/db.ts';

export const load = async () => {
  const { events, venues, articles } = await loadSiteCatalog();
  return { initialTime: Date.now(), events, venues, articles };
};
