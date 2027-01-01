import { existsSync } from 'node:fs';
import fs from 'node:fs/promises';
import path from 'node:path';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { buildAllPdfs } from './build-pdfs.mjs';
import { externalizeBootstrap } from './externalize-bootstrap.mjs';
import { submitIndexNow } from './indexnow.mjs';

const execFileAsync = promisify(execFile);

/**
 * Ensure missing textbook PDFs exist before Vite prerendering checks `/pdf/...` links.
 * @param {string} rootDir
 */
export async function defaultEnsurePdfs(rootDir) {
  if (!existsSync(path.join(rootDir, 'db', 'seed.json'))) {
    return { count: 0, files: [] };
  }
  return buildAllPdfs(rootDir, { onlyMissing: true });
}

/**
 * @param {string} rootDir
 * @param {string} releaseDir
 */
export async function defaultExecVite(rootDir, releaseDir) {
  const viteBin = path.join(rootDir, 'node_modules', 'vite', 'bin', 'vite.js');
  const { stdout, stderr } = await execFileAsync(process.execPath, [viteBin, 'build'], {
    cwd: rootDir,
    env: { ...process.env, BUILD_OUT_DIR: releaseDir },
    timeout: 300_000,
    killSignal: 'SIGTERM',
    maxBuffer: 10 * 1024 * 1024,
  });
  return `${stdout}\n${stderr}`.trim();
}

export async function runAtomicBuild(
  rootDir = process.cwd(),
  {
    ensurePdfs = defaultEnsurePdfs,
    execVite = defaultExecVite,
    externalize = externalizeBootstrap,
    notifyIndexNow = submitIndexNow,
    now = Date.now,
    keepReleases = 3,
  } = {},
) {
  const resolvedRoot = path.resolve(rootDir);
  const releasesDir = path.join(resolvedRoot, 'releases');
  await fs.mkdir(releasesDir, { recursive: true, mode: 0o755 });

  const stamp = `${now()}-${process.pid}`;
  const releaseName = `build-${stamp}`;
  const releaseDir = path.join(releasesDir, releaseName);
  const buildLink = path.join(resolvedRoot, 'build');
  const tempLink = path.join(resolvedRoot, `.build-link-${stamp}`);

  try {
    await ensurePdfs(resolvedRoot);
    await execVite(resolvedRoot, releaseDir);
    await externalize(releaseDir);

    const relativeTarget = path.join('releases', releaseName);
    await fs.symlink(relativeTarget, tempLink);

    let isLegacyDir = false;
    try {
      const stat = await fs.lstat(buildLink);
      isLegacyDir = stat.isDirectory() && !stat.isSymbolicLink();
    } catch {
      isLegacyDir = false;
    }

    if (isLegacyDir) {
      await fs.rename(buildLink, path.join(releasesDir, `build-0-legacy-${stamp}`));
    }

    await fs.rename(tempLink, buildLink);

    const entries = await fs.readdir(releasesDir, { withFileTypes: true });
    const dirs = entries
      .filter((entry) => entry.isDirectory())
      .map((entry) => entry.name)
      .sort()
      .reverse();

    for (const oldDir of dirs.slice(keepReleases)) {
      await fs.rm(path.join(releasesDir, oldDir), { recursive: true, force: true });
    }
  } catch (err) {
    await fs.rm(tempLink, { force: true });
    await fs.rm(releaseDir, { recursive: true, force: true });
    throw err;
  }

  if (process.env.INDEXNOW_DISABLE !== '1') {
    await notifyIndexNow({ releaseDir });
  }

  return releaseDir;
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const out = await runAtomicBuild();
  console.log(out);
}
