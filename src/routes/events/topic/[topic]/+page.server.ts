import { error } from '@sveltejs/kit';
import { loadSiteCatalog } from '../../../../../server/db.ts';
import { getSchedule, toEventSummary } from '../../../../lib/events.ts';
import { findTopicBySlug, getTopicHubs } from '../../../../lib/topics.ts';

export function entries() {
  return getTopicHubs().map(({ slug }) => ({ topic: slug }));
}

export const load = async ({ params }: { params: { topic: string } }) => {
  const topic = findTopicBySlug(params.topic);
  if (!topic) error(404, 'Тема не найдена');

  const { events } = await loadSiteCatalog();
  const topicEvents = events.filter((item) => item.category === topic.category);
  const { upcoming } = getSchedule(new Date(), events);
  return {
    topic,
    events: topicEvents.map(toEventSummary),
    clubUpcoming: upcoming.slice(0, 3).map(toEventSummary),
  };
};
