<script lang="ts">
  import { ArrowUpRight } from '@lucide/svelte';
  import { telegramUrl } from '../events';
</script>

<div class="event-empty">
  <p>О новых встречах рассказываем в Telegram.</p>
  <a class="button button-primary" href={telegramUrl}>Следить за анонсами <ArrowUpRight size={17} aria-hidden="true" /></a>
</div>
