import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  articleKindLabels,
  articlePath,
  filterArticlesByKind,
  formatArticleDate,
  getPublishedArticles,
  normalizeArticleRecords,
  parseArticleBlocks,
  splitArticleParagraphs,
  toArticleSummary,
  validateArticles,
  type ArticleRecord,
} from '../src/lib/articles.ts';
import { articleListSchema, articleSchema, siteOrigin } from '../src/lib/site.ts';

const baseArticle: ArticleRecord = {
  id: 'gant-news-one',
  slug: 'news-one',
  kind: 'news',
  status: 'published',
  publishedAt: '2026-12-16T10:00:00+02:00',
  author: 'GANT Club',
  tags: ['клуб', 'Таллинн'],
  title: { ru: 'Первая новость', en: 'First news' },
  summary: { ru: 'Короткое описание первой новости.' },
  body: { ru: 'Первый абзац.\n\nВторой абзац.' },
  image: { url: '/images/og-cover.jpg', alt: 'Обложка', width: 1200, height: 630 },
  sourceUrl: 'https://t.me/GantClub',
};

const secondArticle: ArticleRecord = {
  id: 'gant-article-two',
  slug: 'article-two',
  kind: 'article',
  status: 'published',
  publishedAt: '2026-12-10T10:00:00+02:00',
  updatedAt: '2026-12-12T10:00:00+02:00',
  title: { ru: 'Статья клуба' },
  summary: { ru: 'Описание статьи.' },
  body: { ru: 'Текст статьи.' },
};

const draftArticle: ArticleRecord = {
  id: 'gant-draft-three',
  slug: 'draft-three',
  kind: 'news',
  status: 'draft',
  publishedAt: '2026-12-20T10:00:00+02:00',
  title: { ru: 'Черновик' },
  summary: { ru: 'Не опубликован.' },
  body: { ru: 'Внутренний текст.' },
};

test('article helpers normalize, sort, filter, format dates, and split paragraphs', () => {
  assert.equal(articlePath('news-one'), '/news/news-one/');
  assert.equal(articleKindLabels.news, 'Новость');
  assert.equal(articleKindLabels.article, 'Статья');
  assert.match(formatArticleDate('2026-12-16T10:00:00+02:00'), /2026/);
  assert.deepEqual(splitArticleParagraphs('A\n\n  \n\nB\r\n\r\nC'), ['A', 'B', 'C']);

  const normalized = normalizeArticleRecords([secondArticle, baseArticle, draftArticle], 'ru');
  assert.deepEqual(
    normalized.map((item) => item.id),
    ['gant-draft-three', 'gant-news-one', 'gant-article-two'],
  );
  assert.equal(normalized[1].author, 'GANT Club');
  assert.deepEqual(normalized[1].tags, ['клуб', 'Таллинн']);
  assert.equal(normalized[1].sourceUrl, 'https://t.me/GantClub');
  assert.equal(normalized[2].updatedAt, '2026-12-12T10:00:00+02:00');
  assert.equal(normalized[2].image, undefined);

  const enNormalized = normalizeArticleRecords([baseArticle], 'en');
  assert.equal(enNormalized[0].title, 'First news');

  const published = getPublishedArticles(normalized);
  assert.deepEqual(
    published.map((item) => item.id),
    ['gant-news-one', 'gant-article-two'],
  );
  assert.equal(filterArticlesByKind(published, '').length, 2);
  assert.equal(filterArticlesByKind(published, 'news').length, 1);
  assert.equal(filterArticlesByKind(published, 'article').length, 1);
});

