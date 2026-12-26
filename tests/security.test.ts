import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { promisify } from 'node:util';
import {
  auditBuildDir,
  auditHtmlContent,
  auditHttpHeaders,
  auditRepository,
  fetchAndAuditHeaders,
  parseArgs,
  runCli,
} from '../scripts/check-security.mjs';

const execFileAsync = promisify(execFile);

const VALID_HEADERS = {
  'strict-transport-security': 'max-age=63072000; includeSubDomains; preload',
  'content-security-policy':
    "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'self'; frame-ancestors 'self'; upgrade-insecure-requests",
  'x-content-type-options': 'nosniff',
  'x-frame-options': 'SAMEORIGIN',
  'referrer-policy': 'strict-origin-when-cross-origin',
  'permissions-policy': 'camera=(), microphone=(), geolocation=()',
  'cross-origin-opener-policy': 'same-origin',
  'cross-origin-resource-policy': 'same-site',
};

test('auditRepository passes on the workspace repository and catches missing controls and sinks', async () => {
  const real = await auditRepository(process.cwd());
  assert.deepEqual(real.findings, []);
  assert.ok(real.filesScanned > 10);

  const emptyDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-sec-empty-'));
  try {
    const empty = await auditRepository(emptyDir);
    assert.ok(empty.findings.some((f) => f.includes('#![forbid(unsafe_code)]')));
    assert.ok(empty.findings.some((f) => f.includes('unsafe_code = "forbid"')));
    assert.ok(empty.findings.some((f) => f.includes('.gitignore must exclude')));
  } finally {
    await fs.rm(emptyDir, { recursive: true, force: true });
  }

  const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-sec-repo-'));
  try {
    await fs.mkdir(path.join(tmpDir, 'backend', 'src'), { recursive: true });
    await fs.mkdir(path.join(tmpDir, '.github', 'workflows'), { recursive: true });
    await fs.mkdir(path.join(tmpDir, 'src', 'lib'), { recursive: true });
    await fs.mkdir(path.join(tmpDir, 'server', 'public'), { recursive: true });

    await fs.writeFile(path.join(tmpDir, 'backend', 'src', 'lib.rs'), 'pub fn ok() {}', 'utf8');
    await fs.writeFile(path.join(tmpDir, 'backend', 'Cargo.toml'), '[package]\nname = "x"\n', 'utf8');
    await fs.writeFile(path.join(tmpDir, '.gitignore'), 'node_modules/\n', 'utf8');
    await fs.writeFile(path.join(tmpDir, '.github', 'workflows', 'bad.yml'), 'name: Bad\non: push\n', 'utf8');
    await fs.writeFile(
      path.join(tmpDir, '.github', 'workflows', 'good.yaml'),
      'name: Good\npermissions:\n  contents: read\n',
      'utf8',
    );
    await fs.writeFile(path.join(tmpDir, '.github', 'workflows', 'notes.txt'), 'ignored', 'utf8');
    await fs.writeFile(
      path.join(tmpDir, 'src', 'lib', 'bad.svelte'),
      '{@html userHtml}\n<div>ok</div>\n{@html alsoBad}\n',
      'utf8',
    );
    await fs.writeFile(
      path.join(tmpDir, 'src', 'lib', 'safe.svelte'),
      '<!-- eslint-disable-next-line svelte/no-at-html-tags -- escaped -->\n{@html jsonLd}\n',
      'utf8',
    );
    await fs.writeFile(
      path.join(tmpDir, 'server', 'public', 'app.js'),
      'eval("1"); el.innerHTML = x; document.write("y"); const u = "javascript:alert(1)";\n',
      'utf8',
    );
    await fs.writeFile(path.join(tmpDir, 'server', 'public', 'app.css'), 'body{}', 'utf8');

    const bad = await auditRepository(tmpDir);
    assert.ok(bad.findings.some((f) => f.includes('#![forbid(unsafe_code)]')));
    assert.ok(bad.findings.some((f) => f.includes('unsafe_code = "forbid"')));
    assert.ok(bad.findings.some((f) => f.includes('.gitignore must exclude .env')));
    assert.ok(bad.findings.some((f) => f.includes('bad.yml must define a top-level permissions block')));
    assert.ok(bad.findings.some((f) => f.includes('unannotated {@html} block')));
    assert.ok(bad.findings.some((f) => f.includes('forbidden sink eval()')));
    assert.ok(bad.findings.some((f) => f.includes('forbidden sink .innerHTML')));
    assert.ok(bad.findings.some((f) => f.includes('forbidden sink document.write()')));
    assert.ok(bad.findings.some((f) => f.includes('forbidden sink javascript URI')));
    assert.ok(!bad.findings.some((f) => f.includes('safe.svelte')));
  } finally {
    await fs.rm(tmpDir, { recursive: true, force: true });
  }
});

