import { execFile } from 'node:child_process';
import { existsSync } from 'node:fs';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { ANTHOLOGY_PDF_PATH, REPO_DOC_PDFS } from '../src/lib/pdf-catalog.ts';

const execFileAsync = promisify(execFile);

const IMAGE_LINE_RE = /^!\[([^\]]*)\]\(([^)\s]+)\)$/;
const HEADING_RE = /^(#{1,4})\s+(.+)$/;
const ORDERED_ITEM_RE = /^\d+\.\s+(.+)$/;
const BULLET_ITEM_RE = /^[-*]\s+(.+)$/;
const FENCE_RE = /^```([a-z0-9_-]*)/i;
const TABLE_SEP_RE = /^\|?(?:\s*:?-{3,}:?\s*\|)+\s*:?-{3,}:?\s*\|?$/;

/** @param {string} value */
export function escapeHtml(value) {
  return String(value)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

/** @param {string} line */
export function inlineMarkdownToHtml(line) {
  const escaped = escapeHtml(line);
  return escaped
    .replace(/`([^`]+)`/g, (_m, code) => `<code>${code}</code>`)
    .replace(/\*\*([^*]+)\*\*/g, (_m, bold) => `<strong>${bold}</strong>`)
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_m, label, href) => {
      if (href.startsWith('https://') || href.startsWith('http://') || href.startsWith('mailto:')) {
        return `<a href="${href}">${label}</a>`;
      }
      return `<span class="pdf-ref">${label}</span>`;
    });
}

/**
 * Resolve a local image referenced from markdown or catalog metadata to a file:// URL.
 * @param {string} src
 * @param {{ rootDir: string; baseDir: string }} ctx
 * @param {(p: string) => boolean} [exists]
 */
export function resolveLocalImageUrl(src, ctx, exists = existsSync) {
  const candidates = [];
  if (src.startsWith('/')) {
    candidates.push(path.join(ctx.rootDir, 'static', src.slice(1)));
  } else {
    candidates.push(path.resolve(ctx.baseDir, src));
  }
  for (const candidate of candidates) {
    if (exists(candidate)) {
      return pathToFileURL(candidate).href;
    }
  }
  return '';
}

/** @param {string} row */
function parseTableCells(row) {
  return row
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((cell) => inlineMarkdownToHtml(cell.trim()));
}

/**
 * Convert markdown document body into print-ready HTML and extract heading TOC entries.
 * @param {string} markdown
 * @param {{ rootDir: string; baseDir: string; sectionPrefix?: string; skipFirstH1?: boolean }} ctx
 */
