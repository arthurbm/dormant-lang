# Motion

On a slide, motion answers a click. The presenter presses, the audience sees one change, and the slide settles. Everything here follows from that: the presenter sets the pace, so nothing plays on its own, and the audience watches rather than operates, so each change has to be read at a glance.

When an animation skill is installed, load it before writing motion; where its rules go further than this floor, they govern. Translate them as you go: its trigger is a click, and its user is an audience watching.

## Two levels

The level is agreed in the alignment and recorded in `PRESENTATION.md`.

- **Essential**, the default. Reveals by click, and a transition only where something changes state: a value changes, a structure grows, an element takes a new role. It costs little, reads in every Setting, and survives export.
- **Ambitious**, agreed slide by slide. Before building any of it, list the slides where richer motion would pay off, each with what the motion would show and a rough cost (a transition on a class is small; a stepped figure is medium; an invented figure with paths, zoom or travel is large). Build only the ones the presenter picks, and record them. Ambitious motion is often the part an audience remembers, and also the part that costs the most to build and check, so the presenter buys it knowingly.

At the ambitious level, invent figures for the subject. A figure only this subject could have (the structure under discussion growing, the thing being explained moving through its mechanism) is worth more than a stock effect, and the Kit's motion pieces ([KIT.md](KIT.md#motion-pieces)) are starting points for it, not the goal.

## Three rules

They hold at both levels.

1. **Forward and back.** Every click reaches the same state whether the presenter arrived at it forward, backward, or by jumping to it. Make the state a function of the click count: derive a class or a step from `$clicks` and let a CSS transition move between states. Timers and animations started on mount assume the slide was entered from its previous click; a presenter going back during questions breaks them. A transition also retargets from wherever it is, so fast clicking lands on the right state, where a keyframe animation restarts.
2. **A still frame that reads alone.** Every animation settles, and the settled frame carries the whole point. The PDF, a late glance and a screenshot see only that frame: `slidev export` renders each slide at its last click (or each click with `--with-clicks`) and does not wait for animations, so a figure that animates when it mounts must take its final state at once in print mode (`useNav().isPrintMode`). Motion that loops is decoration, kept to covers and section openers, and stopped when its slide is not shown.
3. **Reduced motion respected.** When the viewer asks for reduced motion, every step still happens: movement becomes an opacity change or an instant swap, and nothing loops. Slidev does not do this on its own. The template's `styles/index.css` ends with the rule for Slidev's own motion (slide transitions end at once, a reveal by click fades in place); a Presentation that keeps another theme copies that `@media (prefers-reduced-motion: reduce)` block into its own styles. Each component that moves checks the preference itself, in CSS or with `matchMedia('(prefers-reduced-motion: reduce)')`, as the Kit's motion pieces do. Measure once with `node scripts/measure.mjs --reduced-motion` to see every click as such a viewer does.

## The floor

The minimum craft for motion on a slide. A loaded animation skill adds to it.

- **Purpose first.** Name what the motion shows: where something came from, what changed, how a mechanism works. When no purpose can be named, the slide changes instantly.
- **Cheapest mechanism.** A click reveal; then a class toggled from `$clicks` with a CSS transition; then the Web Animations API for motion that has to be computed, such as a path. Slidev's own `v-motion` and Magic Move are there too. A Presentation adds no animation library.
- **Properties.** Animate `transform` and `opacity`, and `stroke-dashoffset` or `clip-path` to draw. Width, height, margins and positions make the slide reflow, and the measurement catches the slide mid-reflow as overflow.
- **Entrances start close.** From transparent and slightly offset or scaled (`scale(0.95)`), never from nothing or from off the slide.
- **Curves.** A strong ease-out for what enters, `cubic-bezier(0.23, 1, 0.32, 1)`; ease-in-out for what moves across the slide, `cubic-bezier(0.77, 0, 0.175, 1)`; linear only for constant motion, such as a marker at steady speed. Keep them as tokens so every slide moves alike.
- **Duration.** A reveal takes 150–300 ms, so the presenter never waits on it. Motion the audience must follow to understand (a path, a transformation) takes longer, around a second, because the eye has to track it.
- **One change per click.** One thing moves at a time. A group may enter with a light stagger (30–60 ms per item), and nothing blocks the next click.
- **Going back retraces the path.** State held in classes gives this for free.
- **Judge it playing.** Step through forward and back in presenter mode, slow the animations down in the browser's developer tools, and look again on the screen it will be shown on.

## On a call

Screen sharing keeps text sharp by dropping frames, so movement can arrive as a few uneven jumps ([SETTINGS.md](SETTINGS.md#on-a-call) has the evidence and how to watch a test call). Treat it as a warning with a test, not a rule:

- Default to click reveals and still states for anything the argument depends on.
- Keep a movement only after it passes the test: on a real call on the presenting platform, step through the moving slides forward and back, and check that the movement reads and the final frame is sharp. When it fails, replace the movement with its two states and a highlight on what changed.
- Record the result in `PRESENTATION.md`.

## Figures and diagrams

- **What Mermaid can express** (a flowchart, a sequence, a state machine): draw it with `slidev-addon-pele`, which steps a Mermaid diagram on click. Once the addon is installed, its own skill ships with it at `node_modules/slidev-addon-pele/skills/slidev-addon-pele/SKILL.md`; read that for its syntax and options, and let it govern diagrams.
- **Everything else, or a diagram that needs fixed positions, one styled edge, or the exact look of the Visual direction**: draw your own figure, an SVG in a Vue component that takes its step from `$clicks` (frontmatter `clicks: N` on the slide, `<MyFigure :step="$clicks" />`). The template's `components/StepFigure.vue` is a worked example of the pattern ([STRUCTURE.md](STRUCTURE.md#structure-components)). The addon gives little control yet over layout and over the style of single nodes and edges; when a figure needs either, a hand-drawn stepped figure is the better choice, and saying so to the presenter is part of the job.
