import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/**
 * @param {{ envPath?: string; username?: string; password?: string; mcpAdminToken?: string }} options
 */
export async function writeAdminCredentials({
  envPath = path.resolve('.env.admin'),
  username,
  password,
  mcpAdminToken,
}) {
  if (!username || !password || password.length < 10) {
    throw new Error('Username and password (min 10 chars) are required');
  }

  let existingSecret = '';
  let existingMcpToken = '';
  let existingDatabaseUrl = '';
  try {
    const existing = await fs.readFile(envPath, 'utf8');
    const match = existing.match(/^SESSION_SECRET=(.+)$/m);
    if (match) existingSecret = match[1].trim();
    const mcpMatch = existing.match(/^MCP_ADMIN_TOKEN=(.+)$/m);
    if (mcpMatch) existingMcpToken = mcpMatch[1].trim();
    const dbMatch = existing.match(/^DATABASE_URL=(.+)$/m);
    if (dbMatch) existingDatabaseUrl = dbMatch[1].trim();
  } catch {
    // File does not exist yet
  }

  const salt = crypto.randomBytes(16).toString('hex');
  const derived = crypto.scryptSync(password, salt, 64).toString('hex');
  const sessionSecret = existingSecret || crypto.randomBytes(32).toString('hex');
  const tokenLine = mcpAdminToken?.trim() || existingMcpToken;

  const lines = [
    `ADMIN_USER=${username}`,
    `ADMIN_PASSWORD_HASH=${salt}:${derived}`,
    `SESSION_SECRET=${sessionSecret}`,
    'ADMIN_PORT=3842',
  ];
  if (tokenLine) {
    lines.push(`MCP_ADMIN_TOKEN=${tokenLine}`);
  }
  if (existingDatabaseUrl) {
    lines.push(`DATABASE_URL=${existingDatabaseUrl}`);
  }
  lines.push('');

  await fs.writeFile(envPath, lines.join('\n'), { encoding: 'utf8', mode: 0o600 });
  await fs.chmod(envPath, 0o600);
  return { envPath, username };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const [, , username, password] = process.argv;
  try {
    const result = await writeAdminCredentials({ username, password });
    console.log(`Updated ${result.envPath} for user "${result.username}" (mode 0600).`);
  } catch {
    console.error('Usage: node scripts/set-admin-password.mjs <username> <password (min 10 chars)>');
    process.exit(1);
  }
}