export function renderMarkdownToPrintHtml(markdown, ctx) {
  const lines = String(markdown).replace(/\r\n?/g, '\n').split('\n');
  /** @type {Array<{ id: string; level: number; text: string }>} */
  const toc = [];
  /** @type {string[]} */
  const out = [];
  const prefix = ctx.sectionPrefix || 'sec';
  let headingCounter = 0;
  let skippedTopH1 = !ctx.skipFirstH1;
  let i = 0;

  while (i < lines.length) {
    const trimmed = lines[i].trim();

    if (i === 0 && trimmed.startsWith('[English](')) {
      i += 1;
      continue;
    }
    if (!trimmed) {
      i += 1;
      continue;
    }

    const fenceMatch = FENCE_RE.exec(trimmed);
    if (fenceMatch) {
      const lang = fenceMatch[1].toLowerCase();
      const codeLines = [];
      i += 1;
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i]);
        i += 1;
      }
      i += 1;
      const escapedCode = escapeHtml(codeLines.join('\n'));
      if (lang === 'mermaid') {
        out.push(
          `<figure class="pdf-mermaid"><figcaption>Архитектурная схема (Mermaid)</figcaption><pre>${escapedCode}</pre></figure>`,
        );
      } else {
        out.push(`<pre class="pdf-code"><code>${escapedCode}</code></pre>`);
      }
      continue;
    }

    const headingMatch = HEADING_RE.exec(trimmed);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const text = headingMatch[2].trim();
      if (level === 1 && !skippedTopH1) {
        skippedTopH1 = true;
        i += 1;
        continue;
      }
      headingCounter += 1;
      const id = `${prefix}-${headingCounter}`;
      if (level === 2 || level === 3) {
        toc.push({ id, level, text });
      }
      out.push(`<h${level} id="${id}">${inlineMarkdownToHtml(text)}</h${level}>`);
      i += 1;
      continue;
    }

    if (trimmed === '---' || trimmed === '***') {
      out.push('<hr />');
      i += 1;
      continue;
    }

    const imgMatch = IMAGE_LINE_RE.exec(trimmed);
    if (imgMatch) {
      const alt = imgMatch[1].trim();
      const imgUrl = resolveLocalImageUrl(imgMatch[2].trim(), ctx);
      if (imgUrl) {
        out.push(
          `<figure class="pdf-figure"><img src="${imgUrl}" alt="${escapeHtml(alt)}" /><figcaption>${escapeHtml(alt)}</figcaption></figure>`,
        );
      }
      i += 1;
      continue;
    }

    if (trimmed.startsWith('|') && i + 1 < lines.length && TABLE_SEP_RE.test(lines[i + 1].trim())) {
      const headers = parseTableCells(trimmed);
      i += 2;
      const rows = [];
      while (i < lines.length && lines[i].trim().startsWith('|')) {
        rows.push(parseTableCells(lines[i].trim()));
        i += 1;
      }
      const headHtml = headers.map((h) => `<th>${h}</th>`).join('');
      const bodyHtml = rows
        .map((cells) => `<tr>${cells.map((c) => `<td>${c}</td>`).join('')}</tr>`)
        .join('');
      out.push(`<table><thead><tr>${headHtml}</tr></thead><tbody>${bodyHtml}</tbody></table>`);
      continue;
    }

    if (trimmed.startsWith('>')) {
      const quoteLines = [];
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        quoteLines.push(inlineMarkdownToHtml(lines[i].trim().replace(/^>\s?/, '')));
        i += 1;
      }
      out.push(`<blockquote>${quoteLines.join(' ')}</blockquote>`);
      continue;
    }

    if (BULLET_ITEM_RE.test(trimmed)) {
      const items = [];
      while (i < lines.length) {
        const m = BULLET_ITEM_RE.exec(lines[i].trim());
        if (!m) break;
        items.push(`<li>${inlineMarkdownToHtml(m[1])}</li>`);
        i += 1;
      }
      out.push(`<ul>${items.join('')}</ul>`);
      continue;
    }

    if (ORDERED_ITEM_RE.test(trimmed)) {
      const items = [];
      while (i < lines.length) {
        const m = ORDERED_ITEM_RE.exec(lines[i].trim());
        if (!m) break;
        items.push(`<li>${inlineMarkdownToHtml(m[1])}</li>`);
        i += 1;
      }
      out.push(`<ol>${items.join('')}</ol>`);
      continue;
    }

    const paraLines = [];
    while (i < lines.length) {
      const next = lines[i].trim();
      if (
        !next ||
        FENCE_RE.test(next) ||
        HEADING_RE.test(next) ||
        IMAGE_LINE_RE.test(next) ||
        BULLET_ITEM_RE.test(next) ||
        ORDERED_ITEM_RE.test(next) ||
        next.startsWith('>') ||
        next === '---' ||
        next === '***' ||
        (next.startsWith('|') && i + 1 < lines.length && TABLE_SEP_RE.test(lines[i + 1].trim()))
      ) {
        break;
      }
      paraLines.push(inlineMarkdownToHtml(next));
      i += 1;
    }
    out.push(`<p>${paraLines.join(' ')}</p>`);
  }

  return { html: out.join('\n'), toc };
}

