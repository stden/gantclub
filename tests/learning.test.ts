import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import type { ClubArticle } from '../src/lib/articles.ts';
import {
  ANTHOLOGY_PDF_PATH,
  articlePdfPath,
  REPO_DOC_PDFS,
  repoDocPdfPath,
} from '../src/lib/pdf-catalog.ts';
import {
  ARCHITECTURE_DIAGRAMS,
  buildLearningModules,
  estimateReadingMinutes,
  LEARN_PROGRESS_KEY,
  LEARNING_TRACKS,
  readCompletedModules,
  toggleCompletedModule,
} from '../src/lib/learning.ts';

function makeArticle(overrides: Partial<ClubArticle> = {}): ClubArticle {
  return {
    id: 'art-1',
    slug: 'ai-engineering-rag-agents-textbook',
    kind: 'article',
    status: 'published',
    publishedAt: '2026-12-30T10:34:00+02:00',
    title: 'AI Engineering',
    summary: 'Summary text',
    body: [
      'Введение.',
      '![Diagram](/images/diagrams/ai-agents-rag-architecture-ru.svg)',
      '## Глава 1',
      'Текст первой главы.',
      '## Глава 2',
      'Текст второй главы.',
    ].join('\n\n'),
    image: { url: '/images/gallery/article-ai-engineering-rag-agents.webp', alt: 'AI cover', width: 1200, height: 675 },
    ...overrides,
  };
}

test('estimateReadingMinutes enforces a 4-minute floor and scales with word count', () => {
  assert.equal(estimateReadingMinutes('Короткая заметка'), 4);
  const longBody = Array.from({ length: 1080 }, () => 'слово').join(' ');
  assert.equal(estimateReadingMinutes(longBody), 6);
});

test('buildLearningModules joins tracks, handles filters, drafts, and missing diagrams', () => {
  assert.ok(LEARNING_TRACKS.length >= 4);
  assert.ok(ARCHITECTURE_DIAGRAMS.length >= 6);

  const articles: ClubArticle[] = [
    makeArticle(),
    makeArticle({
      id: 'art-2',
      slug: 'modern-web-and-gantclub-stack',
      title: 'Web Stack',
      body: '## Раздел 1\n\nБез встроенной картинки.',
      image: undefined,
    }),
    makeArticle({
      id: 'art-draft',
      slug: 'cloud-native-kubernetes-gitops-textbook',
      status: 'draft',
    }),
  ];

  const allGroups = buildLearningModules(articles);
  assert.equal(allGroups.length, 2);
  assert.equal(allGroups[0].modules[0].chaptersCount, 2);
  assert.equal(
    allGroups[0].modules[0].diagramSrc,
    '/images/diagrams/ai-agents-rag-architecture-ru.svg',
  );
  assert.equal(allGroups[1].modules[0].diagramSrc, undefined);

  const filtered = buildLearningModules(articles, 'ai-agents');
  assert.equal(filtered.length, 1);
  assert.equal(filtered[0].id, 'ai-agents');
  assert.deepEqual(buildLearningModules(articles, 'cloud-data'), []);
});

test('readCompletedModules and toggleCompletedModule handle valid, corrupt, and throwing storage', () => {
  assert.deepEqual(readCompletedModules(null), []);

  const data = new Map<string, string>();
  const storage = {
    getItem(key: string) {
      return data.get(key) ?? null;
    },
    setItem(key: string, value: string) {
      data.set(key, value);
    },
  };

  assert.deepEqual(readCompletedModules(storage), []);
  data.set(LEARN_PROGRESS_KEY, 'not-json');
  assert.deepEqual(readCompletedModules(storage), []);

  data.set(LEARN_PROGRESS_KEY, '{"bad":true}');
  assert.deepEqual(readCompletedModules(storage), []);

  data.set(LEARN_PROGRESS_KEY, JSON.stringify(['a', '', 123, 'b']));
  assert.deepEqual(readCompletedModules(storage), ['a', 'b']);

  const added = toggleCompletedModule(['a'], 'b', storage);
  assert.deepEqual(added, ['a', 'b']);
  assert.deepEqual(readCompletedModules(storage), ['a', 'b']);

  const removed = toggleCompletedModule(added, 'a', storage);
  assert.deepEqual(removed, ['b']);
  assert.deepEqual(toggleCompletedModule(removed, 'c', null), ['b', 'c']);

  const throwingStorage = {
    setItem() {
      throw new Error('QuotaExceededError');
    },
  };
  assert.deepEqual(toggleCompletedModule(['b'], 'c', throwingStorage), ['b', 'c']);
});

test('pdf-catalog resolves anthology, article, and repository doc PDF paths cleanly', () => {
  assert.equal(ANTHOLOGY_PDF_PATH, '/pdf/gantclub-complete-textbooks-ru.pdf');
  assert.equal(articlePdfPath('rust and svelte'), '/pdf/articles/rust%20and%20svelte.pdf');
  assert.equal(repoDocPdfPath('security'), '/pdf/docs/security.pdf');
  assert.ok(REPO_DOC_PDFS.length >= 16);
  for (const doc of REPO_DOC_PDFS) {
    assert.ok(fs.existsSync(path.resolve(doc.docPath)), `Missing doc for PDF: ${doc.docPath}`);
  }
});

test('all learning track slugs and architectural diagram SVGs exist on disk and in seed.json', () => {
  const seed = JSON.parse(fs.readFileSync(path.resolve('db/seed.json'), 'utf8')) as {
    articles: Array<{ slug: string; kind: string; status: string }>;
  };
  const publishedArticleSlugs = new Set(
    seed.articles.filter((a) => a.kind === 'article' && a.status === 'published').map((a) => a.slug),
  );
  assert.ok(ARCHITECTURE_DIAGRAMS.length >= 16);
  for (const track of LEARNING_TRACKS) {
    for (const slug of track.slugs) {
      assert.ok(publishedArticleSlugs.has(slug), `Missing published article for track slug: ${slug}`);
    }
  }
  for (const diagram of ARCHITECTURE_DIAGRAMS) {
    assert.ok(publishedArticleSlugs.has(diagram.articleSlug), `Missing article for diagram: ${diagram.articleSlug}`);
    const svgPath = path.resolve('static', diagram.src.replace(/^\/+/, ''));
    assert.ok(fs.existsSync(svgPath) && fs.statSync(svgPath).size > 0, `Missing diagram SVG: ${svgPath}`);
  }
});
