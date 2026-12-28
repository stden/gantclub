import { loadLocalLlmCatalog } from '../../lib/ollama.ts';

export async function load() {
  const catalog = await loadLocalLlmCatalog();
  return { catalog };
}
