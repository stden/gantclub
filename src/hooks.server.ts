import type { Handle } from '@sveltejs/kit/hooks';

export const handle: Handle = async ({ event, resolve }) => {
  const path = event.url.pathname;
  const lang = path === '/en' || path.startsWith('/en/')
    ? 'en'
    : path === '/et' || path.startsWith('/et/')
      ? 'et'
      : path === '/uk' || path.startsWith('/uk/')
        ? 'uk'
        : 'ru';

  return resolve(event, {
    transformPageChunk: ({ html }) => html.replace('<html lang="ru">', `<html lang="${lang}">`),
  });
};
