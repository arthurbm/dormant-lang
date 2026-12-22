# Visual direction

The look of one Presentation: its palette, its fonts, and one visual idea tied to its subject. It is agreed by looking, because a look described in words is approved in the presenter's imagination and rejected on the first real slide, after every slide has been written in it.

## Agreeing it

1. **Start from what the presenter already has.** A palette, a brand, a course's colours or an earlier Presentation they liked wins over any Preset: it is theirs, and the audience may already know it. Ask once in a line; when they have one, skip to step 3 with it.
2. **Otherwise, offer two or three directions, one line each**: the background, the accent and its role, the fonts, and the element tied to the subject. Let the Setting pick the background ([SETTINGS.md](SETTINGS.md)): light for a lit room, a call or a Presentation read alone; dark only for a room with the lights down. A Preset below can be the starting point of a direction, never the whole of it.
3. **Show the chosen direction as three real slides**: the cover, a content slide and a figure, taken from the approved outline, written in the Presentation itself, measured clean, and shown to the presenter as screenshots at their final click ([MEASUREMENT.md](MEASUREMENT.md#running-it)). Three shapes, because a look that works on a title can fail on a table or a diagram, and those are what most slides are made of.
4. **Record it** under Visual direction in `PRESENTATION.md`: the palette and fonts by role, the Preset it starts from, the element tied to the subject.

_Done when_ the presenter has approved the three slides as they render, and `PRESENTATION.md` records the direction. Until then no other slide is written: a change of direction after that is rework on every slide.

## The element tied to the subject

Every direction carries one visual element that belongs to its subject: a motif in the figures, a shape the cover repeats, a colour taken from the material, a recurring mark. A Presentation started from a Preset needs it most, because otherwise it looks like every other Presentation started from the same Preset. One element, used consistently, is enough; it appears on the cover and in the figures, where the audience looks longest. At the ambitious animation level it can be a figure invented for the subject ([MOTION.md](MOTION.md)).

## What every direction keeps

These come from the house rules, which hold the reasons; here is what each means when choosing a look.

- **Each colour keeps one role, and each slide one emphasis** ([HOUSE-RULES.md](HOUSE-RULES.md#slides)). Decide in the direction what the accent marks (the answer, the key, the danger) and keep it to that, so the audience learns it once. The tokens give each colour its role by name, which keeps it fixed.
- **The generic kit stays out** (same rule). A direction that needs cards, pills, uppercase labels or grey panels to look designed has no idea yet; find it in the subject instead.
- **Slide shapes vary** (same rule). The three slides prove the look holds across shapes; the rest of the Presentation keeps that variety, with statements, quotations, full-bleed images and pauses between the content slides.

## Presets

A **Preset** is a token file: the palette, the fonts and the stroke of figures, over the template's structure, which stays the same. Each one states the Setting it suits in its header. None uses a cream background, a contrast serif or a terracotta accent: that pairing has become the default look of generated slides, and reads as machine-made.

| Preset | File | Suits | The look |
|---|---|---|---|
| **Bare** | `template/styles/tokens.css` | in a room with the lights on, on a call, read alone | Black on white, one plain blue, the system's fonts. Chooses nothing: the base to build an own palette on. |
| **Dark stage** | [`presets/dark-stage.css`](presets/dark-stage.css) | in a room with the lights down | Near-black, warm white text, one amber accent, Geist. Lets full-bleed photographs and figures carry the room. |
| **Swiss** | [`presets/swiss.css`](presets/swiss.css) | in a room with the lights on, on a call, read alone | Pure white, black, one signal red, heavy grotesque titles set tight, aligned left with space. |
| **Drafting board** | [`presets/drafting-board.css`](presets/drafting-board.css) | in a room with the lights on, on a call, read alone | Cool white under a faint grid, navy ink, one orange accent, condensed technical titles, thin strokes. |
| **Whiteboard** | [`presets/whiteboard.css`](presets/whiteboard.css) | in a room with the lights on, on a call, read alone | White, marker black and blue, figures in an irregular marker stroke, text in a sans made for legibility. |

**Applying one.** Copy its file over the Presentation's `styles/tokens.css`, then install each font package its `@import` lines name (`pnpm add @fontsource-variable/geist …`). Nothing else changes: slides, layouts and components read the tokens. The bare Preset is the template's own `styles/tokens.css`.

**The tokens.** Colour, font and figure stroke are named only in `styles/tokens.css`, by role: `--color-background` and `--background-pattern` for the slide; `--color-text`, `--color-text-muted` (the footer, captions, sources) and `--color-accent` (the one emphasis) for text; `--color-rule` for thin rules; `--color-code-*` for code, which the code theme reads; `--font-text`, `--font-title`, `--font-code` with `--font-text-weight`, `--font-title-weight` and `--font-title-tracking`; and `--figure-stroke-width` and `--figure-stroke-filter` for figures drawn on a slide. Building an own direction means changing these values, and keeping every text colour at 4.5:1 or more against the background it sits on, the threshold the measurement holds it to.

**Fonts on the day.** A web font loaded from a provider needs a connection while the slides run, and without one the text falls back and reflows past the measurement ([TRAPS.md](TRAPS.md)). The bare Preset uses the system's fonts and loads nothing. Every other Preset imports its fonts from packages installed with the Presentation, so they are bundled into the build and load offline. For additional fonts, keep `provider: none` under `fonts:` as in the template. A family named there can otherwise trigger a network request even when its files are bundled.
