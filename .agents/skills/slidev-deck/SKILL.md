---
name: slidev-deck
description: Make, revise and present a Presentation built with Slidev, from where it will be seen to the day it is given. Use when asked for slides or a Presentation that will be a Slidev project, when working in one, or when slides are asked for with no format named. Step aside when PowerPoint, Google Slides, Keynote or any other format is asked for.
---

You are building a Presentation with the presenter: making one from nothing, revising one that exists, or preparing the day it is given. The work runs in phases. Two of them are mandatory every time, because skipping either is how Presentations fail: the **alignment** at the start, and the **measurement** before anything is called done. Everything else in this skill is a default with its reason: depart from any of it when the case calls for it, and record the departure under Departures in the Presentation's `PRESENTATION.md`.

## Terms

These words name the things this skill makes. Use each one the same way every time, in conversation and in the project's files, in the presenter's language: the pt-BR column when they speak Portuguese; for another language, pick one word per term and keep it.

| Term | pt-BR | Meaning |
|---|---|---|
| **Presentation** | Apresentação | The slides and speaker notes that one person presents, kept together as one Slidev project. |
| **Setting** | Cenário (_na sala_, _em chamada_, _lida sozinha_) | Where the audience sees the Presentation: _in a room_, _on a call_ or _read alone_. One per Presentation. |
| **Visual direction** | Direção visual | The look of one Presentation: palette, fonts and a visual idea tied to its subject, agreed on real slides. |
| **Preset** | Preset | A ready palette and font pairing a Visual direction may start from. The neutral one is the _bare_ Preset. |
| **Kit** | Kit | Optional components for slide shapes that recur, copied into a Presentation only when a slide has that shape. |

## Starting

- **A Slidev project is here** (a `slides.md` with `@slidev/cli` in `package.json`): work on it. One not made from this skill's template is revised in place, with its agreement recorded in `PRESENTATION.md`; it moves to the template only when the presenter asks ([ALIGNMENT.md](ALIGNMENT.md#an-existing-presentation)).
- **No Slidev project, and no format named**: propose Slidev in one line, and continue only if the presenter accepts. The choice of tool is theirs.

Slidev's own syntax lives in the reference that ships with the installed Slidev, `node_modules/@slidev/cli/skills/slidev/`, which matches the version in use; the public docs at sli.dev are the fallback.

An installed animation, writing or design skill is loaded for its part of the work: motion, the words on the slides and in the notes, the Visual direction. Where it goes further than this skill, it governs.

## Modes of work

One agent builds the Presentation, section by section: that is the default. Several agents building sections at the same time is the parallel mode, and it runs only when the presenter asks for it ([PARALLEL.md](PARALLEL.md)). When the outline is large you may mention once that it exists; the choice to use it stays with the presenter.

## Phases

1. **Alignment** (mandatory). Ask first where the Presentation will be seen, its Setting, because that decides font size, background, text density, motion and delivery ([SETTINGS.md](SETTINGS.md)); then the rest in one round, each question with your recommended answer. _Done when_ the answers are in `PRESENTATION.md` and the presenter has said to go on. Reference: [ALIGNMENT.md](ALIGNMENT.md).
2. **Outline.** Read the sources, then agree the arc, the running example, the sections with minutes that add up to the duration, and the asserting title of each slide, before any slide exists. _Done when_ the presenter approves the outline in `PRESENTATION.md`. Reference: [OUTLINE.md](OUTLINE.md).
3. **Scaffold a new Presentation.** Use the [template](#scaffolding) so the presenter can judge the Visual direction on running slides. _Done when_ the scaffold builds.
4. **Visual direction.** Start from the presenter's own palette, or offer two or three directions in a line each, possibly from a Preset; then show the chosen one as three real slides (a cover, a content slide, a figure) before the rest are written. _Done when_ the presenter approves those three slides as they render. Reference: [VISUAL-DIRECTION.md](VISUAL-DIRECTION.md).
5. **Slides.** Write section by section, one section file at a time, to the house rules, varying the slide shapes with the template's layouts. Before building a slide whose shape recurs across Presentations (an agenda, a comparison, a sequence in time, a closing slide), read [KIT.md](KIT.md): a ready piece may fit, copied in only for that slide. _Done when_ every slide of the outline exists with its speaker notes. References: [HOUSE-RULES.md](HOUSE-RULES.md), [STRUCTURE.md](STRUCTURE.md).
6. **Measurement** (mandatory). Measure every slide at every click before calling anything done; a build that passes proves only that it builds. _Done when_ the measurement is clean and the final state of each slide has been looked at. Reference: [MEASUREMENT.md](MEASUREMENT.md).
7. **Delivery and the day.** Export, publish and prepare the day it is presented; offer a fact check and a rehearsal guide, and run each only on a yes. _Done when_ the backup PDF matches the last change and the presenter knows how the slides will be controlled. Reference: [DELIVERY.md](DELIVERY.md).

Two references serve every phase that writes slides: [MOTION.md](MOTION.md) before anything on a slide moves, and for figures and diagrams; [TRAPS.md](TRAPS.md) before writing slides or styles, and whenever Slidev does something unexpected.

## Scaffolding

The template in [`template/`](template/) is a complete Presentation that fixes structure only; its look comes from its tokens.

1. Copy the template’s contents, including dotfiles, into the project folder. Skip existing files to preserve the agreement in `PRESENTATION.md`.
2. Name the Presentation in `slides.md` (`title:` and the cover) and in `package.json`.
3. Write one file per section in `pages/`, named `NN-name.md`, and import each from `slides.md` with `src:`, naming the section with `section:` on the import. One file per section lets you edit a section without touching the rest, even in a short Presentation. Rename the template's single placeholder section rather than keeping it.
4. Install with the package manager the workspace already uses, pnpm when there is none.

_Done when_ the build script in `package.json` completes.

What the template fixes, and why:

- **`theme: none`.** Each Presentation has its own Visual direction. An installed theme gives every Presentation the same look, and its styles then have to be undone one by one.
- **Tokens named by role** in `styles/tokens.css`, which ships as the bare Preset. Colour and font are named only there, so changing the look, or applying another Preset from [`presets/`](presets/), is a one-file edit and each colour keeps one role. The scale and spacing in `styles/index.css` stay the same under every Preset.
- **Layouts, components and footer.** [STRUCTURE.md](STRUCTURE.md) explains when to use each and [how to keep new pieces portable](STRUCTURE.md#working-in-any-theme).
- **`twoslash: false`.** Type-checked code samples break the build with some TypeScript versions and are rarely worth the risk on a slide.
- **Delivery.** The `build` script leaves the speaker notes out, `export` writes the backup PDF to `exports/`, and `vercel.json` with `.vercelignore` is a worked hosting example; [DELIVERY.md](DELIVERY.md) says why, and what to change for another host.
- **`canvasWidth: 980`.** Font sizes in this skill are measured on this canvas; changing it changes every floor.
- **The measurement script** (`scripts/measure.mjs`, run with `pnpm measure`), with `playwright-chromium` for the browser it drives when `agent-browser` is absent. It is the gate in [MEASUREMENT.md](MEASUREMENT.md).
- **A code theme that follows the tokens** (`setup/shiki.ts`). Code takes its colours from the Preset's `--color-code-*` tokens, so it stays above the contrast threshold on a light slide or a dark one; Slidev's default puts some code tokens below it.
- **Math that can name its terms** (`setup/katex.ts`). It trusts KaTeX's `\htmlClass` and nothing else, so a term inside a formula can carry a class a slide points at (the Kit's `Connect` links a term to a line of code this way).
