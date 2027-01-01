import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { openDatabase, resolveDatabaseUrl, seedDatabaseFromFile } from '../server/db.ts';

export async function runSeed(rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')) {
  const seedPath = path.join(rootDir, 'db', 'seed.json');
  const url = resolveDatabaseUrl(rootDir);
  const db = openDatabase(url);
  try {
    const seeded = await seedDatabaseFromFile(db, seedPath);
    console.log(seeded ? 'Seeded PostgreSQL catalog from db/seed.json' : 'PostgreSQL catalog already populated');
    return seeded;
  } finally {
    await db.close();
  }
}

/* node:coverage disable */
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await runSeed();
}
/* node:coverage enable */
