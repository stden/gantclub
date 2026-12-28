import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPT_TAG_RE = /<script\b([^>]*)>/gi;
const HTML_TAG_RE = /<([a-z][a-z0-9-]*)\b([^>]*)>/gi;
const INLINE_HANDLER_RE = /\s+on[a-z]+\s*=/i;
const UNSAFE_URI_ATTR_RE =
  /\b(?:href|src|action|formaction)\s*=\s*(?:"\s*(?:javascript|vbscript):|'\s*(?:javascript|vbscript):|(?:javascript|vbscript):)/i;
const TARGET_BLANK_RE = /\btarget\s*=\s*(?:"_blank"|'_blank'|_blank\b)/i;
const REL_NOOPENER_RE = /\brel\s*=\s*(?:"[^"]*\bnoopener\b[^"]*"|'[^']*\bnoopener\b[^']*'|noopener\b)/i;

const FORBIDDEN_BUILD_NAMES = new Set(['.env', '.git', 'AGENTS.md']);
const FORBIDDEN_BUILD_SUFFIXES = ['.map', '.pem', '.key'];

const REQUIRED_GITIGNORE_PATTERNS = ['.env', '.env.*', '.members/', 'AGENTS.md', '*.local'];

const FORBIDDEN_SOURCE_SINKS = [
  { name: 'eval()', re: /\beval\s*\(/ },
  { name: 'new Function()', re: /\bnew\s+Function\s*\(/ },
  { name: '.innerHTML', re: /\.innerHTML\b/ },
  { name: '.outerHTML', re: /\.outerHTML\b/ },
  { name: 'insertAdjacentHTML()', re: /\.insertAdjacentHTML\s*\(/ },
  { name: 'document.write()', re: /\bdocument\.write(?:ln)?\s*\(/ },
  { name: 'javascript URI', re: /['"`]\s*javascript:/i },
];

const SOURCE_EXTENSIONS = new Set(['.ts', '.js', '.mjs', '.svelte']);

/**
 * Recursively collect files while validating build artifact safety rules.
 * @param {string} dir
 * @returns {Promise<{ files: string[]; findings: string[] }>}
 */
async function walkFiles(dir) {
  const entries = await fs.readdir(dir, { withFileTypes: true });
  /** @type {string[]} */
  const files = [];
  /** @type {string[]} */
  const findings = [];

  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (
      FORBIDDEN_BUILD_NAMES.has(entry.name) ||
      entry.name.startsWith('.env.') ||
      FORBIDDEN_BUILD_SUFFIXES.some((suffix) => entry.name.endsWith(suffix))
    ) {
      findings.push(`Forbidden artifact in build output: ${full}`);
    }
    if (entry.isDirectory()) {
      const sub = await walkFiles(full);
      files.push(...sub.files);
      findings.push(...sub.findings);
    } else if (entry.isFile()) {
      files.push(full);
    }
  }
  return { files, findings };
}

/**
 * Collect source files under a directory.
 * @param {string} dir
 * @returns {Promise<string[]>}
 */
async function walkSourceFiles(dir) {
  const entries = await fs.readdir(dir, { withFileTypes: true });
  /** @type {string[]} */
  const files = [];
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...(await walkSourceFiles(full)));
    } else if (entry.isFile() && SOURCE_EXTENSIONS.has(path.extname(entry.name))) {
      files.push(full);
    }
  }
  return files;
}

/**
 * Audit a prerendered HTML document against strict CSP and XSS invariants.
 * @param {string} html
 * @param {string} fileLabel
 * @returns {string[]}
 */
export function auditHtmlContent(html, fileLabel) {
  /** @type {string[]} */
  const findings = [];

  for (const match of html.matchAll(SCRIPT_TAG_RE)) {
    const attrs = match[1];
    const hasSrc = /\bsrc\s*=/i.test(attrs);
    const isJsonLd = /\btype\s*=\s*["']application\/ld\+json["']/i.test(attrs);
    if (!hasSrc && !isJsonLd) {
      findings.push(`${fileLabel}: inline executable <script> violates CSP script-src 'self'`);
    }
  }

  const withoutScripts = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, '');
  for (const tag of withoutScripts.matchAll(HTML_TAG_RE)) {
    const tagName = tag[1].toLowerCase();
    const attrs = tag[2];
    if (INLINE_HANDLER_RE.test(attrs)) {
      findings.push(`${fileLabel}: inline HTML event handler in <${tagName}>`);
    }
    if (UNSAFE_URI_ATTR_RE.test(attrs)) {
      findings.push(`${fileLabel}: unsafe javascript:/vbscript: URI in <${tagName}>`);
    }
    if (tagName === 'a' && TARGET_BLANK_RE.test(attrs) && !REL_NOOPENER_RE.test(attrs)) {
      findings.push(`${fileLabel}: <a target="_blank"> missing rel="noopener"`);
    }
  }

  return findings;
}

/**
 * Audit a generated static build directory.
 * @param {string} buildDir
 * @returns {Promise<{ findings: string[]; htmlCount: number }>}
 */
export async function auditBuildDir(buildDir) {
  let walkResult;
  try {
    walkResult = await walkFiles(buildDir);
  } catch (err) {
    return { findings: [`Build directory unavailable (${buildDir}): ${String(err)}`], htmlCount: 0 };
  }

  const findings = [...walkResult.findings];
  let htmlCount = 0;

  for (const file of walkResult.files) {
    if (file.endsWith('.html')) {
      htmlCount += 1;
      const html = await fs.readFile(file, 'utf8');
      findings.push(...auditHtmlContent(html, path.relative(buildDir, file)));
    }
  }

  return { findings, htmlCount };
}

/**
 * Audit source code, workflow permissions, Rust safety lints, and .gitignore rules.
 * @param {string} rootDir
 * @returns {Promise<{ findings: string[]; filesScanned: number }>}
 */
export async function auditRepository(rootDir) {
  /** @type {string[]} */
  const findings = [];
  let filesScanned = 0;

  const libRsPath = path.join(rootDir, 'backend', 'src', 'lib.rs');
  const cargoTomlPath = path.join(rootDir, 'backend', 'Cargo.toml');
  const gitignorePath = path.join(rootDir, '.gitignore');
  const workflowsDir = path.join(rootDir, '.github', 'workflows');

  const libRs = await fs.readFile(libRsPath, 'utf8').catch(() => '');
  if (!libRs.includes('#![forbid(unsafe_code)]')) {
    findings.push('backend/src/lib.rs must declare #![forbid(unsafe_code)]');
  }

  const cargoToml = await fs.readFile(cargoTomlPath, 'utf8').catch(() => '');
  if (!/unsafe_code\s*=\s*"forbid"/.test(cargoToml)) {
    findings.push('backend/Cargo.toml must configure unsafe_code = "forbid"');
  }

  const gitignore = await fs.readFile(gitignorePath, 'utf8').catch(() => '');
  const gitignoreLines = new Set(gitignore.split(/\r?\n/).map((line) => line.trim()));
  for (const entry of REQUIRED_GITIGNORE_PATTERNS) {
    if (!gitignoreLines.has(entry)) {
      findings.push(`.gitignore must exclude ${entry}`);
    }
  }

  const workflowEntries = await fs.readdir(workflowsDir, { withFileTypes: true }).catch(() => []);
  for (const entry of workflowEntries) {
    if (entry.isFile() && (entry.name.endsWith('.yml') || entry.name.endsWith('.yaml'))) {
      filesScanned += 1;
      const wfText = await fs.readFile(path.join(workflowsDir, entry.name), 'utf8');
      if (!/^permissions:/m.test(wfText)) {
        findings.push(`.github/workflows/${entry.name} must define a top-level permissions block`);
      }
    }
  }

  for (const relDir of ['src', path.join('server', 'public')]) {
    const absDir = path.join(rootDir, relDir);
    const sourceFiles = await walkSourceFiles(absDir).catch(() => []);
    for (const file of sourceFiles) {
      filesScanned += 1;
      const rel = path.relative(rootDir, file);
      const text = await fs.readFile(file, 'utf8');
      const lines = text.split(/\r?\n/);
      lines.forEach((line, idx) => {
        for (const sink of FORBIDDEN_SOURCE_SINKS) {
          if (sink.re.test(line)) {
            findings.push(`${rel}:${idx + 1}: forbidden sink ${sink.name}`);
          }
        }
        if (line.includes('{@html')) {
          const prev = idx > 0 ? lines[idx - 1] : '';
          if (!prev.includes('eslint-disable-next-line svelte/no-at-html-tags')) {
            findings.push(`${rel}:${idx + 1}: unannotated {@html} block`);
          }
        }
      });
    }
  }

  return { findings, filesScanned };
}

/**
 * Normalize a Headers instance or header map to lowercase keys.
 * @param {Headers | Record<string, string | undefined>} headers
 * @returns {Record<string, string>}
 */
function normalizeHeaders(headers) {
  /** @type {Record<string, string>} */
  const out = {};
  if (headers instanceof Headers) {
    headers.forEach((value, key) => {
      out[key.toLowerCase()] = value;
    });
    return out;
  }
  for (const [key, value] of Object.entries(headers)) {
    if (typeof value === 'string') {
      out[key.toLowerCase()] = value;
    }
  }
  return out;
}

/**
 * Validate HTTP response headers against the production security policy.
 * @param {Headers | Record<string, string | undefined>} headers
 * @param {string} url
 * @returns {string[]}
 */
export function auditHttpHeaders(headers, url) {
  const h = normalizeHeaders(headers);
  /** @type {string[]} */
  const findings = [];

  const hsts = h['strict-transport-security'] ?? '';
  const maxAgeMatch = hsts.match(/max-age=(\d+)/i);
  if (!maxAgeMatch || Number(maxAgeMatch[1]) < 31_536_000 || !/includesubdomains/i.test(hsts)) {
    findings.push(`${url}: strict-transport-security must set max-age>=31536000 and includeSubDomains`);
  }

  const csp = h['content-security-policy'] ?? '';
  const requiredCsp = [
    "default-src 'self'",
    "script-src 'self'",
    "object-src 'none'",
    "base-uri 'self'",
    "frame-ancestors 'self'",
    'upgrade-insecure-requests',
  ];
  for (const directive of requiredCsp) {
    if (!csp.includes(directive)) {
      findings.push(`${url}: content-security-policy missing "${directive}"`);
    }
  }
  if (csp.includes("'unsafe-eval'")) {
    findings.push(`${url}: content-security-policy must not allow 'unsafe-eval'`);
  }

  if ((h['x-content-type-options'] ?? '').toLowerCase() !== 'nosniff') {
    findings.push(`${url}: x-content-type-options must be "nosniff"`);
  }

  const xfo = (h['x-frame-options'] ?? '').toUpperCase();
  if (xfo !== 'SAMEORIGIN' && xfo !== 'DENY') {
    findings.push(`${url}: x-frame-options must be SAMEORIGIN or DENY`);
  }

  const referrer = (h['referrer-policy'] ?? '').toLowerCase();
  if (!referrer || referrer === 'unsafe-url') {
    findings.push(`${url}: referrer-policy missing or unsafe-url`);
  }

  const permissions = h['permissions-policy'] ?? '';
  for (const feature of ['camera=()', 'microphone=()', 'geolocation=()']) {
    if (!permissions.includes(feature)) {
      findings.push(`${url}: permissions-policy missing "${feature}"`);
    }
  }

  if ((h['cross-origin-opener-policy'] ?? '').toLowerCase() !== 'same-origin') {
    findings.push(`${url}: cross-origin-opener-policy must be "same-origin"`);
  }

  const corp = (h['cross-origin-resource-policy'] ?? '').toLowerCase();
  if (corp !== 'same-origin' && corp !== 'same-site') {
    findings.push(`${url}: cross-origin-resource-policy must be "same-origin" or "same-site"`);
  }

  if (h['x-powered-by']) {
    findings.push(`${url}: x-powered-by header must be stripped`);
  }

  if (/\d+\.\d+/.test(h.server ?? '')) {
    findings.push(`${url}: server header leaks software version (${h.server})`);
  }

  return findings;
}

/**
 * Fetch live response headers over HTTPS and verify them.
 * @param {string} url
 * @param {{ fetchImpl?: typeof globalThis.fetch }} [options]
 * @returns {Promise<string[]>}
 */
export async function fetchAndAuditHeaders(url, { fetchImpl = globalThis.fetch } = {}) {
  if (!url.startsWith('https://')) {
    return [`Header audit target must use https:// (got ${url})`];
  }

  try {
    let res = await fetchImpl(url, { method: 'HEAD', redirect: 'follow' });
    if (res.status === 405) {
      res = await fetchImpl(url, { method: 'GET', redirect: 'follow' });
    }
    if (!res.ok) {
      return [`Unexpected HTTP ${res.status} from ${url}`];
    }
    return auditHttpHeaders(res.headers, url);
  } catch (err) {
    return [`Request failed for ${url}: ${err instanceof Error ? err.message : String(err)}`];
  }
}

/**
 * Parse CLI arguments for scripts/check-security.mjs.
 * @param {string[]} argv
 * @returns {{ rootDir: string | null; buildDir: string | null; headersUrl: string | null; json: boolean }}
 */
export function parseArgs(argv) {
  /** @type {{ rootDir: string | null; buildDir: string | null; headersUrl: string | null; json: boolean }} */
  const opts = { rootDir: null, buildDir: null, headersUrl: null, json: false };

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') {
      opts.json = true;
    } else if (arg === '--root' || arg === '--build' || arg === '--headers') {
      const value = argv[i + 1];
      if (!value || value.startsWith('--')) {
        throw new Error(`Missing value for ${arg}`);
      }
      i += 1;
      if (arg === '--root') opts.rootDir = value;
      else if (arg === '--build') opts.buildDir = value;
      else opts.headersUrl = value;
    } else {
      throw new Error(`Unknown option: ${arg}`);
    }
  }

  return opts;
}

/**
 * Execute the CLI security checks and return process exit code.
 * @param {string[]} argv
 * @param {{
 *   stdout?: (msg: string) => void;
 *   stderr?: (msg: string) => void;
 *   fetchImpl?: typeof globalThis.fetch;
 * }} [deps]
 * @returns {Promise<number>}
 */
export async function runCli(
  argv,
  { stdout = console.log, stderr = console.error, fetchImpl = globalThis.fetch } = {},
) {
  const opts = parseArgs(argv);
  const effectiveRoot = !opts.rootDir && !opts.buildDir && !opts.headersUrl ? process.cwd() : opts.rootDir;

  /** @type {string[]} */
  const findings = [];
  let filesScanned = 0;
  let htmlCount = 0;

  if (effectiveRoot) {
    const res = await auditRepository(path.resolve(effectiveRoot));
    findings.push(...res.findings);
    filesScanned = res.filesScanned;
  }

  if (opts.buildDir) {
    const res = await auditBuildDir(path.resolve(opts.buildDir));
    findings.push(...res.findings);
    htmlCount = res.htmlCount;
  }

  if (opts.headersUrl) {
    findings.push(...(await fetchAndAuditHeaders(opts.headersUrl, { fetchImpl })));
  }

  const ok = findings.length === 0;
  if (opts.json) {
    stdout(JSON.stringify({ ok, filesScanned, htmlCount, findings }, null, 2));
  } else if (ok) {
    stdout(`Security audit passed (source files: ${filesScanned}, HTML pages: ${htmlCount}).`);
  } else {
    stderr(`Security audit failed with ${findings.length} finding(s):`);
    for (const item of findings) {
      stderr(`  - ${item}`);
    }
  }

  return ok ? 0 : 1;
}

const isMain = path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  process.exitCode = await runCli(process.argv.slice(2));
}
