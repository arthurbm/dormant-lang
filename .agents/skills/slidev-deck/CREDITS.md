# Credits

`slidev-deck` copies no third-party text. The motion floor in [`MOTION.md`](MOTION.md) was distilled from the two skills below and rewritten for slides, where motion answers the presenter's click and an audience watches; their ideas are credited here with their licences. Where both skills go further than the floor, `MOTION.md` tells the agent to load an installed animation or design skill and follow it.

## Sources of the motion floor

- **`animate`**, by [Emil Kowalski](https://emilkowal.ski), in [`emilkowalski/skills`](https://github.com/emilkowalski/skills/tree/8191efe18fc813cc77854c0b7dc10960d18130fa/skills/animate) as of commit `8191efe`. [MIT License](https://github.com/emilkowalski/skills/blob/8191efe18fc813cc77854c0b7dc10960d18130fa/LICENSE), Copyright (c) 2026 Emil Kowalski. From it: deciding whether something moves and naming its purpose before choosing how; the cheapest mechanism that works; animating `transform` and `opacity`; entrances that start close to their final state; a strong ease-out to enter and ease-in-out to move, with its two curves; transitions over keyframes so motion can be interrupted and reversed; reduced motion as gentler motion rather than none; judging motion by watching it slowed down.
- **`frontend-design`**, by Anthropic, in [`anthropics/skills`](https://github.com/anthropics/skills/tree/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/frontend-design) as of commit `c82f95b`. [Apache License 2.0](https://github.com/anthropics/skills/blob/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/frontend-design/LICENSE.txt). From it: motion that answers a person's action and shows what changed, and one deliberate moment over scattered effects; grounding the distinctive part of a design in its subject, which `MOTION.md` turns into figures invented for the subject.

What changed: the trigger is a click, never a hover, a page load or a timer; every state must be reachable going back; each animation must end on a frame that reads alone in a PDF; durations are set for an audience following a mechanism, not for an interface someone operates; and screen sharing on calls is treated as a warning with a test to run.

## The template's scale

- **`@slidev/theme-apple-basic`**, Slidev's official theme, version 0.25.1, in [`slidevjs/themes`](https://github.com/slidevjs/themes/tree/6bb2889af4c66c1fbab4c1beb2e8d962a3b55648/packages/theme-apple-basic) as of commit `6bb2889`. MIT License, Copyright (c) 2021 Slidev.js Team. From it: the slide padding, the steps between heading sizes, and the margins between blocks in `template/styles/index.css`, raised to the font floor. Its three leaks (third-level headings in faded uppercase, heavy table padding, the paragraph pulled up under the title) were left out.

## Fonts the Presets install

The Presets import fonts from [Fontsource](https://fontsource.org) packages, installed into a Presentation when it takes that Preset; no font file is copied into this repository. Every family below is under the [SIL Open Font License 1.1](https://openfontlicense.org).

- **Dark stage**: Geist and Geist Mono, by Vercel.
- **Swiss**: Inter and Inter Tight, by Rasmus Andersson; JetBrains Mono, by JetBrains.
- **Drafting board**: IBM Plex Sans, IBM Plex Sans Condensed and IBM Plex Mono, by IBM.
- **Whiteboard**: Atkinson Hyperlegible Next and Atkinson Hyperlegible Mono, by the Braille Institute of America.

## Packages the Kit installs

- **`uqr`**, by Anthony Fu, in [`unjs/uqr`](https://github.com/unjs/uqr), MIT License. `QrLink` imports it to compute its QR code, and the Presentation installs it when it takes that piece ([KIT.md](KIT.md#qrlink)); no code of it is copied into this repository.

## Pointed to, not copied

- **Slidev's own reference**, the skill bundled with `@slidev/cli` at `node_modules/@slidev/cli/skills/slidev/` ([`slidevjs/slidev`](https://github.com/slidevjs/slidev), MIT License). The skill sends the agent there for Slidev's syntax, commands and flags, so they match the installed version. The rewrite in the template's `vercel.json` follows Slidev's hosting guide.
- **`slidev-addon-pele`**, by Arthur Brito Medeiros ([`arthurbm/slidev-addon-pele`](https://github.com/arthurbm/slidev-addon-pele), MIT License). The skill sends diagrams that Mermaid can express to the addon and its own skill, which ships with the addon.

The evidence behind the warnings on calls and on Presentations read alone is in this repository's research note, [`docs/research/slides-on-calls-and-read-alone.md`](https://github.com/arthurbm/skills/blob/main/docs/research/slides-on-calls-and-read-alone.md), with its sources.