test('auditHtmlContent and auditBuildDir validate scripts, attributes, links, and build artifacts', async () => {
  const safeHtml =
    '<!doctype html><html><head>' +
    '<script type="module" src="/_app/boot.js"></script>' +
    '<script type="application/ld+json">{"onclick":"harmless"}</script>' +
    '</head><body><a href="https://fienta.com" target="_blank" rel="noopener noreferrer">Fienta</a></body></html>';
  assert.deepEqual(auditHtmlContent(safeHtml, 'ok.html'), []);

  const unsafeHtml =
    '<script>alert(1)</script>' +
    '<div onclick="x()"></div>' +
    '<img src="javascript:alert(1)">' +
    '<a href="https://example.com" target="_blank" rel="noreferrer">bad</a>';
  const htmlFindings = auditHtmlContent(unsafeHtml, 'bad.html');
  assert.equal(htmlFindings.length, 4);

  const missingDir = await auditBuildDir(path.join(os.tmpdir(), 'gant-missing-build-dir-xyz'));
  assert.equal(missingDir.htmlCount, 0);
  assert.ok(missingDir.findings[0].includes('Build directory unavailable'));

  const tmpBuild = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-sec-build-'));
  try {
    await fs.mkdir(path.join(tmpBuild, 'sub'), { recursive: true });
    await fs.writeFile(path.join(tmpBuild, 'index.html'), safeHtml, 'utf8');
    await fs.writeFile(path.join(tmpBuild, 'sub', 'page.html'), '<script>bad()</script>', 'utf8');
    await fs.writeFile(path.join(tmpBuild, '.env.admin'), 'SECRET=1', 'utf8');
    await fs.writeFile(path.join(tmpBuild, 'sub', 'app.js.map'), '{}', 'utf8');
    await fs.writeFile(path.join(tmpBuild, 'sub', 'robots.txt'), 'User-agent: *', 'utf8');

    const res = await auditBuildDir(tmpBuild);
    assert.equal(res.htmlCount, 2);
    assert.ok(res.findings.some((f) => f.includes('.env.admin')));
    assert.ok(res.findings.some((f) => f.includes('app.js.map')));
    assert.ok(res.findings.some((f) => f.includes(path.join('sub', 'page.html'))));
  } finally {
    await fs.rm(tmpBuild, { recursive: true, force: true });
  }
});