/** @param {string} rootDir @param {(p: string) => boolean} [exists] */
export function buildFontFacesCss(rootDir, exists = existsSync) {
  /** @type {Array<[string, number, string]>} */
  const specs = [
    ['Manrope', 800, '@fontsource/manrope/files/manrope-cyrillic-800-normal.woff2'],
    ['Manrope', 800, '@fontsource/manrope/files/manrope-latin-800-normal.woff2'],
    ['Manrope', 600, '@fontsource/manrope/files/manrope-cyrillic-600-normal.woff2'],
    ['Golos Text', 400, '@fontsource/golos-text/files/golos-text-cyrillic-400-normal.woff2'],
    ['Golos Text', 400, '@fontsource/golos-text/files/golos-text-latin-400-normal.woff2'],
    ['Golos Text', 600, '@fontsource/golos-text/files/golos-text-cyrillic-600-normal.woff2'],
    ['Playfair Display', 600, '@fontsource/playfair-display/files/playfair-display-cyrillic-600-normal.woff2'],
  ];
  const rules = [];
  for (const [family, weight, rel] of specs) {
    const abs = path.join(rootDir, 'node_modules', rel);
    if (exists(abs)) {
      rules.push(
        `@font-face { font-family: '${family}'; font-weight: ${weight}; font-style: normal; src: url('${pathToFileURL(abs).href}') format('woff2'); }`,
      );
    }
  }
  return rules.join('\n');
}

/**
 * Render an editorial A4 print HTML document for headless Chrome `--print-to-pdf`.
 * @param {{ title: string; subtitle: string; eyebrow: string; coverUrl?: string; toc: Array<{ id: string; level: number; text: string }>; bodyHtml: string; rootDir: string }} opts
 */
