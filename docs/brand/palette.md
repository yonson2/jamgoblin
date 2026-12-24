# Jam Goblin palette

* **Date:** 2026-12-24
* **Status:** approved by the owner on 2026-12-24.
* **Scales:** [palette.json](palette.json).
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

- **Jam is the director:** the one main action of a screen, their notes, their point in the game. White text on jam 600.
- **Mint is the goblins** (teal 300, Pec's skin): what they do and what they offer. Only with ink text on it: mint
  on white has a contrast of 1.59.
- **Ink replaces black.** Text and every edge use ink 950, which matches Pec's outline.
- **The wall is rose by day and plum by night.** Panels are cream paper, never pure white.
- **Twine** is wood, lids and string.

## Theme tokens

The tokens of the app are in [style.md](../art/style.md), section 5. `theme.rs` reads them there, and a test checks
their contrast (4.5 or more for all text).

## Open

- Status colours (success, warning, error) are not defined yet. Derive them so that they do not clash
  with mint (goblins) and jam (the director).
