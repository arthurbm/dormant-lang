# The Kit

Ready pieces for slide shapes that recur from one Presentation to the next: an agenda, a comparison, a sequence in time, a demo's saved output, a closing slide, a link to take away, a question held back for a guess, code read a few lines at a time, items taking turns in one place. Each lives in this skill's [`kit/`](kit/) folder and enters a Presentation only when one of its slides has that shape, so a Presentation holds only the pieces it uses.

The Kit is an offer, and any slide may ignore it. When a slide's content already has a piece's shape, the piece saves rebuilding it and has already been measured with two Presets and the apple-basic theme. When the content has a shape of its own, write the slide by hand: bending an argument to fit a piece costs more than the piece saves. A Presentation that uses no piece at all is a normal Presentation.

## Taking a piece

1. **Copy its file to the same path in the Presentation.** `kit/` is laid out like a Presentation, so a component goes to `components/` and a layout to `layouts/`: `cp <this skill's folder>/kit/components/Compare.vue components/`. Slidev picks it up by its file name; nothing is imported or registered.
2. **Add the package it needs, if any.** A piece that imports a package names it on a `Needs:` line in its header comment (`Needs: uqr@^0.1.3`). Add it with the workspace's package manager, `pnpm add uqr@^0.1.3`: under pnpm's strict layout a package Slidev itself uses is still out of reach until the Presentation lists it, and the build fails on the import.
3. **Use it on the slide**, as its header shows. The header lists the optional CSS variables. Translate accessible names too, using `aria-name` for Predict, Swap, Terminal, CodeWalk and QrLink and `label` for Outline, Timeline and Zoom.
4. **Measure.** A piece passes the same gate as any slide ([MEASUREMENT.md](MEASUREMENT.md)); it measured clean in the skill's sample, not in this Presentation.

Once copied, the file is the Presentation's own: adapt it to the slide, and delete it when no slide uses it any more. Every piece follows the theme-agnostic contract in [STRUCTURE.md](STRUCTURE.md#working-in-any-theme), so it works in a Presentation that keeps another theme. Its colours come from the text around it and Slidev's primary colour; in a Presentation made from the template, where the Preset's tokens exist, connect a piece's variables to them in `styles/index.css` when its default is not what the Visual direction wants (`--compare-rule: var(--color-rule);`).

## Content pieces

### `Outline`

**File**: `kit/components/Outline.vue`. **Shape**: the agenda, the sections of the Presentation in order, as main text, with the section the slide is in marked.

**Why**: an agenda tells the audience the route before they walk it, and repeating it with the current section marked tells them where they are; organising cues of this kind help people keep the structure of what they hear. _meta-analysis, indirect_

`<Outline />` on a slide early in the first section, under a title that states the route. It reads the sections from the slides' own `section:`, so it never goes stale. The template's section opener already carries a trail of every section with its own marked, so in a Presentation made from the template the Outline is the one full agenda near the start; in a Presentation whose section openers come from another theme, put it on each opener too, where it marks that section. `:mark="false"` marks none.

### `Compare`

**File**: `kit/components/Compare.vue`. **Shape**: two or more options measured on the same criteria, with the one the slide argues for set apart.

