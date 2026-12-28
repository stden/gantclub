import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

/**
 * @param {string} dir
 * @returns {Promise<string[]>}
 */
async function walkHtmlFiles(dir) {
  const entries = await fs.readdir(dir, { withFileTypes: true });
  /** @type {string[]} */
  const files = [];
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...(await walkHtmlFiles(full)));
    } else if (entry.isFile() && entry.name.endsWith('.html')) {
      files.push(full);
    }
  }
  return files;
}

const INLINE_BOOT_RE =
  /<script>\s*\{\s*(__sveltekit_([a-z0-9]+)\s*=[\s\S]*?)\s*\}\s*<\/script>/;

const SCRIPT_TAG_RE = /<script\b([^>]*)>/gi;
const BOOTSTRAP_BATCH_SIZE = 16;

export async function externalizeBootstrap(
  buildDir = path.resolve(process.env.BUILD_OUT_DIR || 'build'),
) {
  const entryDir = path.join(buildDir, '_app', 'immutable', 'entry');
  await fs.mkdir(entryDir, { recursive: true });
  const htmlFiles = await walkHtmlFiles(buildDir);
  const writtenBootHashes = new Set();

  /** @param {string} file */
  async function processHtmlFile(file) {
    let html = await fs.readFile(file, 'utf8');
    const match = html.match(INLINE_BOOT_RE);
    if (match) {
      const kitVar = `__sveltekit_${match[2]}`;

      html = html.replace(
        '<div style="display: contents">',
        '<div style="display: contents" data-sveltekit-root>',
      );

      const body = match[1]
        .replace(`${kitVar} =`, `window.${kitVar} =`)
        .replace(`kit.init(${kitVar})`, `kit.init(window.${kitVar})`)
        .replace(
          'const element = document.currentScript.parentElement;',
          'const element = document.querySelector("[data-sveltekit-root]");',
        )
        .replace(/import\("\.?\.?(?:\/\.\.)*\/_app\//g, 'import("/_app/');

      const bootJs = `if (typeof window !== "undefined" && window.trustedTypes?.createPolicy && !window.trustedTypes.defaultPolicy) {\n  window.trustedTypes.createPolicy("default", { createHTML: (input) => input });\n}\n{\n${body}\n}\n`;

      const hash = crypto.createHash('sha256').update(bootJs).digest('hex').slice(0, 10);
      const bootFileName = `boot.${hash}.js`;
      if (!writtenBootHashes.has(hash)) {
        writtenBootHashes.add(hash);
        await fs.writeFile(path.join(entryDir, bootFileName), bootJs, 'utf8');
      }

      const bootSrc = `/_app/immutable/entry/${bootFileName}`;
      const modulePreloadTag = `<link href="${bootSrc}" rel="modulepreload">`;
      if (!html.includes(modulePreloadTag)) {
        html = html.replace('</head>', `\t\t${modulePreloadTag}\n\t</head>`);
      }

      html = html.replace(
        INLINE_BOOT_RE,
        `<script type="module" src="${bootSrc}"></script>`,
      );
      await fs.writeFile(file, html, 'utf8');
    }

    for (const tag of html.matchAll(SCRIPT_TAG_RE)) {
      const attrs = tag[1];
      if (!/\bsrc\s*=/.test(attrs) && !/\btype\s*=\s*["']application\/ld\+json["']/i.test(attrs)) {
        throw new Error(`Unexternalized inline <script> detected in ${file}`);
      }
    }
  }

  for (let i = 0; i < htmlFiles.length; i += BOOTSTRAP_BATCH_SIZE) {
    await Promise.all(htmlFiles.slice(i, i + BOOTSTRAP_BATCH_SIZE).map(processHtmlFile));
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  await externalizeBootstrap();
}
