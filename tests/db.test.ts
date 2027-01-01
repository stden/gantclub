import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  clearSiteCatalogCache,
  initDatabase,
  loadSiteCatalog,
  openDatabase,
  readArticlesCatalog,
  readEventsCatalog,
  readSiteTexts,
  resolveDatabaseUrl,
  seedDatabaseFromFile,
  writeArticlesCatalog,
  writeEventsCatalog,
} from '../server/db.ts';
import { openTestDb, resolveTestDatabaseUrl, SEED_PATH } from './pg-test-helper.ts';

test('upgrading the original IMO address preserves event content and other venues', async (t) => {
  const { db, cleanup } = await openTestDb({ seed: true });
  t.after(cleanup);
  const current = await readEventsCatalog(db);
  const preset = current.venues.find((v) => v.name === 'IMO Lounge')!;
  const party = current.events.find((e) => e.slug === 'christmas-party')!;
  assert.equal(preset.streetAddress, 'Lootsi 8');
  assert.deepEqual(party.venue, preset);
  const original = { ...preset, streetAddress: 'Lootsi 6', lat: 59.441518, lon: 24.766367 };
  const neighbor = { ...original, name: 'Another venue' };
  const notes = ['Custom event description'];
  await db.withTransaction((tx) => writeEventsCatalog(tx, {
    venues: [original, neighbor],
    events: [{ ...party, paragraphs: notes, venue: original }, { ...current.events[0], venue: neighbor }],
  }));
  await initDatabase(db);
  await initDatabase(db);
  const updated = await readEventsCatalog(db);
  assert.deepEqual(updated.venues, [preset, neighbor]);
  assert.deepEqual(updated.events[0], { ...party, paragraphs: notes });
  assert.deepEqual(updated.events[1].venue, neighbor);
});

test('resolveDatabaseUrl prefers env, then .env.admin, then .env.members, and throws when missing', async () => {
  const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-db-env-'));
  try {
    assert.equal(
      resolveDatabaseUrl(tmpDir, { DATABASE_URL: 'postgresql://u:p@127.0.0.1:5432/envdb' }),
      'postgresql://u:p@127.0.0.1:5432/envdb',
    );
    assert.throws(() => resolveDatabaseUrl(tmpDir, {}), /Missing DATABASE_URL/);

    await fs.writeFile(path.join(tmpDir, '.env.members'), 'DATABASE_URL=postgresql://u:p@127.0.0.1:5432/memdb\n');
    assert.equal(resolveDatabaseUrl(tmpDir, {}), 'postgresql://u:p@127.0.0.1:5432/memdb');

    await fs.writeFile(path.join(tmpDir, '.env.admin'), 'DATABASE_URL=\n');
    assert.equal(resolveDatabaseUrl(tmpDir, {}), 'postgresql://u:p@127.0.0.1:5432/memdb');

    await fs.writeFile(path.join(tmpDir, '.env.admin'), 'DATABASE_URL=postgresql://u:p@127.0.0.1:5432/admdb\n');
    assert.equal(resolveDatabaseUrl(tmpDir, {}), 'postgresql://u:p@127.0.0.1:5432/admdb');
  } finally {
    await fs.rm(tmpDir, { recursive: true, force: true });
  }
});

