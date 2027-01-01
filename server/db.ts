import fs from 'node:fs';
import fsPromises from 'node:fs/promises';
import path from 'node:path';
import { parseEnv } from 'node:util';
import pg from 'pg';
import {
  normalizeArticleRecords,
  type ArticleRecord,
  type ClubArticle,
} from '../src/lib/articles.ts';
import {
  normalizeEventRecords,
  type EventRecord,
  type EventVenue,
  type IdentifiedEvent,
} from '../src/lib/events.ts';

export interface PgQueryResult<T extends pg.QueryResultRow = pg.QueryResultRow> {
  rows: T[];
  rowCount: number | null;
}

export interface PgQueryable {
  query<T extends pg.QueryResultRow = pg.QueryResultRow>(
    text: string,
    values?: unknown[],
  ): Promise<PgQueryResult<T>>;
}

export interface PgDatabase extends PgQueryable {
  withTransaction<T>(fn: (client: PgQueryable) => Promise<T>): Promise<T>;
  close(): Promise<void>;
}

export interface EventsCatalogPayload {
  venues: EventVenue[];
  events: EventRecord[];
  articles?: ArticleRecord[];
}

export type SiteTextsMap = Record<string, { ru?: string; en?: string; et?: string; uk?: string }>;

export interface SiteCatalog {
  venues: EventVenue[];
  events: IdentifiedEvent[];
  rawEvents: EventRecord[];
  articles: ClubArticle[];
  rawArticles: ArticleRecord[];
  siteTexts: SiteTextsMap;
}

