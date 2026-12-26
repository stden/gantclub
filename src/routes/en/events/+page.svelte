<script lang="ts">
  import LocalizedEventsPage from '../../../lib/components/LocalizedEventsPage.svelte';
  import type { ClubEvent } from '../../../lib/events';

  let { data }: { data: { events: ClubEvent[] } } = $props();
</script>

<LocalizedEventsPage locale="en" events={data.events} />