test('auditHttpHeaders and fetchAndAuditHeaders verify every required header and error path', async () => {
  assert.deepEqual(auditHttpHeaders(new Headers(VALID_HEADERS), 'https://gantclub.ee'), []);
  assert.deepEqual(
    auditHttpHeaders(
      { ...VALID_HEADERS, 'x-frame-options': 'DENY', 'cross-origin-resource-policy': 'same-origin', server: 'Caddy' },
      'https://gantclub.ee',
    ),
    [],
  );

  const weakFindings = auditHttpHeaders(
    {
      'strict-transport-security': 'max-age=60',
      'content-security-policy': "default-src 'self' 'unsafe-eval'",
      'x-content-type-options': 'invalid',
      'x-frame-options': 'ALLOWALL',
      'referrer-policy': 'unsafe-url',
      'permissions-policy': 'fullscreen=(self)',
      'cross-origin-opener-policy': 'unsafe-none',
      'cross-origin-resource-policy': 'cross-origin',
      'x-powered-by': 'Express',
      server: 'nginx/1.24.0',
      extra: undefined,
    },
    'https://bad.example',
  );
  assert.ok(weakFindings.some((f) => f.includes('strict-transport-security')));
  assert.ok(weakFindings.some((f) => f.includes("'unsafe-eval'")));
  assert.ok(weakFindings.some((f) => f.includes('missing "script-src')));
  assert.ok(weakFindings.some((f) => f.includes('x-content-type-options')));
  assert.ok(weakFindings.some((f) => f.includes('x-frame-options')));
  assert.ok(weakFindings.some((f) => f.includes('referrer-policy')));
  assert.ok(weakFindings.some((f) => f.includes('permissions-policy')));
  assert.ok(weakFindings.some((f) => f.includes('cross-origin-opener-policy')));
  assert.ok(weakFindings.some((f) => f.includes('cross-origin-resource-policy')));
  assert.ok(weakFindings.some((f) => f.includes('x-powered-by')));
  assert.ok(weakFindings.some((f) => f.includes('leaks software version')));

  const emptyFindings = auditHttpHeaders({}, 'https://empty.example');
  assert.ok(emptyFindings.length >= 10);

  const insecure = await fetchAndAuditHeaders('http://gantclub.ee');
  assert.ok(insecure[0].includes('must use https://'));

  const okHead = await fetchAndAuditHeaders('https://gantclub.ee', {
    fetchImpl: async () => new Response(null, { status: 200, headers: VALID_HEADERS }),
  });
  assert.deepEqual(okHead, []);

  const methods: string[] = [];
  const fallbackGet = await fetchAndAuditHeaders('https://gantclub.ee', {
    fetchImpl: async (_url, init) => {
      methods.push(String(init?.method));
      return methods.length === 1
        ? new Response(null, { status: 405 })
        : new Response(null, { status: 200, headers: VALID_HEADERS });
    },
  });
  assert.deepEqual(methods, ['HEAD', 'GET']);
  assert.deepEqual(fallbackGet, []);

  const badStatus = await fetchAndAuditHeaders('https://gantclub.ee', {
    fetchImpl: async () => new Response(null, { status: 503 }),
  });
  assert.deepEqual(badStatus, ['Unexpected HTTP 503 from https://gantclub.ee']);

  const netErr = await fetchAndAuditHeaders('https://gantclub.ee', {
    fetchImpl: async () => {
      throw new Error('ECONNREFUSED');
    },
  });
  assert.deepEqual(netErr, ['Request failed for https://gantclub.ee: ECONNREFUSED']);

  const strErr = await fetchAndAuditHeaders('https://gantclub.ee', {
    fetchImpl: async () => {
      throw 'raw failure';
    },
  });
  assert.deepEqual(strErr, ['Request failed for https://gantclub.ee: raw failure']);
});

test('parseArgs, runCli, and direct CLI invocation cover text, json, errors, and exit codes', async () => {
  assert.deepEqual(parseArgs(['--root', '.', '--build', 'build', '--headers', 'https://gantclub.ee', '--json']), {
    rootDir: '.',
    buildDir: 'build',
    headersUrl: 'https://gantclub.ee',
    json: true,
  });
  assert.throws(() => parseArgs(['--root']), /Missing value for --root/);
  assert.throws(() => parseArgs(['--build', '--json']), /Missing value for --build/);
  assert.throws(() => parseArgs(['--nope']), /Unknown option: --nope/);

  const outLines: string[] = [];
  const errLines: string[] = [];
  assert.equal(await runCli(['--root', process.cwd()]), 0);
  const defaultCode = await runCli([], {
    stdout: (m) => outLines.push(m),
    stderr: (m) => errLines.push(m),
  });
  assert.equal(defaultCode, 0);
  assert.ok(outLines[0].includes('Security audit passed'));

  const tmpBuild = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-sec-cli-'));
  try {
    await fs.writeFile(path.join(tmpBuild, 'ok.html'), '<!doctype html><html><body>ok</body></html>', 'utf8');
    const jsonOut: string[] = [];
    const jsonCode = await runCli(
      ['--root', process.cwd(), '--build', tmpBuild, '--headers', 'https://gantclub.ee', '--json'],
      {
        stdout: (m) => jsonOut.push(m),
        fetchImpl: async () => new Response(null, { status: 200, headers: VALID_HEADERS }),
      },
    );
    assert.equal(jsonCode, 0);
    const parsed = JSON.parse(jsonOut[0]);
    assert.equal(parsed.ok, true);
    assert.equal(parsed.htmlCount, 1);

    await fs.writeFile(path.join(tmpBuild, 'bad.html'), '<script>oops()</script>', 'utf8');
    const failErr: string[] = [];
    const failCode = await runCli(['--build', tmpBuild], {
      stderr: (m) => failErr.push(m),
    });
    assert.equal(failCode, 1);
    assert.ok(failErr[0].includes('Security audit failed'));
    assert.ok(failErr.some((l) => l.includes('bad.html')));
  } finally {
    await fs.rm(tmpBuild, { recursive: true, force: true });
  }

  const { stdout } = await execFileAsync(process.execPath, [path.resolve('scripts/check-security.mjs'), '--root', '.']);
  assert.ok(stdout.includes('Security audit passed'));
});