test('validateArticles rejects invalid ids, slugs, duplicates, kinds, statuses, dates, text, and URLs', () => {
  assert.throws(() => validateArticles([{ ...baseArticle, id: 'BAD ID' }]), /Invalid article id/);
  assert.throws(() => validateArticles([{ ...baseArticle, slug: 'BAD_SLUG' }]), /Invalid article slug/);
  assert.throws(() => validateArticles([baseArticle, { ...baseArticle, slug: 'other' }]), /Duplicate article id/);
  assert.throws(() => validateArticles([baseArticle, { ...baseArticle, id: 'other' }]), /Duplicate article slug/);
  assert.throws(
    () => validateArticles([{ ...baseArticle, kind: 'blog' as unknown as ArticleRecord['kind'] }]),
    /Invalid article kind/,
  );
  assert.throws(
    () => validateArticles([{ ...baseArticle, status: 'hidden' as unknown as ArticleRecord['status'] }]),
    /Invalid article status/,
  );
  assert.throws(() => validateArticles([{ ...baseArticle, publishedAt: 'nope' }]), /Invalid article publishedAt/);
  assert.throws(() => validateArticles([{ ...baseArticle, updatedAt: 'nope' }]), /Invalid article updatedAt/);
  assert.throws(() => validateArticles([{ ...baseArticle, title: {} }]), /requires a title/);
  assert.throws(() => validateArticles([{ ...baseArticle, summary: {} }]), /requires a summary/);
  assert.throws(() => validateArticles([{ ...baseArticle, body: {} }]), /requires a body/);
  assert.throws(
    // eslint-disable-next-line no-script-url -- Negative test verifying javascript: URLs are rejected.
    () => validateArticles([{ ...baseArticle, sourceUrl: 'javascript:alert(1)' }]),
    /Invalid article sourceUrl protocol/,
  );
});

test('articleSchema and articleListSchema emit valid Schema.org JSON-LD', () => {
  const [news, article] = getPublishedArticles(normalizeArticleRecords([baseArticle, secondArticle]));
  const newsSchema = articleSchema(news);
  assert.equal(newsSchema['@type'], 'NewsArticle');
  assert.equal(newsSchema.url, `${siteOrigin}/news/news-one/`);
  assert.equal(newsSchema.dateModified, news.publishedAt);
  assert.deepEqual(newsSchema.image, [`${siteOrigin}/images/og-cover.jpg`]);
  assert.equal(newsSchema.author.name, 'GANT Club');

  const artSchema = articleSchema(article);
  assert.equal(artSchema['@type'], 'Article');
  assert.equal(artSchema.dateModified, article.updatedAt);
  assert.deepEqual(artSchema.image, [`${siteOrigin}/images/og-cover.jpg`]);
  assert.equal(artSchema.author.name, 'GANT Club');

  const listSchema = articleListSchema([news, article]);
  assert.equal(listSchema['@type'], 'ItemList');
  assert.equal(listSchema.itemListElement.length, 2);

  const summary = toArticleSummary(news);
  assert.equal(summary.title, news.title);
  assert.equal(summary.summary, news.summary);
  assert.equal(summary.body, '');
});

test('parseArticleBlocks parses headings, lists, multi-line paragraphs, and fenced code blocks', () => {
  assert.deepEqual(parseArticleBlocks('   \n\n  '), []);

  const body = [
    '## Глава 1',
    'Первая строка',
    'вторая строка.',
    '',
    '### Раздел 1.1',
    '- Первый пункт',
    '• Второй пункт',
    '',
    '```http',
    'X-Content-Type-Options: nosniff',
    '```',
    '',
    'Финальный абзац',
    '```',
    'unclosed code at EOF',
  ].join('\n');

  assert.deepEqual(parseArticleBlocks(body), [
    { type: 'heading', level: 2, id: 'section-1', text: 'Глава 1' },
    { type: 'paragraph', text: 'Первая строка вторая строка.' },
    { type: 'heading', level: 3, id: 'section-2', text: 'Раздел 1.1' },
    { type: 'list', items: ['Первый пункт', 'Второй пункт'] },
    { type: 'code', code: 'X-Content-Type-Options: nosniff' },
    { type: 'paragraph', text: 'Финальный абзац' },
    { type: 'code', code: 'unclosed code at EOF' },
  ]);
});
