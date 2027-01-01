import fs from 'node:fs/promises';
import path from 'node:path';

export const INDEXNOW_KEY = '8f3c2e7b4a915d60e12c8b4f903a7d1e';
export const INDEXNOW_ENDPOINT = 'https://api.indexnow.org/indexnow';

/**
 * Extract canonical URLs from a sitemap.xml string.
 * @param {string} xml
 * @returns {string[]}
 */
export function extractSitemapUrls(xml) {
  return [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1].trim()).filter(Boolean);
}

/**
 * Notify IndexNow after an atomic release build swap.
 * Skips cleanly when sitemap.xml is absent or empty, and never throws on network error.
 * @param {{ releaseDir: string; host?: string; key?: string; endpoint?: string; fetchImpl?: typeof globalThis.fetch }} options
 */
export async function submitIndexNow({
  releaseDir,
  host = 'gantclub.ee',
  key = INDEXNOW_KEY,
  endpoint = INDEXNOW_ENDPOINT,
  fetchImpl = globalThis.fetch,
}) {
  let xml;
  try {
    xml = await fs.readFile(path.join(releaseDir, 'sitemap.xml'), 'utf8');
  } catch {
    return { submitted: false, skipped: true, reason: 'no-sitemap', count: 0 };
  }

  const urlList = extractSitemapUrls(xml);
  if (urlList.length === 0) {
    return { submitted: false, skipped: true, reason: 'no-urls', count: 0 };
  }

  try {
    const res = await fetchImpl(endpoint, {
      method: 'POST',
      headers: { 'content-type': 'application/json; charset=utf-8' },
      body: JSON.stringify({
        host,
        key,
        keyLocation: `https://${host}/${key}.txt`,
        urlList,
      }),
    });
    return { submitted: res.ok, skipped: false, status: res.status, count: urlList.length };
  } catch (err) {
    return {
      submitted: false,
      skipped: false,
      error: err instanceof Error ? err.message : String(err),
      count: urlList.length,
    };
  }
}
