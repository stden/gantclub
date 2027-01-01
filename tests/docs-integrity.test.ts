import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

const HARDCODED_PORT_RE = /\b(?:3842|11434|4183|8080|5432)\b/;

const NEW_GUIDES = [
  'docs/ru/algorithms-and-tech.md',
  'docs/ru/modern-web-technologies-textbook.md',
  'docs/ru/gantclub-technologies-textbook.md',
  'docs/ru/ai-agents-security-and-design.md',
  'docs/ru/local-llm-ollama-and-mcp.md',
  'docs/ru/docker.md',
  'docs/ru/llm-providers-guide.md',
  'docs/ru/aeneas-rust-lean4-textbook.md',
  'docs/ru/reliability-and-formal-verification-textbook.md',
  'docs/ru/ai-engineering-rag-agents-textbook.md',
  'docs/ru/cloud-native-k8s-iac-textbook.md',
  'docs/ru/data-engineering-postgres-streaming-textbook.md',
  'docs/ru/backend-systems-otel-security-textbook.md',
  'docs/ru/vulnerability-management-and-cve-guide.md',
];

const README_LINKED_GUIDES = NEW_GUIDES.filter((docPath) => docPath !== 'docs/ru/algorithms-and-tech.md');

function collectDocFiles(dir: string): string[] {
  const results: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectDocFiles(full));
    } else if (entry.isFile() && /\.(?:md|html|svg)$/i.test(entry.name)) {
      results.push(full);
    }
  }
  return results;
}

function extractRelativeMarkdownLinks(markdown: string): string[] {
  const withoutFences = markdown.replace(/```[\s\S]*?```/g, '');
  const links: string[] = [];
  for (const match of withoutFences.matchAll(/\[[^\]]+\]\(([^)\s]+)\)/g)) {
    const target = match[1];
    if (
      target.startsWith('#') ||
      target.startsWith('http://') ||
      target.startsWith('https://') ||
      target.startsWith('mailto:')
    ) {
      continue;
    }
    const withoutAnchor = target.split('#')[0];
    if (withoutAnchor) {
      links.push(withoutAnchor);
    }
  }
  return links;
}

test('documentation and diagrams contain no hardcoded internal service ports', () => {
  const files = [
    path.resolve('README.md'),
    path.resolve('README.ru.md'),
    path.resolve('README.et.md'),
    ...collectDocFiles(path.resolve('docs')),
  ];
  assert.ok(files.length > 0);
  for (const file of files) {
    const content = fs.readFileSync(file, 'utf8');
    const rel = path.relative(process.cwd(), file);
    assert.equal(HARDCODED_PORT_RE.test(content), false, `Hardcoded port found in ${rel}`);
  }
});

test('new Russian guides exist, are linked from READMEs, and have valid relative links', () => {
  const readmeEn = fs.readFileSync(path.resolve('README.md'), 'utf8');
  const readmeRu = fs.readFileSync(path.resolve('README.ru.md'), 'utf8');

  for (const guide of README_LINKED_GUIDES) {
    assert.ok(readmeEn.includes(`(${guide})`), `README.md missing link to ${guide}`);
    assert.ok(readmeRu.includes(`(${guide})`), `README.ru.md missing link to ${guide}`);
  }

  for (const guide of NEW_GUIDES) {
    const fullPath = path.resolve(guide);
    assert.ok(fs.existsSync(fullPath), `Missing guide: ${guide}`);
    const content = fs.readFileSync(fullPath, 'utf8');
    const links = extractRelativeMarkdownLinks(content);
    for (const relTarget of links) {
      const resolved = path.resolve(path.dirname(fullPath), relTarget);
      assert.ok(fs.existsSync(resolved), `Broken relative link in ${guide}: ${relTarget}`);
    }
  }
});

test('backend/Cargo.toml defines release-based profiling profile with debug symbols', () => {
  const cargoToml = fs.readFileSync(path.resolve('backend/Cargo.toml'), 'utf8');
  const match = cargoToml.match(/\[profile\.profiling\]([\s\S]*?)(?:\n\[|$)/);
  assert.ok(match, 'Missing [profile.profiling] in backend/Cargo.toml');
  const section = match[1];
  assert.match(section, /inherits\s*=\s*"release"/);
  assert.match(section, /debug\s*=\s*true/);
  assert.match(section, /strip\s*=\s*false/);
});
