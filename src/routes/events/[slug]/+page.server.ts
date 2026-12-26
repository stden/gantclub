import { error } from '@sveltejs/kit';
import { loadSiteCatalog } from '../../../../server/db.ts';
import {
  filterEventDetailNeighbors,
  getSameTopicEvents,
  resolveEventTitleTag,
} from '../../../lib/events.ts';

export async function entries() {
  const { events } = await loadSiteCatalog();
  return events.map(({ slug }) => ({ slug }));
}

export const load = async ({ params }: { params: { slug: string } }) => {
  const { events } = await loadSiteCatalog();
  const event = events.find(({ slug }) => slug === params.slug);
  if (!event) error(404, 'Встреча не найдена');
  return {
    event,
    events: filterEventDetailNeighbors(events, event.slug),
    sameTopicEvents: getSameTopicEvents(events, event, new Date()),
    titleTag: resolveEventTitleTag(events, event),
  };
};