**Why**: a comparison is a table. Cards side by side frame each option as a box of equal weight and hide that they are measured on the same rows; a table lines the values up so the eye reads across a criterion and down an option ([HOUSE-RULES.md](HOUSE-RULES.md#slides)). _review + expert, indirect_

Each row is its criterion, then one value per option. `mark` sets one option apart by weight and a bar in the primary colour, never by colour alone. A plain Markdown table serves when no option is argued for.

### `Timeline`

**File**: `kit/components/Timeline.vue`. **Shape**: dated events in order, where the order and the gaps between them are the point (a history, a release sequence, the stages of an incident).

**Why**: a line with a mark per event shows sequence at a glance, where a bulleted list of dates must be read item by item. _expert_

`<Timeline :events="[{ when: '1953', what: 'Luhn chains the keys that share a slot' }, …]" />`. Events take equal shares of the width, so keep to six or fewer and to a short line each; the gaps are not drawn to scale, so a slide whose point is the length of a gap needs a figure drawn to scale instead. Steps with no dates are a numbered list or a diagram.

### `Terminal`

**File**: `kit/components/Terminal.vue`. **Shape**: a command and the output it gave, saved: the backup slide right after a live demo, or the demo itself when it cannot run in the room.

**Why**: live demos fail on the day (no network, a different machine, a slow build), and a presenter with the output saved carries on instead of apologising; the saved output also lets the audience read what scrolled past. _practice_

Paste the real output, one string per line in single quotes, so Markdown cannot strip the leading spaces that align its columns; cut lines from the middle rather than invent any. `recorded` says under the screen when and where it was saved, so the audience knows it is a recording. Colours and font follow Slidev's code variables, which every theme sets. Output wider than the slide is caught by the measurement: cut columns, or split the output across two slides.

### Takeaways (`layout: takeaways`)

**File**: `kit/layouts/takeaways.vue`. **Shape**: the closing slide, the two to four points the audience should keep, left on screen while the questions run.

**Why**: the last slide stays up longer than any other, through the questions, so it earns the Presentation's summary rather than a "Thank you" or "Questions?" that says nothing for those minutes. _expert_

The points are set larger than body text so they read from the back for as long as the slide is up, and every point is on screen when the slide arrives: anyone may look at it at any time, so nothing waits for a click. What follows `::link::` goes beside the points: where to find the slides, the sources, or the presenter.

### `QrLink`

**File**: `kit/components/QrLink.vue`. **Needs**: `uqr`. **Shape**: an address the audience should take away (the slides, a repository, a form), as a QR code with the address written under it.

**Why**: a phone reads a code faster than anyone types an address, and the written address serves whoever cannot scan: a viewer on a call, a reader of the PDF, a seat too far back. _practice_

`<QrLink url="https://example.com/slides" />`. The code is computed while the slides render, by `uqr`, and drawn as one SVG path: nothing is fetched on the day, and it stays sharp at any size. It is the one piece that does not take its colours from the theme: a QR code is read as dark modules on a light ground with a quiet margin, and many readers fail on an inverted code, so it draws its own white tile under black modules, on a dark slide too. A phone reads a code from roughly ten times its width on the screen, so `:size` (200 px on the canvas by default) grows with the room. _expert, indirect_ Point it at an address that will still work in a year. The first time the dev server shows the slide after an install, the page reloads a few times while Vite prepares `uqr`; open the slide once before presenting from the dev server.

### `Predict`

**File**: `kit/components/Predict.vue`. **Shape**: a closed question the audience answers in their heads before the slide does: what a demo will print, which line runs next, what a change costs.

**Why**: an audience that commits to a guess before a demonstration learns more from it than one that only watches, and a wrong guess is remembered with its correction. _experiment_

Keep the answer out of the title and the opening state. Allow a few silent seconds for a guess before the click, and leave a cue in the notes. A prediction works best just before a demo. Two or three predictions fit a Presentation; one on every slide turns it into a quiz.

### `CodeWalk`

**File**: `kit/components/CodeWalk.vue`. **Shape**: code read a few lines at a time, with what the lines in focus do written beside them.

**Why**: highlighting the lines being spoken about tells the eye where to look in a block it cannot read all at once, and the explanation beside them carries the point for whoever missed the sentence, a viewer on a call, or a reader of the PDF. _meta-analysis, indirect_

Leave blank lines around the code fence so Slidev parses it. Give one short explanation per highlight range, in order. The last range and its explanation appear in the PDF.

### `Swap`

**File**: `kit/components/Swap.vue`. **Shape**: items that take turns in one place, one per click.

**Why**: Reserving room for the largest item keeps the rest of the slide still as the audience reads each change. _inference_

Put the takeaway last because a PDF without clicks shows just that item. Choose `Compare` when the audience needs to see the options together.

## Motion pieces

Pieces that move follow the three rules in [MOTION.md](MOTION.md#three-rules) (forward and back, a still frame that reads alone, reduced motion respected) and add no runtime dependency: CSS, the Web Animations API, and what Slidev bundles.

They are ambitious motion ([MOTION.md](MOTION.md#two-levels)): each goes on a slide the presenter picked, and only where its motion shows what the slide argues. Each entry below says what that is; when it shows nothing the slide needs, the slide changes instantly.

Pass `:step="$clicks"` to each moving piece except Backdrop and declare enough `clicks:` on the slide. A piece reads its state from that count so a direct visit and a return reach the same frame.

Each piece also handles the two cases Slidev leaves alone. In print (the PDF export does not wait for an animation) and in the overview it takes its final state at once; under reduced motion every step still happens, with nothing moving across the slide. Check both on the Presentation: `node scripts/measure.mjs --reduced-motion` measures every click as a viewer who asked for reduced motion sees it, and the backup PDF shows each piece's slide as the export left it.

A figure drawn inside a piece is the slide's own SVG, styled by the slide: give each colour a fallback (`stroke: var(--color-text, currentColor)`) so it keeps its strokes under another theme. In the editable PowerPoint export it stays a picture, as every SVG does ([DELIVERY.md](DELIVERY.md)).

### `Draw`

**File**: `kit/components/Draw.vue`. **Shape**: a figure the audience should see built, part by part: a structure, then what grows from it.

**What its motion shows**: the order in which the figure is made. Each click draws its strokes along their length, one after another in the order they are written, so the eye follows the pen; going back withdraws them.

Mark each element with the click it appears at, `data-draw="1"`; an unmarked element is there from the start. Lines and shapes are drawn along their stroke, anything else (text, a group) fades in at its turn. Draw an arrowhead as its own stroke after its line: a `marker-end` shows before the line reaches it.

### `Travel`

**File**: `kit/components/Travel.vue`. **Shape**: something that moves through a figure stop by stop: a lookup walking a table, a packet crossing a network, a value passing through a pipeline.

**What its motion shows**: the route, not only where it ends. At each click the marker follows the next stretch of a path at the pace of something crossing the slide, and stands still at the stop.

Each command of the path after its first `M` is one stretch, so click k stands the marker at the end of the k-th command. Draw the marker around the point (0, 0), in the path's coordinates. The path's own style decides whether the route shows (`stroke: none` keeps it hidden).

### `Connect`

**File**: `kit/components/Connect.vue`. **Shape**: two things already on the slide that are the same thing said twice: a term of a formula and the line of code that computes it, a label and the part of a figure it names.

**What its motion shows**: which two correspond. At each click one more pair is marked and joined: a stroke under the first, a line drawn from it to the second, a stroke under the second, so the eye travels from one to the other; going back withdraws the link the same way.

Each link names its two ends by CSS selector, found on the same slide: a code block's line k is `.line:nth-of-type(k)`, and a term inside a formula is marked in the math with `\htmlClass{name}{…}`, which KaTeX draws only when the Presentation trusts that command, as the template's `setup/katex.ts` does (copy that file into a Presentation not made from the template, and restart the dev server). The optional third and fourth entries pick the side of each end the line meets (`top`, `right`, `bottom`, `left`; by default the sides that face each other). Pick them so no line crosses text: from terms above code, leave each term at the bottom and meet each line at its right end, and order the terms left to right as their lines run top to bottom, so the lines never cross one another. The piece goes anywhere on the slide, draws over it and takes no room. Its ends are measured on the slide as shown, in the canvas's pixels, so the links hold at any window size, in the presenter and its preview, and in the PDF, and they follow their elements when the layout changes between clicks.

### `Flip`

**File**: `kit/components/Flip.vue`. **Shape**: an element that takes a new place or size at a click and stays the same element: a general formula stepping aside for one instance of it, a term leaving a sentence to head a table.

**What its motion shows**: that what is now there is the same thing as before. It moves and grows or shrinks from its old place to its new one, so the audience follows it instead of reading a new slide.

Use `data-flip` on an HTML box that hugs its contents, wrapping an SVG if needed. The browser needs that box to convert the move from screen pixels to slide pixels. The layout holds at step 1 unless `:last` names a later step, so other clicks can follow it. Keep the outer height fixed so content below stays put. A change of content rather than place, one formula rewritten into another, is Slidev's Magic Move for code, or two states and a click for math.

### `Zoom`

**File**: `kit/components/Zoom.vue`. **Shape**: a figure too large or too dense to read at once: the overview first, then the region that carries the point, then across to the region it is compared with.

**What its motion shows**: where a detail sits in the whole, and the way from one detail to the next. The view moves rather than cuts, so the audience keeps its bearings.

Write the figure's elements inside the piece in the coordinates of a `width` by `height` canvas; the piece draws the SVG around them. Step 0 shows the whole figure, step k fills the view with region k, `[x, y, width, height]`. The last step is what the PDF and a late glance see, so when the point is the comparison, end on a region that holds both parts, or on the whole figure again (`[0, 0, width, height]`). A text the view would cut is hidden while the view is there, so draw each region to hold whole the labels that matter in it. Text that reads in the whole figure reads closer in: set it at the floors there.

### `NumberRoll`

**File**: `kit/components/NumberRoll.vue`. **Shape**: a value that changes between clicks and whose change is the point: a cost climbing as a table fills, a count falling as a method improves.

**What its motion shows**: the size and direction of the change. The number counts from its old value to its new one, so a jump from 4 to 10 reads as larger than one from 2 to 4.

`<NumberRoll :step="$clicks" :values="[2, 4, 10]" />`, inside a sentence or set large on its own. The value is plain text in the slide's font, with figures of equal width and room kept for the widest value, so nothing beside it shifts while it counts; it stays text in every export. Two numbers on the same click (a load factor and the probes it costs) count together, as one change. A single number with no change to show is Slidev's `fact` layout.

### `Backdrop`

**File**: `kit/components/Backdrop.vue`. **Shape**: the cover and the section openers, and nothing else.

**What its motion shows**: nothing to read. It is the one decorative piece: faint lines, laid out from a seed, drifting slowly behind the title while the opening slides are up, which is when the room is still settling. On a slide that makes a point, motion that means nothing competes with the point.

`<Backdrop />` anywhere on the slide; it sits behind everything, over the whole slide. `:seed` changes the layout of the lines, the same every time it renders, so give each section opener its own. It runs only while its slide is shown, and rests in print and under reduced motion. Its lines take Slidev's primary colour at low opacity; the measurement takes the slide's background, not the lines, as what text sits on, so look at the title over it on the screen it will be shown on, and lower `--backdrop-opacity` when it competes.

## What Slidev already provides

The Kit adds nothing Slidev already does. Before reaching for a piece, or writing one, check this list; Slidev's bundled reference (`node_modules/@slidev/cli/skills/slidev/`) has the syntax.

- **Reveals**: `v-click`, `v-after`, `v-clicks` (a list one item per click), `v-click-hide`, and `<v-switch>` (one slot per click range, in one place; `Swap` when the items differ in size).
- **Emphasis**: `v-mark`, a hand-drawn underline, circle or highlight on a click.
- **Code**: line highlighting by click (```` ```py {1|2|3-4} ````), Shiki Magic Move between versions of a snippet, and Monaco with `{monaco-run}` for code run on the slide. `Terminal` is for output saved from elsewhere, not for code run live.
- **Movement**: `v-motion` for an element animated between positions written as offsets, and slide transitions. `Flip` is for a place the slide's layout decides.
- **Layouts**: `quote` for a quotation, `fact` for a single number, `two-cols` for a side-by-side, `image-left` and `image-right`.
- **Contents**: `<Toc>` lists the slides' titles; with assertion titles that is every sentence of the Presentation, which is why `Outline` lists sections instead.
- **Others**: `<Arrow>` (between two fixed points; `Connect` when the ends are elements, wherever the layout puts them), `<Transform>`, `<SlideCurrentNo>` and `<SlidesTotal>`. `<AutoFitText>` shrinks text to fit, which moves the overflow below the font floor; split the slide instead.

## Writing a new piece

A piece written for one Presentation can join the Kit once a second Presentation needs the same shape. It follows the contract in [STRUCTURE.md](STRUCTURE.md#working-in-any-theme), with these additions.

- **Class names of its own**, prefixed by the piece (`agenda__item`, `compare__value`). Slidev runs UnoCSS, which turns a class that is also a utility name into a style: a piece with a `class="outline"` draws a black frame around itself.
- **No import from the template or another piece.** It is copied alone; repeat the few lines it needs (the Outline repeats the section-reading lines of the template's `SectionTrail`).
- **A header comment** that says the shape it is for, shows it in use, lists its props and its optional CSS variables, and names any package it imports on a `Needs:` line.
- **A `Motion:` line** in that header, when it moves, saying what its motion shows. The Kit's own checks read it to put the piece through the motion checks (forward and back, reduced motion, print), and the piece goes under Motion pieces above.
