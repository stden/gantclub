import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { compile } from 'svelte/compiler';
import { render } from 'svelte/server';

// Compile only this component for server rendering without starting Vite.
const componentUrl = import.meta.resolve('../src/lib/components/PageMeta.svelte');
const hooks = registerHooks({
  load(url, context, next) {
    if (url !== componentUrl) return next(url, context);
    const filename = fileURLToPath(url);
    const { js } = compile(readFileSync(filename, 'utf8'), { filename, generate: 'server' });
    return { format: 'module', source: js.code, shortCircuit: true };
  },
});
const { default: PageMeta } = await import('../src/lib/components/PageMeta.svelte').finally(() => hooks.deregister());

test('public pages render escaped metadata, a canonical URL and the default social image', () => {
  const { head } = render(PageMeta, {
    props: { title: 'News & events', description: 'Meet "GANT"', path: '/news/' },
  });

  assert.match(head, /<title>News &amp; events<\/title>/);
  assert.match(head, /name="description" content="Meet &quot;GANT&quot;"/);
  assert.ok(head.includes('rel="canonical" href="https://gantclub.ee/news/"'));
  assert.ok(head.includes('property="og:image" content="https://gantclub.ee/images/og-cover.jpg"'));
  assert.doesNotMatch(head, /name="robots"|rel="alternate"|application\/ld\+json/);
});

test('page overrides control indexing, language and sharing while JSON-LD stays inside one script', () => {
  const structuredData = { '@type': 'Article', headline: 'Title </script><script>unexpected</script>' };
  const { head } = render(PageMeta, {
    props: {
      title: 'Preview',
      description: 'Article preview',
      path: '/en/preview/',
      noindex: true,
      locale: 'en_US',
      alternates: [{ hreflang: 'et', path: '/et/preview/' }],
      image: { url: '/images/article.jpg', alt: 'Article cover', width: 800, height: 600 },
      structuredData,
    },
  });

  assert.ok(head.includes('name="robots" content="noindex, follow"'));
  assert.ok(head.includes('property="og:locale" content="en_US"'));
  assert.ok(head.includes('rel="alternate" hreflang="et" href="https://gantclub.ee/et/preview/"'));
  assert.ok(head.includes('name="twitter:image" content="https://gantclub.ee/images/article.jpg"'));
  assert.equal(head.match(/<script\b/g)?.length, 1);
  const jsonLd = head.match(/<script type="application\/ld\+json">(.*?)<\/script>/s);
  assert.ok(jsonLd);
  assert.deepEqual(JSON.parse(jsonLd[1]), structuredData);
});
