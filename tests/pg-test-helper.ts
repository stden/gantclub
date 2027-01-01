import crypto from 'node:crypto';
import path from 'node:path';
import {
  initDatabase,
  openDatabase,
  resolveDatabaseUrl,
  seedDatabaseFromFile,
  type PgDatabase,
} from '../server/db.ts';

export const SEED_PATH = path.resolve('db/seed.json');

export function resolveTestDatabaseUrl(): string {
  const explicit = process.env.TEST_DATABASE_URL?.trim() || process.env.DATABASE_URL?.trim();
  if (explicit) return explicit;
  const prod = resolveDatabaseUrl(process.cwd());
  return prod.replace(/\/gantclub(\?.*)?$/, '/gantclub_test$1');
}

export interface TestPgHandle {
  db: PgDatabase;
  schema: string;
  databaseUrl: string;
  schemaUrl: string;
  cleanup: () => Promise<void>;
}

export async function openTestDb(options?: { seed?: boolean }): Promise<TestPgHandle> {
  const baseUrl = resolveTestDatabaseUrl();
  const schema = `t_${crypto.randomBytes(6).toString('hex')}`;
  const adminDb = openDatabase(baseUrl);
  await adminDb.query(`CREATE SCHEMA ${schema}`);
  await adminDb.close();

  const db = openDatabase(baseUrl, schema);
  await initDatabase(db);
  if (options?.seed) {
    await seedDatabaseFromFile(db, SEED_PATH);
  }

  const parsed = new URL(baseUrl);
  parsed.searchParams.set('options', `-c search_path=${schema},public`);

  return {
    db,
    schema,
    databaseUrl: baseUrl,
    schemaUrl: parsed.toString(),
    async cleanup() {
      await db.close();
      const dropDb = openDatabase(baseUrl);
      try {
        await dropDb.query(`DROP SCHEMA IF EXISTS ${schema} CASCADE`);
      } finally {
        await dropDb.close();
      }
    },
  };
}