const SCHEMA_SQL = `
CREATE TABLE IF NOT EXISTS venues (
  position INTEGER PRIMARY KEY,
  name TEXT,
  street_address TEXT,
  postal_code TEXT,
  district TEXT,
  lat DOUBLE PRECISION,
  lon DOUBLE PRECISION
);

CREATE TABLE IF NOT EXISTS events (
  position INTEGER NOT NULL,
  id TEXT PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  start_date TEXT NOT NULL,
  end_date TEXT,
  status TEXT NOT NULL,
  category TEXT NOT NULL,
  payload JSONB NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS events_position_idx ON events(position);

CREATE TABLE IF NOT EXISTS event_backups (
  filename TEXT PRIMARY KEY,
  created_at TIMESTAMPTZ NOT NULL,
  payload JSONB NOT NULL,
  size_bytes INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS articles (
  position INTEGER NOT NULL,
  id TEXT PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL CHECK (kind IN ('article', 'news')),
  status TEXT NOT NULL CHECK (status IN ('published', 'draft')),
  published_at TEXT NOT NULL,
  payload JSONB NOT NULL,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS articles_position_idx ON articles(position);

CREATE TABLE IF NOT EXISTS article_backups (
  filename TEXT PRIMARY KEY,
  created_at TIMESTAMPTZ NOT NULL,
  payload JSONB NOT NULL,
  size_bytes INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS members (
  email TEXT PRIMARY KEY,
  id TEXT NOT NULL UNIQUE,
  profile JSONB NOT NULL,
  updated BIGINT NOT NULL,
  role TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('member', 'admin'))
);

ALTER TABLE members
  ADD COLUMN IF NOT EXISTS role TEXT NOT NULL DEFAULT 'member'
  CHECK (role IN ('member', 'admin'));
CREATE INDEX IF NOT EXISTS members_updated_idx ON members(updated DESC);

CREATE TABLE IF NOT EXISTS identities (
  provider TEXT NOT NULL,
  subject TEXT NOT NULL,
  email TEXT NOT NULL REFERENCES members(email) ON DELETE CASCADE,
  PRIMARY KEY (provider, subject),
  UNIQUE (provider, email)
);

CREATE TABLE IF NOT EXISTS sessions (
  token TEXT PRIMARY KEY,
  email TEXT NOT NULL REFERENCES members(email) ON DELETE CASCADE,
  expires BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_expiry ON sessions(expires);

CREATE TABLE IF NOT EXISTS flows (
  token TEXT PRIMARY KEY,
  data JSONB NOT NULL,
  expires BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS flows_expiry ON flows(expires);

CREATE TABLE IF NOT EXISTS applications (
  email TEXT PRIMARY KEY,
  profile JSONB NOT NULL,
  updated BIGINT NOT NULL,
  access_hash TEXT NOT NULL,
  session_hash TEXT UNIQUE,
  expires BIGINT
);

CREATE TABLE IF NOT EXISTS member_email_codes (
  binding_hash BYTEA PRIMARY KEY,
  code_hash BYTEA,
  email TEXT NOT NULL,
  issued_at BIGINT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS member_email_rate ON member_email_codes(email, issued_at);
CREATE INDEX IF NOT EXISTS member_email_time ON member_email_codes(issued_at);

CREATE TABLE IF NOT EXISTS site_texts (
  key TEXT PRIMARY KEY,
  ru TEXT NOT NULL DEFAULT '',
  en TEXT NOT NULL DEFAULT '',
  et TEXT NOT NULL DEFAULT '',
  uk TEXT NOT NULL DEFAULT '',
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
ALTER TABLE site_texts ADD COLUMN IF NOT EXISTS uk TEXT NOT NULL DEFAULT '';

CREATE TABLE IF NOT EXISTS site_metrics_daily (
  metric_date DATE NOT NULL,
  event_kind TEXT NOT NULL CHECK (event_kind IN ('pageview', 'ticket_click', 'telegram_click', 'calendar_click', 'map_click')),
  page_path TEXT NOT NULL,
  target TEXT NOT NULL DEFAULT '',
  hits BIGINT NOT NULL DEFAULT 0,
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  PRIMARY KEY (metric_date, event_kind, page_path, target)
);
CREATE INDEX IF NOT EXISTS site_metrics_daily_date_idx ON site_metrics_daily(metric_date DESC);

-- Existing catalogs are never reseeded. Correct only the original IMO address
-- in the venue preset and the embedded copy used by the Christmas Party.
UPDATE venues
SET street_address = 'Lootsi 8', lat = 59.4415803, lon = 24.7658379
WHERE name = 'IMO Lounge' AND street_address = 'Lootsi 6';

UPDATE events
SET payload = jsonb_set(payload, '{venue}', (payload->'venue') ||
    '{"streetAddress":"Lootsi 8","lat":59.4415803,"lon":24.7658379}'::jsonb),
    updated_at = now()
WHERE slug = 'christmas-party'
  AND payload->'venue' @> '{"name":"IMO Lounge","streetAddress":"Lootsi 6"}'::jsonb;
`;

function readDatabaseUrlFromEnvFile(filePath: string): string | undefined {
  if (!fs.existsSync(filePath)) return undefined;
  const parsed = parseEnv(fs.readFileSync(filePath, 'utf8'));
  const value = parsed.DATABASE_URL?.trim();
  return value || undefined;
}

export function resolveDatabaseUrl(
  rootDir: string = process.cwd(),
  env: Record<string, string | undefined> = process.env,
): string {
  const fromEnv = env.DATABASE_URL?.trim();
  if (fromEnv) return fromEnv;
  for (const name of ['.env.admin', '.env.members']) {
    const candidate = readDatabaseUrlFromEnvFile(path.join(rootDir, name));
    if (candidate) return candidate;
  }
  throw new Error('Missing DATABASE_URL in environment, .env.admin, or .env.members');
}

