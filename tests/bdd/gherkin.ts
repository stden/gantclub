import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { afterEach, describe, test } from 'node:test';

export type StepKeyword = 'Given' | 'When' | 'Then' | 'And' | 'But';

export interface ParsedStep {
  keyword: StepKeyword;
  text: string;
  dataTable?: string[][];
  docString?: string;
}

export interface ParsedScenario {
  name: string;
  steps: ParsedStep[];
}

export interface ParsedFeature {
  name: string;
  background: ParsedStep[];
  scenarios: ParsedScenario[];
}

const STEP_PREFIX_RE = /^(Given|When|Then|And|But)\s+(.+)$/;

function parseTableRow(line: string): string[] {
  return line
    .trim()
    .slice(1, -1)
    .split('|')
    .map((cell) => cell.trim());
}

function replacePlaceholders(text: string, row: Record<string, string>): string {
  return text.replace(/<([^>]+)>/g, (_, key: string) => row[key] ?? `<${key}>`);
}

function materializeSteps(steps: ParsedStep[], row: Record<string, string>): ParsedStep[] {
  return steps.map((step) => ({
    keyword: step.keyword,
    text: replacePlaceholders(step.text, row),
    dataTable: step.dataTable?.map((cells) => cells.map((cell) => replacePlaceholders(cell, row))),
    docString: step.docString !== undefined ? replacePlaceholders(step.docString, row) : undefined,
  }));
}

export function parseGherkin(source: string): ParsedFeature {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  let featureName = 'Unnamed Feature';
  const background: ParsedStep[] = [];
  const scenarios: ParsedScenario[] = [];

  type Mode = 'root' | 'background' | 'scenario' | 'outline' | 'examples';
  let mode: Mode = 'root';
  let activeTitle = '';
  let activeSteps: ParsedStep[] = [];
  let exampleRows: string[][] = [];
  let inDocString = false;
  let docStringLines: string[] = [];

  const flushScenarioOrOutline = () => {
    if (mode === 'scenario') {
      scenarios.push({ name: activeTitle, steps: activeSteps });
    } else if (mode === 'examples' && exampleRows.length >= 2) {
      const [headers, ...rows] = exampleRows;
      rows.forEach((cells, rowIdx) => {
        const record: Record<string, string> = {};
        headers.forEach((h, i) => {
          record[h] = cells[i] ?? '';
        });
        scenarios.push({
          name: `${activeTitle} [Example ${rowIdx + 1}]`,
          steps: materializeSteps(activeSteps, record),
        });
      });
    }
    activeTitle = '';
    activeSteps = [];
    exampleRows = [];
  };

  for (const rawLine of lines) {
    const trimmed = rawLine.trim();

    if (trimmed === '"""') {
      const currentTarget = mode === 'background' ? background : activeSteps;
      if (inDocString) {
        const lastStep = currentTarget[currentTarget.length - 1];
        if (lastStep) {
          lastStep.docString = docStringLines.join('\n');
        }
        inDocString = false;
        docStringLines = [];
      } else {
        inDocString = true;
        docStringLines = [];
      }
      continue;
    }

    if (inDocString) {
      docStringLines.push(rawLine);
      continue;
    }

    if (!trimmed || trimmed.startsWith('#') || trimmed.startsWith('@')) {
      continue;
    }

    if (trimmed.startsWith('Feature:')) {
      featureName = trimmed.slice('Feature:'.length).trim();
      continue;
    }

    if (trimmed.startsWith('Background:')) {
      flushScenarioOrOutline();
      mode = 'background';
      continue;
    }

    if (trimmed.startsWith('Scenario Outline:')) {
      flushScenarioOrOutline();
      mode = 'outline';
      activeTitle = trimmed.slice('Scenario Outline:'.length).trim();
      activeSteps = [];
      continue;
    }

    if (trimmed.startsWith('Scenario:')) {
      flushScenarioOrOutline();
      mode = 'scenario';
      activeTitle = trimmed.slice('Scenario:'.length).trim();
      activeSteps = [];
      continue;
    }

    if (trimmed.startsWith('Examples:')) {
      mode = 'examples';
      exampleRows = [];
      continue;
    }

    if (trimmed.startsWith('|') && trimmed.endsWith('|')) {
      const row = parseTableRow(trimmed);
      if (mode === 'examples') {
        exampleRows.push(row);
      } else {
        const target = mode === 'background' ? background : activeSteps;
        const lastStep = target[target.length - 1];
        if (lastStep) {
          lastStep.dataTable = lastStep.dataTable ?? [];
          lastStep.dataTable.push(row);
        }
      }
      continue;
    }

    const match = trimmed.match(STEP_PREFIX_RE);
    if (match) {
      const target = mode === 'background' ? background : activeSteps;
      target.push({
        keyword: match[1] as StepKeyword,
        text: match[2].trim(),
      });
    }
  }

  flushScenarioOrOutline();
  return { name: featureName, background, scenarios };
}

export type StepHandler<Ctx> = (
  ctx: Ctx,
  args: string[],
  extra: { dataTable?: string[][]; docString?: string },
) => Promise<void> | void;

export interface StepDefinition<Ctx> {
  pattern: RegExp;
  handler: StepHandler<Ctx>;
}

export class StepRegistry<Ctx> {
  private readonly definitions: StepDefinition<Ctx>[] = [];

  define(pattern: string | RegExp, handler: StepHandler<Ctx>): this {
    const regex = typeof pattern === 'string'
      ? new RegExp(`^${pattern.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`)
      : pattern;
    this.definitions.push({ pattern: regex, handler });
    return this;
  }

  async runStep(ctx: Ctx, step: ParsedStep): Promise<void> {
    for (const def of this.definitions) {
      const match = step.text.match(def.pattern);
      if (match) {
        await def.handler(ctx, match.slice(1), {
          dataTable: step.dataTable,
          docString: step.docString,
        });
        return;
      }
    }
    assert.fail(`Undefined BDD step: "${step.keyword} ${step.text}"`);
  }
}

export function runFeatureFile<Ctx>(
  featurePath: string,
  createContext: () => Promise<Ctx> | Ctx,
  registry: StepRegistry<Ctx>,
  teardown?: (ctx: Ctx) => Promise<void> | void,
): void {
  const feature = parseGherkin(readFileSync(featurePath, 'utf8'));
  describe(feature.name, () => {
    let activeCtx: Ctx | undefined;

    if (teardown) {
      afterEach(async () => {
        if (activeCtx !== undefined) {
          const toClean = activeCtx;
          activeCtx = undefined;
          await teardown(toClean);
        }
      });
    }

    for (const scenario of feature.scenarios) {
      test(scenario.name, async () => {
        activeCtx = await createContext();
        for (const step of [...feature.background, ...scenario.steps]) {
          await registry.runStep(activeCtx, step);
        }
      });
    }
  });
}
