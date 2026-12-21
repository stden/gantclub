import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { openDatabase, resolveDatabaseUrl, seedDatabaseFromFile } from '../server/db.ts';

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const seedPath = path.join(rootDir, 'db', 'seed.json');
const url = resolveDatabaseUrl(rootDir);
const db = openDatabase(url);
try {
  const seeded = await seedDatabaseFromFile(db, seedPath);
  console.log(seeded ? 'Seeded PostgreSQL catalog from db/seed.json' : 'PostgreSQL catalog already populated');
} finally {
  await db.close();
}