export function openDatabase(connectionString: string, schema?: string): PgDatabase {
  if (schema && !/^[a-z_][a-z0-9_]*$/.test(schema)) {
    throw new Error(`Invalid PostgreSQL schema name: ${schema}`);
  }
  const pool = new pg.Pool({
    connectionString,
    max: 10,
    allowExitOnIdle: true,
    ...(schema ? { options: `-c search_path=${schema},public` } : {}),
  });

  return {
    query<T extends pg.QueryResultRow = pg.QueryResultRow>(text: string, values?: unknown[]) {
      return pool.query<T>(text, values);
    },
    async withTransaction<T>(fn: (client: PgQueryable) => Promise<T>): Promise<T> {
      const client = await pool.connect();
      let result: T;
      try {
        await client.query('BEGIN');
        result = await fn(client);
        await client.query('COMMIT');
      } catch (err) {
        await client.query('ROLLBACK');
        throw err;
      } finally {
        client.release();
      }
      return result;
    },
    async close() {
      await pool.end();
    },
  };
}

export async function initDatabase(db: PgQueryable): Promise<void> {
  await db.query(SCHEMA_SQL);
}

interface VenueRow extends pg.QueryResultRow {
  name: string | null;
  street_address: string | null;
  postal_code: string | null;
  district: string | null;
  lat: number | null;
  lon: number | null;
}

interface EventRow extends pg.QueryResultRow {
  payload: EventRecord;
}

interface ArticleRow extends pg.QueryResultRow {
  payload: ArticleRecord;
}

interface SiteTextRow extends pg.QueryResultRow {
  key: string;
  ru: string;
  en: string;
  et: string;
  uk: string;
}

export async function readSiteTexts(db: PgQueryable): Promise<SiteTextsMap> {
  const res = await db.query<SiteTextRow>('SELECT key, ru, en, et, uk FROM site_texts ORDER BY key ASC');
  const map: SiteTextsMap = {};
  for (const row of res.rows) {
    map[row.key] = { ru: row.ru, en: row.en, et: row.et, uk: row.uk };
  }
  return map;
}

export async function readArticlesCatalog(db: PgQueryable): Promise<ArticleRecord[]> {
  const articlesRes = await db.query<ArticleRow>(
    'SELECT payload FROM articles ORDER BY position ASC',
  );
  return articlesRes.rows.map((row) => row.payload);
}

export async function writeArticlesCatalog(
  client: PgQueryable,
  articles: readonly ArticleRecord[],
): Promise<void> {
  await client.query('DELETE FROM articles');
  if (articles.length === 0) return;

  await client.query(
    `INSERT INTO articles (position, id, slug, kind, status, published_at, payload)
     SELECT pos, id, slug, kind, status, published_at, payload::jsonb
     FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[])
       AS t(pos, id, slug, kind, status, published_at, payload)`,
    [
      articles.map((_, i) => i),
      articles.map((art) => art.id),
      articles.map((art) => art.slug),
      articles.map((art) => art.kind),
      articles.map((art) => art.status),
      articles.map((art) => art.publishedAt),
      articles.map((art) => JSON.stringify(art)),
    ],
  );
}

export async function readEventsCatalog(db: PgQueryable): Promise<EventsCatalogPayload> {
  const [venuesRes, eventsRes] = await Promise.all([
    db.query<VenueRow>(
      'SELECT name, street_address, postal_code, district, lat, lon FROM venues ORDER BY position ASC',
    ),
    db.query<EventRow>('SELECT payload FROM events ORDER BY position ASC'),
  ]);

  const venues: EventVenue[] = venuesRes.rows.map((row) => {
    const out: EventVenue = {};
    if (row.name !== null) out.name = row.name;
    if (row.street_address !== null) out.streetAddress = row.street_address;
    if (row.postal_code !== null) out.postalCode = row.postal_code;
    if (row.district !== null) out.district = row.district;
    if (row.lat !== null) out.lat = row.lat;
    if (row.lon !== null) out.lon = row.lon;
    return out;
  });

  const events: EventRecord[] = eventsRes.rows.map((row) => row.payload);
  return { venues, events };
}

