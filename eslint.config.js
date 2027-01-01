import js from '@eslint/js';
import { defineConfig, globalIgnores } from 'eslint/config';
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';
import ts from 'typescript-eslint';

export default defineConfig(
  globalIgnores(['.svelte-kit/', 'build/', 'releases/', 'coverage/', 'backend/target/', 'formal/specs/.lake/', 'formal/lean/.lake/', 'formal/aeneas/lean/.lake/', 'formal/aeneas/rust/target/']),
  js.configs.recommended,
  {
    files: ['**/*.{ts,svelte}'],
    extends: [ts.configs.recommended],
  },
  svelte.configs.recommended,
  {
    files: ['**/*.svelte'],
    languageOptions: { parserOptions: { parser: ts.parser } },
    // The static site is served at the domain root and uses root-relative links.
    rules: {
      'svelte/no-navigation-without-resolve': ['error', { ignoreLinks: true }],
      'svelte/no-at-html-tags': 'error',
      'svelte/no-target-blank': ['error', { allowReferrer: true, enforceDynamicLinks: 'always' }],
      'svelte/no-raw-special-elements': 'error',
    },
  },
  {
    files: ['**/*.{js,mjs,ts,svelte}'],
    rules: {
      'no-eval': 'error',
      'no-implied-eval': 'error',
      'no-new-func': 'error',
      'no-script-url': 'error',
      'no-proto': 'error',
      'no-caller': 'error',
      'no-extend-native': 'error',
      'no-restricted-properties': [
        'error',
        {
          object: 'document',
          property: 'write',
          message: 'Avoid document.write() to prevent DOM XSS.',
        },
        {
          object: 'document',
          property: 'writeln',
          message: 'Avoid document.writeln() to prevent DOM XSS.',
        },
        {
          property: 'insertAdjacentHTML',
          message: 'Avoid insertAdjacentHTML() to prevent DOM XSS.',
        },
      ],
      'no-restricted-syntax': [
        'error',
        {
          selector: 'AssignmentExpression[left.property.name=/^(innerHTML|outerHTML)$/]',
          message: 'Do not assign to innerHTML or outerHTML; use textContent or safe DOM APIs.',
        },
      ],
    },
  },
  {
    files: ['**/*.mjs', 'benchmarks/**/*.ts', 'eslint.config.js'],
    languageOptions: { globals: globals.node },
  },
  {
    files: ['server/public/**/*.js', '**/*.svelte'],
    languageOptions: { globals: globals.browser },
  },
);