export function wrapPrintDocument(opts) {
  const fontCss = buildFontFacesCss(opts.rootDir);
  const coverHtml = opts.coverUrl
    ? `<figure class="pdf-cover-art"><img src="${opts.coverUrl}" alt="${escapeHtml(opts.title)}" /></figure>`
    : '';
  const tocItems = opts.toc
    .filter((t) => t.level <= 2)
    .map((item) => `<li><a href="#${item.id}">${escapeHtml(item.text)}</a></li>`)
    .join('\n');
  const tocHtml = tocItems
    ? `<nav class="pdf-toc"><h2>Содержание</h2><ol>${tocItems}</ol></nav>`
    : '';

  return `<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8" />
<title>${escapeHtml(opts.title)}</title>
<style>
${fontCss}
@page { size: A4; margin: 16mm 15mm 18mm 15mm; }
* { box-sizing: border-box; }
body {
  margin: 0;
  color: #181c24;
  background: #ffffff;
  font-family: 'Golos Text', 'DejaVu Sans', sans-serif;
  font-size: 10.5pt;
  line-height: 1.56;
  overflow-wrap: anywhere;
}
.pdf-hero {
  background: #071122;
  color: #fcf6ea;
  border-radius: 12px;
  padding: 22px 24px;
  margin-bottom: 16px;
}
.pdf-eyebrow {
  margin: 0 0 8px;
  color: #f7ec9e;
  font-family: 'Manrope', 'DejaVu Sans', sans-serif;
  font-size: 8.5pt;
  font-weight: 800;
  letter-spacing: 0.09em;
  text-transform: uppercase;
}
.pdf-hero h1 {
  margin: 0 0 8px;
  font-family: 'Manrope', 'DejaVu Sans', sans-serif;
  font-size: 20pt;
  font-weight: 800;
  line-height: 1.18;
}
.pdf-subtitle { margin: 0; color: #cbd5e1; font-size: 10.5pt; }
.pdf-cover-art { margin: 0 0 18px; }
.pdf-cover-art img { width: 100%; max-height: 220px; object-fit: cover; border-radius: 10px; border: 1px solid #deddd5; }
.pdf-toc {
  background: #f8f7f2;
  border: 1px solid #deddd5;
  border-radius: 10px;
  padding: 14px 18px;
  margin-bottom: 20px;
  break-inside: avoid;
}
.pdf-toc h2 { margin: 0 0 8px; font-size: 12pt; border: 0; padding: 0; }
.pdf-toc ol { margin: 0; padding-left: 20px; columns: 2; column-gap: 18px; }
.pdf-toc li { margin-bottom: 4px; font-size: 9.5pt; }
.pdf-toc a { color: #2247e7; text-decoration: none; }
h1, h2, h3, h4 {
  font-family: 'Manrope', 'DejaVu Sans', sans-serif;
  color: #181c24;
  break-after: avoid;
}
h2 {
  margin: 22px 0 10px;
  padding-bottom: 4px;
  border-bottom: 1px solid #deddd5;
  font-size: 14pt;
}
h3 { margin: 14px 0 6px; font-size: 11.5pt; }
p { margin: 0 0 9px; }
a { color: #2247e7; word-break: break-word; }
.pdf-ref { font-weight: 600; color: #1735c5; }
ul, ol { margin: 0 0 10px; padding-left: 20px; }
li { margin-bottom: 4px; }
blockquote {
  margin: 10px 0 12px;
  padding: 8px 14px;
  border-left: 3px solid #2247e7;
  background: #f8f7f2;
  break-inside: avoid;
}
code {
  font-family: 'DejaVu Sans Mono', monospace;
  font-size: 9pt;
  background: #efeee8;
  padding: 1px 4px;
  border-radius: 4px;
}
pre {
  background: #0f172a;
  color: #f8fafc;
  padding: 10px 12px;
  border-radius: 8px;
  font-family: 'DejaVu Sans Mono', monospace;
  font-size: 8.3pt;
  line-height: 1.42;
  white-space: pre-wrap;
  break-inside: avoid;
}
pre code { background: transparent; padding: 0; color: inherit; }
table {
  width: 100%;
  border-collapse: collapse;
  margin: 10px 0 14px;
  font-size: 8.8pt;
  break-inside: avoid;
}
th, td {
  border: 1px solid #deddd5;
  padding: 6px 8px;
  text-align: left;
  vertical-align: top;
}
th { background: #efeee8; font-weight: 700; }
.pdf-figure, .pdf-mermaid { margin: 12px 0 16px; break-inside: avoid; }
.pdf-figure img { width: 100%; max-height: 290px; object-fit: contain; border-radius: 8px; border: 1px solid #deddd5; background: #ffffff; }
.pdf-figure figcaption, .pdf-mermaid figcaption { margin-top: 4px; font-size: 8.5pt; color: #555968; }
.pdf-chapter { page-break-before: always; }
.pdf-footer { margin-top: 22px; padding-top: 8px; border-top: 1px solid #deddd5; font-size: 8.5pt; color: #555968; }
</style>
</head>
<body>
  <header class="pdf-hero">
    <p class="pdf-eyebrow">${escapeHtml(opts.eyebrow)}</p>
    <h1>${escapeHtml(opts.title)}</h1>
    <p class="pdf-subtitle">${escapeHtml(opts.subtitle)}</p>
  </header>
  ${coverHtml}
  ${tocHtml}
  <main>${opts.bodyHtml}</main>
  <footer class="pdf-footer">GANT Discussion Club Tallinn · https://gantclub.ee · @GantClub</footer>
</body>
</html>`;
}

/**
 * Locate headless Chromium / Chrome binary for PDF compilation.
 * @param {NodeJS.ProcessEnv} [env]
 * @param {(p: string) => boolean} [exists]
 * @returns {string}
 */
export function resolveChromeBin(env = process.env, exists = existsSync) {
  /** @type {string[]} */
  const candidates = [
    ...(env.PDF_CHROME_BIN ? [env.PDF_CHROME_BIN] : []),
    '/usr/bin/google-chrome',
    '/usr/bin/chromium',
    '/usr/bin/chromium-browser',
  ];
  for (const bin of candidates) {
    if (exists(bin)) return bin;
  }
  throw new Error('Headless Chrome/Chromium binary not found; set PDF_CHROME_BIN.');
}