export async function writeEventsCatalog(
  client: PgQueryable,
  payload: { venues: readonly EventVenue[]; events: readonly EventRecord[] },
): Promise<void> {
  await client.query('DELETE FROM events');
  await client.query('DELETE FROM venues');

  if (payload.venues.length > 0) {
    await client.query(
      `INSERT INTO venues (position, name, street_address, postal_code, district, lat, lon)
       SELECT * FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::float8[], $7::float8[])`,
      [
        payload.venues.map((_, i) => i),
        payload.venues.map((v) => v.name ?? null),
        payload.venues.map((v) => v.streetAddress ?? null),
        payload.venues.map((v) => v.postalCode ?? null),
        payload.venues.map((v) => v.district ?? null),
        payload.venues.map((v) => v.lat ?? null),
        payload.venues.map((v) => v.lon ?? null),
      ],
    );
  }

  if (payload.events.length > 0) {
    await client.query(
      `INSERT INTO events (position, id, slug, start_date, end_date, status, category, payload)
       SELECT pos, id, slug, start_date, end_date, status, category, payload::jsonb
       FROM UNNEST($1::int4[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[], $7::text[], $8::text[])
         AS t(pos, id, slug, start_date, end_date, status, category, payload)`,
      [
        payload.events.map((_, i) => i),
        payload.events.map((ev) => ev.id),
        payload.events.map((ev) => ev.slug),
        payload.events.map((ev) => ev.startDate),
        payload.events.map((ev) => ev.endDate ?? null),
        payload.events.map((ev) => ev.status),
        payload.events.map((ev) => ev.category),
        payload.events.map((ev) => JSON.stringify(ev)),
      ],
    );
  }
}

export async function seedDatabaseFromFile(db: PgDatabase, seedPath: string): Promise<boolean> {
  await initDatabase(db);
  const raw = await fsPromises.readFile(seedPath, 'utf8');
  const parsed = JSON.parse(raw) as EventsCatalogPayload;
  let seeded = false;

  const existingEvents = await db.query<{ c: string }>('SELECT COUNT(*)::text AS c FROM events');
  if (Number(existingEvents.rows[0].c) === 0) {
    normalizeEventRecords(parsed.events);
    await db.withTransaction((client) => writeEventsCatalog(client, parsed));
    seeded = true;
  }

  const existingArticles = await db.query<{ c: string }>('SELECT COUNT(*)::text AS c FROM articles');
  if (Number(existingArticles.rows[0].c) === 0 && Array.isArray(parsed.articles) && parsed.articles.length > 0) {
    normalizeArticleRecords(parsed.articles);
    await db.withTransaction((client) => writeArticlesCatalog(client, parsed.articles!));
    seeded = true;
  }

  return seeded;
}

const catalogCache = new Map<string, Promise<SiteCatalog>>();

export function clearSiteCatalogCache(): void {
  catalogCache.clear();
}

export function loadSiteCatalog(options?: {
  rootDir?: string;
  env?: Record<string, string | undefined>;
  connectionString?: string;
  forceReload?: boolean;
}): Promise<SiteCatalog> {
  const connectionString =
    options?.connectionString ?? resolveDatabaseUrl(options?.rootDir, options?.env);
  if (options?.forceReload) {
    catalogCache.delete(connectionString);
  }
  let cached = catalogCache.get(connectionString);
  if (!cached) {
    cached = (async () => {
      const db = openDatabase(connectionString);
      try {
        await initDatabase(db);
        const [{ venues, events: rawEvents }, rawArticles, siteTexts] = await Promise.all([
          readEventsCatalog(db),
          readArticlesCatalog(db),
          readSiteTexts(db),
        ]);
        const events = normalizeEventRecords(rawEvents);
        const articles = normalizeArticleRecords(rawArticles);
        return { venues, events, rawEvents, articles, rawArticles, siteTexts };
      } finally {
        await db.close();
      }
    })();
    catalogCache.set(connectionString, cached);
  }
  return cached;
}