test('openDatabase validates schema name, supports transactions with rollback, and seeds idempotently', async (t) => {
  assert.throws(() => openDatabase(resolveTestDatabaseUrl(), 'bad;schema'), /Invalid PostgreSQL schema/);

  const handle = await openTestDb();
  t.after(() => handle.cleanup());

  const firstSeed = await seedDatabaseFromFile(handle.db, SEED_PATH);
  assert.equal(firstSeed, true);
  const secondSeed = await seedDatabaseFromFile(handle.db, SEED_PATH);
  assert.equal(secondSeed, false);

  const catalog = await readEventsCatalog(handle.db);
  assert.equal(catalog.venues.length, 6);
  assert.equal(catalog.events.length, 10);

  const seededArticles = await readArticlesCatalog(handle.db);
  assert.equal(seededArticles.length, 25);

  await handle.db.withTransaction(async (tx) => {
    await writeArticlesCatalog(tx, [seededArticles[0]]);
  });
  assert.equal((await readArticlesCatalog(handle.db)).length, 1);

  await handle.db.withTransaction(async (tx) => {
    await writeArticlesCatalog(tx, []);
  });
  assert.equal((await readArticlesCatalog(handle.db)).length, 0);

  await handle.db.withTransaction(async (tx) => {
    await writeArticlesCatalog(tx, seededArticles);
  });
  assert.equal((await readArticlesCatalog(handle.db)).length, 25);

  // Exercise empty arrays & minimal venue fields (all nullable columns null) and rollback path
  await assert.rejects(
    handle.db.withTransaction(async (tx) => {
      await writeEventsCatalog(tx, { venues: [], events: [] });
      assert.deepEqual(await readEventsCatalog(tx), { venues: [], events: [] });
      await writeEventsCatalog(tx, {
        venues: [{}],
        events: [{ ...catalog.events[0], endDate: undefined }],
      });
      const partial = await readEventsCatalog(tx);
      assert.deepEqual(partial.venues, [{}]);
      throw new Error('force rollback');
    }),
    /force rollback/,
  );

  const afterRollback = await readEventsCatalog(handle.db);
  assert.equal(afterRollback.events.length, 10);

  const publicTestDb = openDatabase(resolveTestDatabaseUrl());
  await seedDatabaseFromFile(publicTestDb, SEED_PATH);
  await publicTestDb.close();

  clearSiteCatalogCache();
  const loaded = await loadSiteCatalog({ connectionString: resolveTestDatabaseUrl(), forceReload: true });
  assert.equal(loaded.events.length, 10);
  assert.equal(loaded.articles.length, 25);
  assert.ok(loaded.articles.some((article) => article.slug === 'discussion-ideas'));
  assert.ok(loaded.articles.some((article) => article.slug === 'web-security-and-seo-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'modern-web-and-gantclub-stack'));
  assert.ok(loaded.articles.some((article) => article.slug === 'rust-and-svelte-profiling'));
  assert.ok(loaded.articles.some((article) => article.slug === 'ai-agents-security-and-design'));
  assert.ok(loaded.articles.some((article) => article.slug === 'local-llm-ollama-and-mcp'));
  assert.ok(loaded.articles.some((article) => article.slug === 'llm-providers-and-docker'));
  assert.ok(loaded.articles.some((article) => article.slug === 'ai-engineering-rag-agents-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'cloud-native-kubernetes-gitops-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'data-engineering-postgres-lakehouse-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'backend-systems-opentelemetry-zero-trust-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'formal-verification-aeneas-lean4-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'ai-security-red-teaming-sandboxing-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'ai-finops-inference-optimization-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'spec-driven-agentic-engineering-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'distributed-systems-consistency-resilience-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'sre-slo-chaos-incident-response-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'postgresql-internals-high-load-migrations-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'supply-chain-sbom-eu-cra-compliance-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'applied-cryptography-passkeys-pqc-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'local-first-sync-engines-wasm-webgpu-textbook'));
  assert.ok(loaded.articles.some((article) => article.slug === 'system-design-ddd-evolutionary-architecture-textbook'));
  const cached = await loadSiteCatalog({ connectionString: resolveTestDatabaseUrl() });
  assert.equal(cached.events.length, 10);
  assert.equal(cached.articles.length, 25);

  assert.deepEqual(await readSiteTexts(handle.db), {});
  await handle.db.query(
    "INSERT INTO site_texts (key, ru, en, et, uk) VALUES ('hero.eyebrow', 'Клуб', 'Club', 'Klubi', 'Клуб УК')",
  );
  assert.deepEqual(await readSiteTexts(handle.db), {
    'hero.eyebrow': { ru: 'Клуб', en: 'Club', et: 'Klubi', uk: 'Клуб УК' },
  });

  const { runSeed } = await import('../db/seed.mjs');
  const prevDbUrl = process.env.DATABASE_URL;
  try {
    process.env.DATABASE_URL = resolveTestDatabaseUrl();
    assert.equal(await runSeed(), false);
    process.env.DATABASE_URL = handle.schemaUrl;
    const tempDb = openDatabase(handle.schemaUrl);
    await tempDb.query('TRUNCATE events, articles, venues');
    await tempDb.close();
    assert.equal(await runSeed(), true);
  } finally {
    if (prevDbUrl === undefined) delete process.env.DATABASE_URL;
    else process.env.DATABASE_URL = prevDbUrl;
  }
});
