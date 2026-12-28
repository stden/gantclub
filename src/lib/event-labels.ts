import type { getEventStatus } from './events';

export const statusLabels = {
  upcoming: 'Предстоит',
  'registration-open': 'Запись открыта',
  'sold-out': 'Билетов нет',
  cancelled: 'Отменено',
  postponed: 'Перенесено',
  'in-progress': 'Встреча началась',
  completed: 'Завершено',
} satisfies Record<ReturnType<typeof getEventStatus>, string>;

export const languageNames = { ru: 'Русский', et: 'Эстонский', en: 'Английский', uk: 'Украинский' };