/** @param {{ workDir: string; html: string; outPath: string; chromeBin: string; execChrome?: (bin: string, args: string[]) => Promise<unknown> }} job */
async function compilePdfJob(job) {
  await fs.mkdir(path.dirname(job.outPath), { recursive: true });
  const baseName = `${path.basename(job.outPath, '.pdf')}-${Math.random().toString(36).slice(2, 8)}.html`;
  const htmlPath = path.join(job.workDir, baseName);
  await fs.writeFile(htmlPath, job.html, 'utf8');
  const args = [
    '--headless',
    '--disable-gpu',
    '--no-sandbox',
    '--disable-dev-shm-usage',
    '--allow-file-access-from-files',
    '--no-pdf-header-footer',
    `--print-to-pdf=${job.outPath}`,
    pathToFileURL(htmlPath).href,
  ];
  const run = job.execChrome || ((bin, argv) => execFileAsync(bin, argv, { timeout: 60_000 }));
  await run(job.chromeBin, args);
}

/**
 * Load articles from PostgreSQL when configured and reachable; return [] otherwise.
 * @param {string} [rootDir]
 * @param {Record<string, string | undefined>} [env]
 * @returns {Promise<Array<any>>}
 */
export async function defaultQueryDbArticles(rootDir = process.cwd(), env = process.env) {
  const { openDatabase, readArticlesCatalog, resolveDatabaseUrl } = await import('../server/db.ts');
  let dbUrl;
  try {
    dbUrl = resolveDatabaseUrl(rootDir, env);
  } catch {
    return [];
  }
  const db = openDatabase(dbUrl);
  const rows = await readArticlesCatalog(db).catch(() => []);
  await db.close();
  return rows;
}

/**
 * Load published `kind === 'article'` items from PostgreSQL merged with `db/seed.json`.
 * @param {string} rootDir
 * @param {{ queryDbArticles?: (dir: string) => Promise<Array<any>> }} [options]
 * @returns {Promise<Array<any>>}
 */
export async function loadPublishedArticles(rootDir, options = {}) {
  const seedRaw = await fs.readFile(path.join(rootDir, 'db', 'seed.json'), 'utf8');
  const seed = JSON.parse(seedRaw);
  const queryDb = options.queryDbArticles || defaultQueryDbArticles;
  const dbArticles = await queryDb(rootDir);

  /** @type {Map<string, any>} */
  const bySlug = new Map();
  for (const art of seed.articles || []) {
    bySlug.set(art.slug, art);
  }
  for (const art of dbArticles) {
    bySlug.set(art.slug, art);
  }
  return [...bySlug.values()].filter(
    (art) => art.kind === 'article' && art.status === 'published',
  );
}

/**
 * Compile all website textbook PDFs, repository docs PDFs, and the unified anthology PDF.
 * @param {string} [rootDir]
 * @param {{ chromeBin?: string; execChrome?: (bin: string, args: string[]) => Promise<unknown>; concurrency?: number; queryDbArticles?: (dir: string) => Promise<Array<any>>; onlyMissing?: boolean }} [options]
 */
