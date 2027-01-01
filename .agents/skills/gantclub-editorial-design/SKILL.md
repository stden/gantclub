---
name: gantclub-editorial-design
description: >-
  Use this skill when designing, redesigning, or reviewing UI pages, cards, hero
  sections, or visual components for gantclub.ee to match GANT Club's editorial
  warm-paper design system, typography, color tokens, and craft standards.
---

# GANT Club Editorial Design System

Apply this visual system whenever creating or modifying pages and components in
`src/` or `server/public/`.

## Core Visual Tokens

Use the CSS custom properties defined in `src/routes/site.css` instead of
hardcoding new colors:

- Warm paper canvas: `--paper: #f8f7f2`
- Card/elevated surface: `--surface: #efeee8`
- Primary ink: `--ink: #181c24`
- Secondary/muted copy: `--muted: #555968`
- Brand accent: `--blue: #2247e7` (`--blue-hover: #1735c5`)
- Highlight/focus on dark: `--yellow: #f7ec9e`
- Hairline border: `--line: #deddd5`
- Editorial dark hero backdrop: `--navy-deep: #071122`

## Typography

- Display headings (`h1`, `h2`, `h3`): `var(--display)` (`Manrope`, weight `800`), tight tracking (`-0.02em` to `-0.04em`).
- Hero & literary accents: `var(--serif)` (`Playfair Display`, weight `600` upright / `500` italic).
- Body copy & UI controls: `Golos Text` (`400` / `600`).
- Metrics, prices, dates, and counters: always enable `font-variant-numeric: tabular-nums`.

## Signature Shapes & Hierarchy

- Primary content cards use the asymmetric corner radius `border-radius: 10px 10px 26px 10px` (or `32px` on `.detail-block`) with `1px solid var(--line)`.
- Dark hero stage uses warm cream ticket cards (`#fcf6ea`), gold CTA accents, and crisp contrast scrims; light editorial sections alternate `--paper` and `--surface` with hairline dividers (`--line`).
- Prefer calm, spacious editorial hierarchy over cluttered dashboards: one clear focal heading, restrained color accents, no generic purple gradients, no glassmorphism overkill, and no nested cards inside cards.

## Verification

1. Confirm all new styles reuse `var(--...)` tokens from `src/routes/site.css`.
2. Confirm headings use `Manrope` / `Playfair Display` and numbers use `tabular-nums`.
3. Run `npm run check && npm run lint && npm run build`.
