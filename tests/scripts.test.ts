import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';
import { externalizeBootstrap } from '../scripts/externalize-bootstrap.mjs';
import { defaultEnsurePdfs, runAtomicBuild } from '../scripts/atomic-build.mjs';
import { extractSitemapUrls, INDEXNOW_ENDPOINT, INDEXNOW_KEY, submitIndexNow } from '../scripts/indexnow.mjs';
import { fientaPaymentUrl } from '../src/lib/membership.ts';
import {
  buildAllPdfs,
  buildFontFacesCss,
  defaultQueryDbArticles,
  escapeHtml,
  inlineMarkdownToHtml,
  loadPublishedArticles,
  renderMarkdownToPrintHtml,
  resolveChromeBin,
  resolveLocalImageUrl,
  wrapPrintDocument,
} from '../scripts/build-pdfs.mjs';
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

test('build-pdfs renders markdown to print HTML, resolves chrome/fonts, builds PDFs, and supports CLI execution', async () => {
  assert.equal(escapeHtml('<a & "b" \'c\'>'), '&lt;a &amp; &quot;b&quot; &#39;c&#39;&gt;');
  const inline = inlineMarkdownToHtml('`code` **bold** [Ext](https://gantclub.ee) [Mail](mailto:a@b.ee) [Rel](security.md)');
  assert.ok(inline.includes('<code>code</code>'));
  assert.ok(inline.includes('<strong>bold</strong>'));
  assert.ok(inline.includes('<a href="https://gantclub.ee">Ext</a>'));
  assert.ok(inline.includes('<a href="mailto:a@b.ee">Mail</a>'));
  assert.ok(inline.includes('<span class="pdf-ref">Rel</span>'));

  const repoRoot = process.cwd();
  assert.ok(resolveLocalImageUrl('/images/gallery/gantclub-pdf-anthology-cover.webp', { rootDir: repoRoot, baseDir: repoRoot }).startsWith('file://'));
  assert.ok(resolveLocalImageUrl('../../static/images/gallery/article-cve-vulnerability-remediation.webp', {
    rootDir: repoRoot,
    baseDir: path.join(repoRoot, 'docs/ru'),
  }).startsWith('file://'));
  assert.equal(resolveLocalImageUrl('/images/missing-file.webp', { rootDir: repoRoot, baseDir: repoRoot }), '');

  const md = [
    '[English](../security.md) | **Ru**',
    '',
    '# Skipped Document H1',
    '## Section One',
    'Paragraph line 1',
    'Paragraph line 2',
    '### Subsection A',
    '> Quote line',
    '',
    '- Bullet 1',
    '* Bullet 2',
    '',
    '1. Ordered 1',
    '2. Ordered 2',
    '',
    '---',
    '***',
    '| Col A | Col B |',
    '| --- | --- |',
    '| `val` | [Docs](https://cve.org/) |',
    '',
    '```mermaid',
    'flowchart TD',
    '  A --> B',
    '```',
    '',
    '```bash',
    'npm run security',
    '```',
    '![Missing](/images/missing.webp)',
    '![Anthology](/images/gallery/gantclub-pdf-anthology-cover.webp)',
    '## Tail Paragraph Split',
    'Text before fence',
    '```txt',
    'x',
    '```',
    'Text before heading',
    '#### H4',
    'Text before image',
    '![Rel](static/images/logo-mark.webp)',
    'Text before bullet',
    '- b',
    'Text before ordered',
    '1. o',
    'Text before quote',
    '> q',
    'Text before hr1',
    '---',
    'Text before hr2',
    '***',
    'Text before table',
    '| A | B |',
    '| --- | --- |',
    '| 1 | 2 |',
  ].join('\n');

  const rendered = renderMarkdownToPrintHtml(md, {
    rootDir: repoRoot,
    baseDir: repoRoot,
    skipFirstH1: true,
  });
  assert.equal(rendered.html.includes('Skipped Document H1'), false);
  assert.ok(rendered.html.includes('pdf-mermaid'));
  assert.ok(rendered.html.includes('<table><thead><tr><th>Col A</th><th>Col B</th></tr></thead>'));
  assert.ok(rendered.html.includes('<ul><li>Bullet 1</li><li>Bullet 2</li></ul>'));
  assert.ok(rendered.html.includes('<ol><li>Ordered 1</li><li>Ordered 2</li></ol>'));
  assert.ok(rendered.html.includes('<blockquote>Quote line</blockquote>'));
  assert.ok(rendered.toc.some((t) => t.id === 'sec-1' && t.text === 'Section One'));

  const noSkipH1 = renderMarkdownToPrintHtml('# Kept H1', { rootDir: repoRoot, baseDir: repoRoot });
  assert.ok(noSkipH1.html.includes('<h1 id="sec-1">Kept H1</h1>'));
  assert.ok(renderMarkdownToPrintHtml('- eof bullet', { rootDir: repoRoot, baseDir: repoRoot }).html.includes('<ul>'));
  assert.ok(renderMarkdownToPrintHtml('1. eof ordered', { rootDir: repoRoot, baseDir: repoRoot }).html.includes('<ol>'));
  assert.ok(renderMarkdownToPrintHtml('> eof quote', { rootDir: repoRoot, baseDir: repoRoot }).html.includes('<blockquote>'));
  assert.ok(renderMarkdownToPrintHtml('```\nunclosed', { rootDir: repoRoot, baseDir: repoRoot }).html.includes('<pre'));
  assert.ok(renderMarkdownToPrintHtml('| A | B |\n| --- | --- |\n| 1 | 2 |', { rootDir: repoRoot, baseDir: repoRoot }).html.includes('<table>'));

  assert.ok(buildFontFacesCss(repoRoot).includes('@font-face'));
  assert.equal(buildFontFacesCss(repoRoot, () => false), '');

  const withCoverToc = wrapPrintDocument({
    title: 'Doc',
    subtitle: 'Sub',
    eyebrow: 'Eye',
    coverUrl: 'file:///cover.webp',
    toc: [{ id: 's1', level: 2, text: 'S1' }, { id: 's2', level: 3, text: 'Sub' }],
    bodyHtml: '<p>Body</p>',
    rootDir: repoRoot,
  });
  assert.ok(withCoverToc.includes('pdf-cover-art') && withCoverToc.includes('pdf-toc'));

  const withoutCoverToc = wrapPrintDocument({
    title: 'Doc',
    subtitle: 'Sub',
    eyebrow: 'Eye',
    toc: [],
    bodyHtml: '<p>Body</p>',
    rootDir: '/nonexistent-dir',
  });
  assert.equal(withoutCoverToc.includes('<figure class="pdf-cover-art">'), false);
  assert.equal(withoutCoverToc.includes('<nav class="pdf-toc">'), false);

  assert.equal(
    resolveChromeBin({ PDF_CHROME_BIN: '/custom/chrome' }, (p) => p === '/custom/chrome'),
    '/custom/chrome',
  );
  assert.equal(
    resolveChromeBin({}, (p) => p === '/usr/bin/chromium'),
    '/usr/bin/chromium',
  );
  assert.throws(() => resolveChromeBin({}, () => false), /Headless Chrome/);

  // Mock buildAllPdfs and execute CLI via fake Chrome script for 100% coverage
  const pdfTmp = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-pdf-test-'));
  try {
    await fs.mkdir(path.join(pdfTmp, 'db'), { recursive: true });
    await fs.mkdir(path.join(pdfTmp, 'docs', 'ru'), { recursive: true });
    await fs.mkdir(path.join(pdfTmp, 'static', 'images', 'gallery'), { recursive: true });
    await fs.writeFile(
      path.join(pdfTmp, 'static', 'images', 'gallery', 'gantclub-pdf-anthology-cover.webp'),
      'webp',
    );
    for (const docPath of (await import('../src/lib/pdf-catalog.ts')).REPO_DOC_PDFS) {
      await fs.writeFile(path.join(pdfTmp, docPath.docPath), `# ${docPath.title}\n\nBody.\n`, 'utf8');
    }
    await fs.writeFile(
      path.join(pdfTmp, 'db', 'seed.json'),
      JSON.stringify({
        articles: [
          {
            id: 'a1',
            slug: 'art-with-img',
            kind: 'article',
            status: 'published',
            publishedAt: '2026-12-30T10:00:00+02:00',
            title: { ru: 'Article With Img' },
            summary: { ru: 'Sum' },
            body: { ru: '## Ch1\n\nText' },
            image: { url: '/images/gallery/gantclub-pdf-anthology-cover.webp', alt: 'A', width: 1200, height: 675 },
          },
          {
            id: 'a2',
            slug: 'art-no-img',
            kind: 'article',
            status: 'published',
            publishedAt: '2026-12-30T10:00:00+02:00',
            title: {},
            summary: {},
            body: {},
          },
          {
            id: 'n1',
            slug: 'draft-news',
            kind: 'news',
            status: 'draft',
            publishedAt: '2026-12-30T10:00:00+02:00',
            title: { ru: 'Skip' },
            summary: { ru: 'Skip' },
            body: { ru: 'Skip' },
          },
        ],
      }),
      'utf8',
    );

    /** @type {string[]} */
    const written = [];
    const built = await buildAllPdfs(pdfTmp, {
      chromeBin: '/usr/bin/fake-chrome',
      concurrency: 2,
      queryDbArticles: async () => [],
      execChrome: async (_bin, args) => {
        const outFlag = args.find((a) => a.startsWith('--print-to-pdf=')) ?? '';
        const outFile = outFlag.slice('--print-to-pdf='.length);
        await fs.writeFile(outFile, '%PDF-1.4\n', 'utf8');
        written.push(outFile);
      },
    });
    assert.equal(built.count, 19);
    assert.equal(written.length, 19);

    // Exercise defaultQueryDbArticles missing config, unreachable DB, and real PostgreSQL DB paths
    assert.deepEqual(await defaultQueryDbArticles(pdfTmp, {}), []);
    assert.deepEqual(
      await defaultQueryDbArticles(pdfTmp, { DATABASE_URL: 'postgres://invalid:invalid@127.0.0.1:1/nope' }),
      [],
    );
    const liveArticles = await defaultQueryDbArticles(repoRoot);
    assert.ok(Array.isArray(liveArticles) && liveArticles.length > 0);

    // Exercise loadPublishedArticles merging DB override + DB-only published article + filtering
    const merged = await loadPublishedArticles(pdfTmp, {
      queryDbArticles: async () => [
        {
          id: 'db-override',
          slug: 'art-with-img',
          kind: 'article',
          status: 'published',
          publishedAt: '2026-12-31T10:00:00+02:00',
          title: { ru: 'DB Override' },
          summary: { ru: 'Sum' },
          body: { ru: 'Text' },
        },
        {
          id: 'db-only',
          slug: 'db-only-article',
          kind: 'article',
          status: 'published',
          publishedAt: '2026-12-31T10:00:00+02:00',
          title: { ru: 'DB Only' },
          summary: { ru: 'Sum' },
          body: { ru: 'Text' },
        },
      ],
    });
    assert.deepEqual(
      merged.map((a) => a.slug).sort(),
      ['art-no-img', 'art-with-img', 'db-only-article'],
    );
    assert.equal(merged.find((a) => a.slug === 'art-with-img')?.title.ru, 'DB Override');

    // Exercise onlyMissing: 0 rebuilt when all exist; rebuilds exactly 1 when removed
    const noopResult = await buildAllPdfs(pdfTmp, {
      onlyMissing: true,
      queryDbArticles: async () => [],
    });
    assert.deepEqual(noopResult, { count: 0, files: [] });
    // Only the two fixture articles have PDFs here. The seeded PostgreSQL
    // articles belong to the separate live-database assertion above.
    const databaseUrl = process.env.DATABASE_URL;
    delete process.env.DATABASE_URL;
    try {
      assert.deepEqual(await defaultEnsurePdfs(pdfTmp), { count: 0, files: [] });
    } finally {
      if (databaseUrl !== undefined) process.env.DATABASE_URL = databaseUrl;
    }

    await fs.rm(path.join(pdfTmp, 'static', 'pdf', 'articles', 'art-with-img.pdf'));
    const oneRebuilt = await buildAllPdfs(pdfTmp, {
      onlyMissing: true,
      chromeBin: '/usr/bin/fake-chrome',
      queryDbArticles: async () => [],
      execChrome: async (_bin, args) => {
        const outFlag = args.find((a) => a.startsWith('--print-to-pdf=')) ?? '';
        await fs.writeFile(outFlag.slice('--print-to-pdf='.length), '%PDF-1.4\n', 'utf8');
      },
    });
    assert.equal(oneRebuilt.count, 1);

    // Exercise default execChrome & missing optional fields + CLI main entrypoint using tiny fake chrome script
    const fakeChrome = path.join(pdfTmp, 'fake-chrome.sh');
    await fs.writeFile(
      fakeChrome,
      '#!/bin/sh\nfor a in "$@"; do case "$a" in --print-to-pdf=*) printf "%%PDF-1.4\\n" > "${a#--print-to-pdf=}" ;; esac; done\n',
      { mode: 0o755 },
    );
    await fs.writeFile(path.join(pdfTmp, 'db', 'seed.json'), '{}', 'utf8');
    const cliOut = await execFileAsync(process.execPath, [path.resolve('scripts/build-pdfs.mjs')], {
      cwd: pdfTmp,
      env: { ...process.env, DATABASE_URL: '', PDF_CHROME_BIN: fakeChrome },
    });
    assert.match(cliOut.stdout, /Built 17 PDF documents/);
  } finally {
    await fs.rm(pdfTmp, { recursive: true, force: true });
  }
});
