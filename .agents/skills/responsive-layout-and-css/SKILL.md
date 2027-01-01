---
name: responsive-layout-and-css
description: >-
  Use this skill when writing or reviewing CSS layouts, grids, flexbox rows,
  spacing, breakpoints, or responsive media in gantclub.ee to prevent overflow,
  clipping, misalignment, and layout shifts across mobile and desktop viewports.
---

# Responsive Layout and CSS Architecture

Follow these rules when editing `src/routes/*.css`, `src/lib/styles/*.css`, or
`server/public/admin.css`.

## Logical Properties & Container Rhythm

- Prefer CSS logical properties (`inline-size`, `block-size`, `padding-block`, `padding-inline`, `margin-block`, `margin-inline`, `inset-inline-start`, `border-block-end`) over physical `width`/`height`/`left`/`right` properties.
- Wrap page bands inside `.shell` (`min(100% - 40px, 1248px)` on mobile, `min(100% - 56px, 1248px)` from `760px`, `min(100% - 112px, 1248px)` from `1170px`).
- Align breakpoints with the project scale: `760px` (tablet / multi-column), `1080px` (desktop nav & wide grids), `1170px` (expanded shell gutters).

## Grid Symmetry & Overflow Guards

- Always define fluid grid tracks with `minmax(0, 1fr)` (e.g., `repeat(3, minmax(0, 1fr))` or `repeat(auto-fit, minmax(min(100%, 190px), 1fr))`).
- Put `min-inline-size: 0` and `overflow-wrap: anywhere` on grid/flex children containing URLs, emails, long Russian/Estonian/Ukrainian words, or event titles.
- Check vertical alignment beneath multi-column grids: avoid leaving a `.detail-block` capped at `max-inline-size: 810px` when it sits directly under a full-width `.shell` grid unless intentionally narrowed.
- Make sibling cards inside a grid share equal height with `block-size: 100%`, `display: flex; flex-direction: column`, and `margin-block-start: auto` on footer/meta lines.

## Fluid Sizing & Media

- Use `clamp(min, preferred, max)` for display sizes, section padding, and card padding.
- Give images explicit `width`, `height`, `aspect-ratio`, `object-fit: cover`, and responsive `srcset`/`sizes` to prevent CLS.
- Respect `@media (prefers-reduced-motion: reduce)` for transitions and animations.

## Verification

1. Check zero horizontal overflow at `360px`, `768px`, `1080px`, and `1440px`.
2. Run `npm run check && npm run lint && npm run test:bdd && npm run build`.
