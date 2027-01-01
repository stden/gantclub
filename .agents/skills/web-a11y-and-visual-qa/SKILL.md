---
name: web-a11y-and-visual-qa
description: >-
  Use this skill when auditing or verifying accessibility (WCAG 2.2 AA), strict
  CSP and Trusted Types compatibility, semantic HTML, performance, or visual
  quality of gantclub.ee pages, Svelte components, and Admin UI dialogs.
---

# Web Accessibility, Security & Visual QA

Run through this checklist whenever modifying UI markup, styles, modals, or
client-side interactions.

## Accessibility (WCAG 2.2 AA)

- Maintain text contrast ≥ `4.5:1` for body copy and ≥ `3:1` for large text and UI borders on both warm-paper (`--paper`/`--surface`) and dark hero (`--navy-deep`) surfaces.
- Preserve visible `:focus-visible` outlines (`--blue` on light backgrounds, `--yellow` / `#f3d27d` on dark hero and footer backgrounds) and minimum `44px` tap targets for interactive links and buttons.
- Use semantic landmarks (`<header>`, `<main id="main" tabindex="-1">`, `<footer>`, `<nav>`, `<section aria-labelledby="...">`), `<dialog>` for modals with close handlers, `<dl>` for key-value facts, and `aria-live="polite"` for status updates.
- Mark decorative icons and images with `aria-hidden="true"` and empty `alt=""`; provide concise Russian/localized `alt` text for content photos.

## Strict CSP, Trusted Types & Svelte Standards

- Zero inline executable `<script>` tags (`script-src 'self'`).
- Zero `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `eval`, or `{@html ...}` (enforced by ESLint and `scripts/check-security.mjs`).
- Avoid dynamic `target={...}` attributes in Svelte; branch with `{#if item.external}` and literal `target="_blank" rel="noopener noreferrer"`.
- Avoid deprecated Svelte `class:` directives and `{@const ...}` in new components; prefer `class={...}` expressions and `$derived`.
- Avoid `@lucide/svelte` wrappers in components tested for inline SVG purity (e.g., `AboutPage` tree).

## Performance & Layout Stability

- Keep font preloads matched to active locale (`ru`/`uk` Cyrillic vs `en`/`et` Latin) in `src/routes/+layout.svelte`.
- Keep every rendered `<img>` sized with explicit `width`/`height` and `decoding="async"` (`fetchpriority="high"` only on the LCP hero image).

## Verification

1. Run `npm run check && npm run lint`.
2. Run `npm run test:coverage && npm run test:bdd` (both require 100% coverage).
3. Run `npm run build && npm run security:build`.