export async function buildAllPdfs(rootDir = process.cwd(), options = {}) {
  const articles = await loadPublishedArticles(rootDir, {
    queryDbArticles: options.queryDbArticles,
  });
  const anthologyCover = resolveLocalImageUrl('/images/gallery/gantclub-pdf-anthology-cover.webp', {
    rootDir,
    baseDir: rootDir,
  });

  /** @type {Array<{ outPath: string; html: string }>} */
  const jobs = [];
  /** @type {Array<{ id: string; level: number; text: string }>} */
  const anthologyToc = [];
  const anthologySections = [];

  for (const [idx, art] of articles.entries()) {
    const title = art.title?.ru || art.slug;
    const subtitle = art.summary?.ru || '';
    const body = art.body?.ru || '';
    const rendered = renderMarkdownToPrintHtml(body, {
      rootDir,
      baseDir: rootDir,
      sectionPrefix: `art-${idx}`,
    });
    const coverUrl = art.image?.url
      ? resolveLocalImageUrl(art.image.url, { rootDir, baseDir: rootDir })
      : anthologyCover;

    jobs.push({
      outPath: path.join(rootDir, 'static', 'pdf', 'articles', `${art.slug}.pdf`),
      html: wrapPrintDocument({
        title,
        subtitle,
        eyebrow: `GANT CLUB · УЧЕБНИК · ${art.publishedAt.slice(0, 10)}`,
        coverUrl,
        toc: rendered.toc,
        bodyHtml: rendered.html,
        rootDir,
      }),
    });

    const chapId = `chap-${idx + 1}`;
    anthologyToc.push({ id: chapId, level: 2, text: title });
    anthologySections.push(
      `<section class="pdf-chapter"><h2 id="${chapId}">${escapeHtml(title)}</h2><p class="pdf-subtitle">${escapeHtml(subtitle)}</p>${rendered.html}</section>`,
    );
  }

  for (const [idx, doc] of REPO_DOC_PDFS.entries()) {
    const absDoc = path.join(rootDir, doc.docPath);
    const md = await fs.readFile(absDoc, 'utf8');
    const rendered = renderMarkdownToPrintHtml(md, {
      rootDir,
      baseDir: path.dirname(absDoc),
      sectionPrefix: `doc-${idx}`,
      skipFirstH1: true,
    });
    const docCover =
      doc.slug === 'vulnerability-management-and-cve-guide'
        ? resolveLocalImageUrl('/images/gallery/article-cve-vulnerability-remediation.webp', {
            rootDir,
            baseDir: rootDir,
          })
        : anthologyCover;

    jobs.push({
      outPath: path.join(rootDir, 'static', 'pdf', 'docs', `${doc.slug}.pdf`),
      html: wrapPrintDocument({
        title: doc.title,
        subtitle: doc.summary,
        eyebrow: `GANT CLUB · ${doc.category}`,
        coverUrl: docCover,
        toc: rendered.toc,
        bodyHtml: rendered.html,
        rootDir,
      }),
    });
  }

  const cveDoc = REPO_DOC_PDFS[0];
  const cveMd = await fs.readFile(path.join(rootDir, cveDoc.docPath), 'utf8');
  const cveRendered = renderMarkdownToPrintHtml(cveMd, {
    rootDir,
    baseDir: path.dirname(path.join(rootDir, cveDoc.docPath)),
    sectionPrefix: 'cve-full',
    skipFirstH1: true,
  });
  anthologyToc.push({ id: 'chap-cve', level: 2, text: cveDoc.title });
  anthologySections.push(
    `<section class="pdf-chapter"><h2 id="chap-cve">${escapeHtml(cveDoc.title)}</h2>${cveRendered.html}</section>`,
  );

  jobs.push({
    outPath: path.join(rootDir, 'static', ANTHOLOGY_PDF_PATH.slice(1)),
    html: wrapPrintDocument({
      title: 'Полный сборник учебников GANT Club',
      subtitle: 'AI Agents & RAG, Cloud-Native & Data, Rust & Lean 4, Кибербезопасность, перечни CVE и формальная верификация.',
      eyebrow: 'GANT DISCUSSION CLUB · COMPLETE ANTHOLOGY · 2026',
      coverUrl: anthologyCover,
      toc: anthologyToc,
      bodyHtml: anthologySections.join('\n'),
      rootDir,
    }),
  });

  const pendingJobs = options.onlyMissing ? jobs.filter((job) => !existsSync(job.outPath)) : jobs;
  if (pendingJobs.length === 0) {
    return { count: 0, files: [] };
  }

  const chromeBin = options.chromeBin || resolveChromeBin();
  const workDir = await fs.mkdtemp(path.join(os.tmpdir(), 'gant-pdf-html-'));
  const concurrency = Math.max(1, options.concurrency || 4);
  try {
    let cursor = 0;
    const workers = Array.from({ length: Math.min(concurrency, pendingJobs.length) }, async () => {
      while (cursor < pendingJobs.length) {
        const current = pendingJobs[cursor++];
        await compilePdfJob({
          ...current,
          workDir,
          chromeBin,
          execChrome: options.execChrome,
        });
      }
    });
    await Promise.all(workers);
  } finally {
    await fs.rm(workDir, { recursive: true, force: true });
  }

  return {
    count: pendingJobs.length,
    files: pendingJobs.map((j) => j.outPath),
  };
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const result = await buildAllPdfs();
  console.log(`Built ${result.count} PDF documents in static/pdf/`);
}
