import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';
import { externalizeBootstrap } from '../scripts/externalize-bootstrap.mjs';
import { runAtomicBuild } from '../scripts/atomic-build.mjs';
import { extractSitemapUrls, INDEXNOW_ENDPOINT, INDEXNOW_KEY, submitIndexNow } from '../scripts/indexnow.mjs';
import { fientaPaymentUrl } from '../src/lib/membership.ts';
import { writeAdminCredentials } from '../scripts/set-admin-password.mjs';

function verifyPassword(password: string, storedHash: string): boolean {
  const [salt, hex] = storedHash.split(':');
  if (!salt || !hex) return false;
  const expected = Buffer.from(hex, 'hex');
  const actual = crypto.scryptSync(password, salt, expected.length);
  return expected.length === actual.length && crypto.timingSafeEqual(expected, actual);
}

const execFileAsync = promisify(execFile);

test('externalizeBootstrap extracts inline SvelteKit bootstrap into hashed module and modulepreload', async () => {
  const tmpBuild = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-boot-test-'));
  try {
    const subDir = path.join(tmpBuild, 'events', 'demo');
    await fs.mkdir(subDir, { recursive: true });

    const rootHtml = `<!doctype html><html><head><title>Root</title></head><body><div style="display: contents">
<script>
{
  __sveltekit_abc = { base: new URL(".", location).pathname.slice(0, -1) };
  const element = document.currentScript.parentElement;
  Promise.all([import("./_app/start.js"), import("./_app/app.js")]).then(([kit, app]) => {
    kit.start(app, element);
  });
}
</script></div></body></html>`;

    const nestedHtml = `<!doctype html><html><head><title>Nested</title></head><body><div style="display: contents">
<script>
{
  __sveltekit_abc = { base: new URL("../..", location).pathname.slice(0, -1) };
  const element = document.currentScript.parentElement;
  Promise.all([import("../../_app/start.js"), import("../../_app/app.js")]).then(([kit, app]) => {
    kit.init(__sveltekit_abc);
    kit.start(app, element);
  });
}
</script></div></body></html>`;

    const plainHtml = '<!doctype html><html><head></head><body>Plain page</body></html>';

    const rootPath = path.join(tmpBuild, 'index.html');
    const nestedPath = path.join(subDir, 'index.html');
    const plainPath = path.join(tmpBuild, 'plain.html');

    await fs.writeFile(rootPath, rootHtml, 'utf8');
    await fs.writeFile(nestedPath, nestedHtml, 'utf8');
    await fs.writeFile(plainPath, plainHtml, 'utf8');

    await externalizeBootstrap(tmpBuild);
    // Re-running is idempotent and leaves plain.html unchanged
    await externalizeBootstrap(tmpBuild);

    const outRoot = await fs.readFile(rootPath, 'utf8');
    const outNested = await fs.readFile(nestedPath, 'utf8');
    const outPlain = await fs.readFile(plainPath, 'utf8');

    assert.equal(outPlain, plainHtml);
    assert.ok(outRoot.includes('<div style="display: contents" data-sveltekit-root>'));
    assert.ok(!outRoot.includes('document.currentScript'));

    const preloadMatch = outRoot.match(/<link href="(\/_app\/immutable\/entry\/boot\.[a-f0-9]+\.js)" rel="modulepreload">/);
    assert.ok(preloadMatch);
    assert.ok(outRoot.includes(`<script type="module" src="${preloadMatch[1]}"></script>`));
    assert.ok(outNested.includes('rel="modulepreload"'));

    const bootFileName = path.basename(preloadMatch[1]);
    const bootContent = await fs.readFile(path.join(tmpBuild, '_app', 'immutable', 'entry', bootFileName), 'utf8');
    assert.ok(bootContent.includes('window.trustedTypes.createPolicy("default"'));
    assert.ok(bootContent.includes('window.__sveltekit_abc ='));
    assert.ok(bootContent.includes('document.querySelector("[data-sveltekit-root]")'));
    assert.ok(bootContent.includes('import("/_app/start.js")'));

    const nestedScriptMatch = outNested.match(/src="(\/_app\/immutable\/entry\/boot\.[a-f0-9]+\.js)"/);
    assert.ok(nestedScriptMatch);
    const nestedBoot = await fs.readFile(
      path.join(tmpBuild, '_app', 'immutable', 'entry', path.basename(nestedScriptMatch[1])),
      'utf8',
    );
    assert.ok(nestedBoot.includes('kit.init(window.__sveltekit_abc)'));
  } finally {
    await fs.rm(tmpBuild, { recursive: true, force: true });
  }
});

