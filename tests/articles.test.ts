import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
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
    '![Схема стека](/images/diagrams/tech-stack-ru.svg)',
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
    { type: 'image', alt: 'Схема стека', src: '/images/diagrams/tech-stack-ru.svg' },
    { type: 'paragraph', text: 'Финальный абзац' },
    { type: 'code', code: 'unclosed code at EOF' },
  ]);
});

test('db/seed.json ships the five new 4-language technical guides with TOC, WebP covers, and clean markup', () => {
  const newSlugs = [
    'modern-web-and-gantclub-stack',
    'rust-and-svelte-profiling',
    'ai-agents-security-and-design',
    'local-llm-ollama-and-mcp',
    'llm-providers-and-docker',
    'ai-engineering-rag-agents-textbook',
    'cloud-native-kubernetes-gitops-textbook',
    'data-engineering-postgres-lakehouse-textbook',
    'backend-systems-opentelemetry-zero-trust-textbook',
    'formal-verification-aeneas-lean4-textbook',
    'ai-security-red-teaming-sandboxing-textbook',
    'ai-finops-inference-optimization-textbook',
    'spec-driven-agentic-engineering-textbook',
    'distributed-systems-consistency-resilience-textbook',
    'sre-slo-chaos-incident-response-textbook',
    'postgresql-internals-high-load-migrations-textbook',
    'supply-chain-sbom-eu-cra-compliance-textbook',
    'applied-cryptography-passkeys-pqc-textbook',
    'local-first-sync-engines-wasm-webgpu-textbook',
    'system-design-ddd-evolutionary-architecture-textbook',
  ];
  const seed = JSON.parse(fs.readFileSync(path.resolve('db/seed.json'), 'utf8')) as {
    articles: ArticleRecord[];
  };
  validateArticles(seed.articles);

  const bySlug = new Map(seed.articles.map((article) => [article.slug, article]));
  const portRe = /\b(?:3842|11434|4183|8080|5432)\b/;

  for (const slug of newSlugs) {
    const raw = bySlug.get(slug);
    assert.ok(raw, `Missing seeded article: ${slug}`);
    assert.equal(raw.kind, 'article');
    assert.equal(raw.status, 'published');
    assert.ok(raw.image, `Missing cover image for ${slug}`);
    assert.equal(raw.image.width, 1200);
    assert.equal(raw.image.height, 675);
    const coverPath = path.resolve('static', raw.image.url.replace(/^\/+/, ''));
    assert.ok(fs.existsSync(coverPath) && fs.statSync(coverPath).size > 0, `Missing cover file: ${coverPath}`);

    for (const locale of ['ru', 'en', 'et', 'uk'] as const) {
      assert.ok(raw.title[locale]?.trim(), `Missing title.${locale} for ${slug}`);
      assert.ok(raw.summary[locale]?.trim(), `Missing summary.${locale} for ${slug}`);
      const body: string = raw.body[locale]?.trim() ?? '';
      assert.ok(body.length > 0, `Missing body.${locale} for ${slug}`);
      assert.equal(body.includes('**'), false, `Raw ** found in ${slug} (${locale})`);
      assert.equal(/\n\|.*\|/.test(body), false, `Raw pipe table found in ${slug} (${locale})`);
      assert.equal(portRe.test(body), false, `Hardcoded port found in ${slug} (${locale})`);
      const h2Count = parseArticleBlocks(body).filter(
        (block) => block.type === 'heading' && block.level === 2,
      ).length;
      assert.ok(h2Count >= 3, `Expected >= 3 h2 sections in ${slug} (${locale}), got ${h2Count}`);
    }

    const [normalized] = normalizeArticleRecords([raw]);
    const schema = articleSchema(normalized);
    assert.equal(schema['@type'], 'Article');
    assert.equal(schema.url, `${siteOrigin}/news/${slug}/`);
  }
});
