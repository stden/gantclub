import { formatLocalizedDate, localizeText, tallinnCalendarDay, type Locale, type LocalizedText } from './events.ts';

export type ArticleKind = 'article' | 'news';
export type ArticleStatus = 'published' | 'draft';

export interface ArticleImage {
  url: string;
  alt: string;
  width: number;
  height: number;
}

export interface ArticleRecord {
  id: string;
  slug: string;
  kind: ArticleKind;
  status: ArticleStatus;
  publishedAt: string;
  updatedAt?: string;
  author?: string;
  tags?: string[];
  title: LocalizedText;
  summary: LocalizedText;
  body: LocalizedText;
  image?: ArticleImage;
  sourceUrl?: string;
}

export interface ClubArticle {
  id: string;
  slug: string;
  kind: ArticleKind;
  status: ArticleStatus;
  publishedAt: string;
  updatedAt?: string;
  author?: string;
  tags?: string[];
  title: string;
  summary: string;
  body: string;
  image?: ArticleImage;
  sourceUrl?: string;
}

export const articleKindLabels: Record<ArticleKind, string> = {
  news: 'Новость',
  article: 'Статья',
};

export function articlePath(slug: string): string {
  return `/news/${slug}/`;
}

export function formatArticleDate(isoDate: string): string {
  return formatLocalizedDate(tallinnCalendarDay(new Date(isoDate)), 'ru', true);
}

export function splitArticleParagraphs(body: string): string[] {
  return body
    .split(/\r?\n\s*\r?\n/)
    .map((part) => part.trim())
    .filter(Boolean);
}

export type ArticleBlock =
  | { type: 'heading'; level: 2 | 3; id: string; text: string }
  | { type: 'list'; items: string[] }
  | { type: 'code'; code: string }
  | { type: 'image'; src: string; alt: string }
  | { type: 'paragraph'; text: string };

export function parseArticleBlocks(body: string): ArticleBlock[] {
  const blocks: ArticleBlock[] = [];
  const lines = body.split(/\r?\n/);
  let para: string[] = [];
  let list: string[] = [];
  let codeLines: string[] | null = null;
  let headingIndex = 0;

  const flushParagraph = () => {
    if (para.length > 0) {
      blocks.push({ type: 'paragraph', text: para.join(' ') });
      para = [];
    }
  };

  const flushList = () => {
    if (list.length > 0) {
      blocks.push({ type: 'list', items: list });
      list = [];
    }
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();

    if (codeLines !== null) {
      if (trimmed.startsWith('```')) {
        blocks.push({ type: 'code', code: codeLines.join('\n') });
        codeLines = null;
      } else {
        codeLines.push(rawLine);
      }
      continue;
    }

    if (trimmed.startsWith('```')) {
      flushParagraph();
      flushList();
      codeLines = [];
      continue;
    }

    if (!trimmed) {
      flushParagraph();
      flushList();
      continue;
    }

    if (trimmed.startsWith('## ')) {
      flushParagraph();
      flushList();
      headingIndex += 1;
      blocks.push({ type: 'heading', level: 2, id: `section-${headingIndex}`, text: trimmed.slice(3).trim() });
      continue;
    }

    if (trimmed.startsWith('### ')) {
      flushParagraph();
      flushList();
      headingIndex += 1;
      blocks.push({ type: 'heading', level: 3, id: `section-${headingIndex}`, text: trimmed.slice(4).trim() });
      continue;
    }

    const imageMatch = trimmed.match(/^!\[([^\]]+)\]\((\/images\/[a-zA-Z0-9/_.-]+\.(?:svg|webp|png|jpg|jpeg))\)$/);
    if (imageMatch) {
      flushParagraph();
      flushList();
      blocks.push({ type: 'image', alt: imageMatch[1].trim(), src: imageMatch[2] });
      continue;
    }

    if (trimmed.startsWith('- ') || trimmed.startsWith('• ')) {
      flushParagraph();
      list.push(trimmed.slice(2).trim());
      continue;
    }

    flushList();
    para.push(trimmed);
  }

  flushParagraph();
  flushList();
  if (codeLines !== null) {
    blocks.push({ type: 'code', code: codeLines.join('\n') });
  }

  return blocks;
}

export function validateArticles(records: readonly ArticleRecord[]): void {
  const ids = new Set<string>();
  const slugs = new Set<string>();

  for (const record of records) {
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(record.id)) {
      throw new Error(`Invalid article id: ${record.id}`);
    }
    if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(record.slug)) {
      throw new Error(`Invalid article slug: ${record.slug}`);
    }
    if (ids.has(record.id)) {
      throw new Error(`Duplicate article id: ${record.id}`);
    }
    if (slugs.has(record.slug)) {
      throw new Error(`Duplicate article slug: ${record.slug}`);
    }
    if (record.kind !== 'article' && record.kind !== 'news') {
      throw new Error(`Invalid article kind: ${record.kind}`);
    }
    if (record.status !== 'published' && record.status !== 'draft') {
      throw new Error(`Invalid article status: ${record.status}`);
    }
    if (!Number.isFinite(Date.parse(record.publishedAt))) {
      throw new Error(`Invalid article publishedAt: ${record.publishedAt}`);
    }
    if (record.updatedAt !== undefined && !Number.isFinite(Date.parse(record.updatedAt))) {
      throw new Error(`Invalid article updatedAt: ${record.updatedAt}`);
    }
    if (!localizeText(record.title)) {
      throw new Error(`Article ${record.id} requires a title`);
    }
    if (!localizeText(record.summary)) {
      throw new Error(`Article ${record.id} requires a summary`);
    }
    if (!localizeText(record.body)) {
      throw new Error(`Article ${record.id} requires a body`);
    }
    if (record.sourceUrl) {
      const parsed = new URL(record.sourceUrl);
      if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
        throw new Error(`Invalid article sourceUrl protocol: ${record.sourceUrl}`);
      }
    }
    ids.add(record.id);
    slugs.add(record.slug);
  }
}

export function normalizeArticleRecords(
  records: readonly ArticleRecord[],
  locale: Locale = 'ru',
): ClubArticle[] {
  validateArticles(records);
  return [...records]
    .sort((a, b) => Date.parse(b.publishedAt) - Date.parse(a.publishedAt))
    .map((record) => ({
      id: record.id,
      slug: record.slug,
      kind: record.kind,
      status: record.status,
      publishedAt: record.publishedAt,
      ...(record.updatedAt ? { updatedAt: record.updatedAt } : {}),
      ...(record.author ? { author: record.author } : {}),
      ...(record.tags?.length ? { tags: record.tags } : {}),
      title: localizeText(record.title, locale),
      summary: localizeText(record.summary, locale),
      body: localizeText(record.body, locale),
      ...(record.image ? { image: record.image } : {}),
      ...(record.sourceUrl ? { sourceUrl: record.sourceUrl } : {}),
    }));
}

export function toArticleSummary(article: ClubArticle): ClubArticle {
  return { ...article, body: '' };
}

export function getPublishedArticles(list: readonly ClubArticle[]): ClubArticle[] {
  return [...list]
    .filter((item) => item.status === 'published')
    .sort((a, b) => Date.parse(b.publishedAt) - Date.parse(a.publishedAt));
}

export function filterArticlesByKind(
  list: readonly ClubArticle[],
  kind: ArticleKind | '',
): ClubArticle[] {
  return kind ? list.filter((item) => item.kind === kind) : [...list];
}