test('writeAdminCredentials writes 0600 credentials and preserves existing SESSION_SECRET', async () => {
  const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-cred-test-'));
  const envPath = path.join(tmpDir, '.env.admin');
  try {
    await assert.rejects(() => writeAdminCredentials({ envPath, username: '', password: 'longpassword' }), /required/);
    await assert.rejects(() => writeAdminCredentials({ envPath, username: 'admin', password: 'short' }), /required/);

    await writeAdminCredentials({ envPath, username: 'admin1', password: 'first-strong-password' });
    const stat = await fs.stat(envPath);
    assert.equal(stat.mode & 0o777, 0o600);
    const content1 = await fs.readFile(envPath, 'utf8');
    const secret1 = content1.match(/^SESSION_SECRET=(.+)$/m)?.[1];
    const hash1 = content1.match(/^ADMIN_PASSWORD_HASH=(.+)$/m)?.[1] ?? '';
    assert.ok(secret1 && secret1.length === 64);
    assert.equal(verifyPassword('first-strong-password', hash1), true);

    await writeAdminCredentials({
      envPath,
      username: 'admin1',
      password: 'second-strong-password',
      mcpAdminToken: 'mcp-secret-token',
    });
    const content2 = await fs.readFile(envPath, 'utf8');
    assert.equal(content2.match(/^SESSION_SECRET=(.+)$/m)?.[1], secret1);
    assert.equal(content2.match(/^MCP_ADMIN_TOKEN=(.+)$/m)?.[1], 'mcp-secret-token');
    const hash2 = content2.match(/^ADMIN_PASSWORD_HASH=(.+)$/m)?.[1] ?? '';
    assert.equal(verifyPassword('second-strong-password', hash2), true);

    await fs.appendFile(envPath, 'DATABASE_URL=postgresql://gantclub:pw@127.0.0.1:5432/gantclub\n', 'utf8');
    await writeAdminCredentials({ envPath, username: 'admin1', password: 'third-strong-password' });
    const content3 = await fs.readFile(envPath, 'utf8');
    assert.equal(content3.match(/^MCP_ADMIN_TOKEN=(.+)$/m)?.[1], 'mcp-secret-token');
    assert.equal(
      content3.match(/^DATABASE_URL=(.+)$/m)?.[1],
      'postgresql://gantclub:pw@127.0.0.1:5432/gantclub',
    );

    await execFileAsync(process.execPath, [path.resolve('scripts/set-admin-password.mjs'), 'cliadmin', 'cli-strong-password'], { cwd: tmpDir });
    const cliContent = await fs.readFile(envPath, 'utf8');
    assert.match(cliContent, /^ADMIN_USER=cliadmin$/m);
    await assert.rejects(
      () => execFileAsync(process.execPath, [path.resolve('scripts/set-admin-password.mjs'), 'cliadmin', 'short'], { cwd: tmpDir }),
    );
    assert.equal(
      fientaPaymentUrl('https://fienta.com/ru/card', 592550, 'guest@example.org'),
      'https://fienta.com/ru/card?ticket=592550&step=payment&email=guest%40example.org',
    );
    assert.equal(
      fientaPaymentUrl('https://fienta.com/ru/card', 592550, ''),
      'https://fienta.com/ru/card?ticket=592550&step=contacts',
    );
  } finally {
    await fs.rm(tmpDir, { recursive: true, force: true });
  }
});

test('externalize-bootstrap CLI runs directly on build/ subdirectory', async () => {
  const tmpParent = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-boot-cli-'));
  try {
    const buildDir = path.join(tmpParent, 'build');
    await fs.mkdir(buildDir, { recursive: true });
    await fs.writeFile(
      path.join(buildDir, 'index.html'),
      '<!doctype html><html><head></head><body><div style="display: contents"><script>{ __sveltekit_cli = { base: "" }; const element = document.currentScript.parentElement; import("./_app/start.js"); }</script></div></body></html>',
      'utf8',
    );
    await execFileAsync(process.execPath, [path.resolve('scripts/externalize-bootstrap.mjs')], { cwd: tmpParent });
    const out = await fs.readFile(path.join(buildDir, 'index.html'), 'utf8');
    assert.ok(out.includes('data-sveltekit-root'));
    assert.ok(out.includes('rel="modulepreload"'));
  } finally {
    await fs.rm(tmpParent, { recursive: true, force: true });
  }
});

