<script lang="ts">
  import { page } from '$app/state';
  import { ArrowRight } from '@lucide/svelte';
  import { sitePages } from '../lib/site';
</script>

<svelte:head>
  <title>{page.status === 404 ? 'Страница не найдена' : 'Ошибка загрузки'} — GANT Club</title>
  <meta name="robots" content="noindex" />
</svelte:head>

<section class="shell content-page">
  <div class="page-intro">
    <h1>{page.status === 404 ? 'Страница не найдена' : 'Страница недоступна'}</h1>
    <a class="button button-primary" href={sitePages.events}>Открыть афишу <ArrowRight size={17} aria-hidden="true" /></a>
  </div>
</section>
