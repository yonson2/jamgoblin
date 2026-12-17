# Jam Goblin palette

* **Date:** 2026-12-17
* **Status:** draft, for owner review.
* **Tokens:** [palette.json](palette.json) (scales, light and dark theme tokens, contrast results).
* **Generator:** OKLCH scales from colours sampled in the Pec art (round-b A-pose, round-d sheet, jar).

## Source colours

| Name | Hex | From |
|---|---|---|
| Teal (Pec skin) | `#55e4ba` | Skin, lit side |
| Jam | `#cb045b` | Jam in the jar and on the ear (the glow highlights are `#f7057b`) |
| Cream | `#efcfb2` | Apron canvas |
| Ink | `#251015` | The 2D outline, a dark plum-brown, not black |
| Twine | `#e9a25a` | Jar twine and bow |

Each colour has an 11-step scale (50 to 950) in `palette.json`. The source colour keeps its own step
(teal 300, cream 200, ink 950).

## Rules

- **Teal is the identity, not a text colour.** Brand teal on white has a contrast of 1.59. On light
  backgrounds, use teal 700 (`#006b53`) for buttons, links and the primary colour. On dark backgrounds,
  brand teal itself works (11:1 on teal 950).
- **Jam is the accent.** Use it for the one thing that matters on a screen: the main call to action, a
  focus ring, a live run. Not for large areas.
- **Ink replaces black.** Text and outlines use ink 950, which matches Pec's outline.
- **Cream is the light ground.** Light theme background is cream 50; panels are white.
- **Dark theme is the same idea at night:** a deep teal ground (teal 950), cream text, brand teal as primary.

## Theme tokens

| Token | Light | Dark |
|---|---|---|
| bg | cream 50 `#fef5ed` | teal 950 `#011e15` |
| surface | `#ffffff` | teal 900 `#013427` |
| surface-2 | cream 100 `#f6ebe0` | teal 800 `#004f3c` |
| border | cream 200 `#efcfb2` | teal 700 `#006b53` |
| text | ink 950 `#251015` | cream 50 `#fef5ed` |
| text-muted | ink 700 `#6d5358` | cream 300 `#ddbea1` |
| primary | teal 700 `#006b53` | teal 300 `#55e4ba` |
| on-primary | `#ffffff` | teal 950 `#011e15` |
| primary-soft | teal 100 `#cef8e8` | teal 800 `#004f3c` |
| accent | jam 600 `#d21560` | jam 400 `#ff799a` |
| on-accent | `#ffffff` | ink 950 `#251015` |
| highlight | twine 300 `#fbb36b` | twine 300 `#fbb36b` |
| focus | jam 500 `#f6447d` | jam 300 `#fea8b9` |

## Contrast (WCAG 2)

All 20 checks pass. Text on background: 16.8:1 light, 16.3:1 dark. Muted text: at least 6.4:1. Buttons
(on-primary, on-accent): at least 5.2:1. Accent as text on background: 4.85:1 light, 7.1:1 dark. Focus
ring: at least 3.2:1. Full numbers are in `palette.json`.

## Open

- Owner review of the theme in the real GPUI app (M1 screens).
- Status colours (success, warning, error) are not defined yet. Derive them so that they do not clash
  with teal (success) and jam (error).