test('externalizeBootstrap allows ld+json scripts and throws on unexternalized inline script', async () => {
  const tmpBuild = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-boot-guard-'));
  try {
    await fs.writeFile(
      path.join(tmpBuild, 'ldjson.html'),
      '<!doctype html><html><head><script type="application/ld+json">{"@type":"Event"}</script></head><body>ok</body></html>',
      'utf8',
    );
    await externalizeBootstrap(tmpBuild);

    await fs.writeFile(
      path.join(tmpBuild, 'unsafe.html'),
      '<!doctype html><html><head></head><body><script>window.oops = 1;</script></body></html>',
      'utf8',
    );
    await assert.rejects(() => externalizeBootstrap(tmpBuild), /Unexternalized inline <script>/);

    // BUILD_OUT_DIR env var support when invoked with no explicit path
    const envBuild = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-boot-env-'));
    try {
      await fs.writeFile(
        path.join(envBuild, 'ok.html'),
        '<!doctype html><html><head></head><body>ok</body></html>',
        'utf8',
      );
      await execFileAsync(process.execPath, [path.resolve('scripts/externalize-bootstrap.mjs')], {
        env: { ...process.env, BUILD_OUT_DIR: envBuild },
      });
      await fs.stat(path.join(envBuild, '_app', 'immutable', 'entry'));
    } finally {
      await fs.rm(envBuild, { recursive: true, force: true });
    }
  } finally {
    await fs.rm(tmpBuild, { recursive: true, force: true });
  }
});

test('runAtomicBuild migrates legacy build, swaps symlinks atomically, prunes old releases, and cleans up on errors', async () => {
  const tmpRoot = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-atomic-build-'));
  try {
    const legacyBuild = path.join(tmpRoot, 'build');
    await fs.mkdir(legacyBuild, { recursive: true });
    await fs.writeFile(path.join(legacyBuild, 'old.txt'), 'legacy', 'utf8');

    const viteBinDir = path.join(tmpRoot, 'node_modules', 'vite', 'bin');
    await fs.mkdir(viteBinDir, { recursive: true });
    await fs.writeFile(
      path.join(viteBinDir, 'vite.js'),
      `import fs from 'node:fs/promises';
import path from 'node:path';
const out = process.env.BUILD_OUT_DIR;
await fs.mkdir(out, { recursive: true });
await fs.writeFile(path.join(out, 'index.html'), '<!doctype html><html><head></head><body>built</body></html>', 'utf8');
console.log('mock_vite_ok');`,
      'utf8',
    );

    // First build via CLI (executes isMain and defaultExecVite, migrates real build/ dir)
    const { stdout } = await execFileAsync(process.execPath, [path.resolve('scripts/atomic-build.mjs')], {
      cwd: tmpRoot,
    });
    assert.ok(stdout.includes(`${path.sep}releases${path.sep}build-`));
    assert.equal(await fs.readFile(path.join(legacyBuild, 'index.html'), 'utf8') !== '', true);
    const buildStat = await fs.lstat(legacyBuild);
    assert.equal(buildStat.isSymbolicLink(), true);

    // Fresh build where no build/ exists yet (exercises non-existing lstat catch path)
    const freshRoot = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-atomic-fresh-'));
    try {
      await runAtomicBuild(freshRoot, {
        now: () => 500,
        execVite: async (_root, outDir) => {
          await fs.mkdir(outDir, { recursive: true });
          await fs.writeFile(path.join(outDir, 'index.html'), '<!doctype html><html><head></head><body>fresh</body></html>', 'utf8');
          return 'fresh_ok';
        },
      });
      assert.equal((await fs.lstat(path.join(freshRoot, 'build'))).isSymbolicLink(), true);
    } finally {
      await fs.rm(freshRoot, { recursive: true, force: true });
    }

    // Subsequent builds prune older releases keeping newest 3
    let tick = 1_900_000_000_000;
    for (let i = 0; i < 4; i++) {
      tick += 100;
      await runAtomicBuild(tmpRoot, { now: () => tick, keepReleases: 3 });
    }
    const releaseDirs = (await fs.readdir(path.join(tmpRoot, 'releases'))).sort();
    assert.equal(releaseDirs.length, 3);
    assert.equal(releaseDirs[releaseDirs.length - 1], `build-1900000000400-${process.pid}`);

    // Failed build removes staged release dir and keeps active build symlink untouched
    const activeTargetBeforeFail = await fs.readlink(legacyBuild);
    await assert.rejects(
      () =>
        runAtomicBuild(tmpRoot, {
          now: () => 2000,
          execVite: async (_root, outDir) => {
            await fs.mkdir(outDir, { recursive: true });
            throw new Error('vite_boom');
          },
        }),
      /vite_boom/,
    );
    assert.equal(await fs.readlink(legacyBuild), activeTargetBeforeFail);
    const releaseDirsAfterFail = await fs.readdir(path.join(tmpRoot, 'releases'));
    assert.ok(!releaseDirsAfterFail.some((d) => d.startsWith('build-2000-')));
  } finally {
    await fs.rm(tmpRoot, { recursive: true, force: true });
  }
});

