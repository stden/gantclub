<script lang="ts">
  import { absoluteUrl, serializeJsonLd, siteName, socialImage, type SocialImage } from '../site.ts';

  interface Props {
    title: string;
    description: string;
    path: string;
    noindex?: boolean;
    locale?: 'ru_EE' | 'en_US' | 'et_EE' | 'uk_UA';
    alternates?: readonly { hreflang: string; path: string }[];
    image?: SocialImage;
    structuredData?: object | readonly object[];
  }

  let {
    title,
    description,
    path,
    noindex = false,
    locale = 'ru_EE',
    alternates,
    image = socialImage,
    structuredData,
  }: Props = $props();
  const canonical = $derived(absoluteUrl(path));
  const imageUrl = $derived(absoluteUrl(image.url));
</script>

<svelte:head>
  <title>{title}</title>
  <meta name="description" content={description} />
  {#if noindex}
    <meta name="robots" content="noindex, follow" />
  {/if}
  <link rel="canonical" href={canonical} />
  {#each alternates ?? [] as alt (alt.hreflang)}
    <link rel="alternate" hreflang={alt.hreflang} href={absoluteUrl(alt.path)} />
  {/each}
  <meta property="og:type" content="website" />
  <meta property="og:site_name" content={siteName} />
  <meta property="og:locale" content={locale} />
  <meta property="og:title" content={title} />
  <meta property="og:description" content={description} />
  <meta property="og:url" content={canonical} />
  <meta property="og:image" content={imageUrl} />
  <meta property="og:image:alt" content={image.alt} />
  <meta property="og:image:width" content={String(image.width)} />
  <meta property="og:image:height" content={String(image.height)} />
  <meta name="twitter:card" content="summary_large_image" />
  <meta name="twitter:title" content={title} />
  <meta name="twitter:description" content={description} />
  <meta name="twitter:image" content={imageUrl} />
  <meta name="twitter:image:alt" content={image.alt} />
  {#if structuredData}
    <!-- eslint-disable-next-line svelte/no-at-html-tags -- serializeJsonLd escapes every less-than sign. -->
    {@html `<script type="application/ld+json">${serializeJsonLd(structuredData)}</script>`}
  {/if}
</svelte:head>