test('submitIndexNow extracts sitemap URLs, posts payloads, skips empty/missing sitemaps, and handles errors', async () => {
  const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-indexnow-test-'));
  try {
    assert.deepEqual(
      extractSitemapUrls('<urlset><url><loc>https://gantclub.ee/</loc></url><url><loc>https://gantclub.ee/en/</loc></url></urlset>'),
      ['https://gantclub.ee/', 'https://gantclub.ee/en/'],
    );

    const missing = await submitIndexNow({ releaseDir: tmpDir });
    assert.deepEqual(missing, { submitted: false, skipped: true, reason: 'no-sitemap', count: 0 });

    const sitemapPath = path.join(tmpDir, 'sitemap.xml');
    await fs.writeFile(sitemapPath, '<urlset></urlset>', 'utf8');
    const empty = await submitIndexNow({ releaseDir: tmpDir });
    assert.deepEqual(empty, { submitted: false, skipped: true, reason: 'no-urls', count: 0 });

    await fs.writeFile(sitemapPath, '<urlset><url><loc>https://gantclub.ee/</loc></url></urlset>', 'utf8');
    let capturedRequest: { url: string; body: string } | undefined;
    const okRes = await submitIndexNow({
      releaseDir: tmpDir,
      fetchImpl: async (url, init) => {
        capturedRequest = { url: String(url), body: String(init?.body ?? '') };
        return new Response('', { status: 200 });
      },
    });
    assert.deepEqual(okRes, { submitted: true, skipped: false, status: 200, count: 1 });
    assert.equal(capturedRequest?.url, INDEXNOW_ENDPOINT);
    assert.deepEqual(JSON.parse(capturedRequest?.body ?? '{}'), {
      host: 'gantclub.ee',
      key: INDEXNOW_KEY,
      keyLocation: `https://gantclub.ee/${INDEXNOW_KEY}.txt`,
      urlList: ['https://gantclub.ee/'],
    });

    const errStatus = await submitIndexNow({
      releaseDir: tmpDir,
      fetchImpl: async () => new Response('bad', { status: 422 }),
    });
    assert.deepEqual(errStatus, { submitted: false, skipped: false, status: 422, count: 1 });

    const netErr = await submitIndexNow({
      releaseDir: tmpDir,
      fetchImpl: async () => {
        throw new Error('offline');
      },
    });
    assert.deepEqual(netErr, { submitted: false, skipped: false, error: 'offline', count: 1 });

    const strErr = await submitIndexNow({
      releaseDir: tmpDir,
      fetchImpl: async () => {
        throw 'raw_string_error';
      },
    });
    assert.deepEqual(strErr, { submitted: false, skipped: false, error: 'raw_string_error', count: 1 });

    // runAtomicBuild calls notifyIndexNow unless INDEXNOW_DISABLE=1
    const buildRoot = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-atomic-idx-'));
    try {
      let notifiedDir = '';
      await runAtomicBuild(buildRoot, {
        now: () => 700,
        execVite: async (_r, outDir) => {
          await fs.mkdir(outDir, { recursive: true });
          await fs.writeFile(path.join(outDir, 'index.html'), '<!doctype html><html><head></head><body>ok</body></html>', 'utf8');
          return 'ok';
        },
        notifyIndexNow: async ({ releaseDir }) => {
          notifiedDir = releaseDir;
          return { submitted: true, skipped: false, status: 200, count: 1 };
        },
      });
      assert.ok(notifiedDir.includes('build-700-'));

      process.env.INDEXNOW_DISABLE = '1';
      let disabledCalled = false;
      await runAtomicBuild(buildRoot, {
        now: () => 701,
        execVite: async (_r, outDir) => {
          await fs.mkdir(outDir, { recursive: true });
          await fs.writeFile(path.join(outDir, 'index.html'), '<!doctype html><html><head></head><body>ok</body></html>', 'utf8');
          return 'ok';
        },
        notifyIndexNow: async () => {
          disabledCalled = true;
          return { submitted: true, skipped: false, status: 200, count: 1 };
        },
      });
      assert.equal(disabledCalled, false);
    } finally {
      delete process.env.INDEXNOW_DISABLE;
      await fs.rm(buildRoot, { recursive: true, force: true });
    }
  } finally {
    await fs.rm(tmpDir, { recursive: true, force: true });
  }
});
