# Measurement

The gate before anything is called done. A build that passes proves only that the Presentation builds: slides overflow, collide with the footer, cut code and fade on a projector while the build stays green. The measurement finds those defects by script, so the presenter does not find them on stage.

## Done

A Presentation, or a section of one, is **done** when both hold:

1. **The measurement is clean**: `pnpm measure` exits 0, every slide at every click.
2. **The final state of each slide has been looked at**: a screenshot of each slide at its last click, opened and judged, not just saved.

Both, in that order. The script checks geometry, sizes and colours; it cannot tell a slide that reads well from one that merely passes, and some things it does not measure at all (see [What it leaves to the look](#what-it-leaves-to-the-look)). The look comes after a clean run so it is spent on judgement, not on defects a script would have caught.

## Running it

From the Presentation's folder:

```sh
pnpm measure                         # measure only
pnpm measure --shots review/shots    # also one screenshot per slide, at its final click
```

The script (`scripts/measure.mjs`, from the template; its header lists every option) starts Slidev's dev server, opens each slide fresh at each click, waits for the slide to load and for fonts, images and transitions to settle, measures, and stops the server. It prints one line per finding and exits 0 when clean, 1 when it found something, 2 when it could not measure. `--json` gives the same report as JSON.

- **Browser.** It drives `agent-browser` when that is installed, and otherwise the Playwright browser that `slidev export` already needs (`playwright-chromium`, in the template's dev dependencies). Both run the same in-page checks and give the same findings; `--driver` picks one.
- **pnpm 11** blocks Playwright's install script, then refuses every `pnpm run`, until it is allowed. The template's `pnpm-workspace.yaml` allows it; a Presentation inside a larger pnpm workspace needs the same `allowBuilds` entry in that workspace's file.
- **A Presentation not made from the template** is measured the same way: copy `scripts/` from the template into it, and add `playwright-chromium` as a dev dependency when `agent-browser` is absent.
- **Screenshots are off** unless `--shots` names a folder. Put them under `review/`, which the upload leaves out ([DELIVERY.md](DELIVERY.md)).
- **Reduced motion.** `--reduced-motion` opens every slide as a viewer who asked for reduced motion sees it, and the report says whether the page saw the request. Run it once on a Presentation with anything that moves: every click must still measure clean ([MOTION.md](MOTION.md#three-rules)).

## What it reports

One finding per check, per slide and click, listing the elements that fail it.

| Check | Reported when |
|---|---|
| `overflow` | Text or a painted box runs past the edge of the slide, or text is cut off by a container that clips it. |
| `footer-collision` | Slide content reaches into the footer. Not reported on a state that also overflows: the overflow is the cause to fix. |
| `cut-code` | A line of code is cut by its block or runs past the side of the slide. |
| `contrast` | Text against what is painted behind it, with opacity and translucent backgrounds composed, falls below the threshold. |
| `font-floor` | Text is smaller than its floor, in px on the canvas, after any scaling inside the slide. |

**Main text or label.** Text defaults to `floor`, including prose in plain HTML. Code, the footer, captions, `<small>`, sub- and superscripts, and SVG text are labels, held to `labelFloor`. Mark an element `data-measure="label"` when it is a label by role though it sits in a list (a progress trail, say). Math is measured at the size of the whole formula, not of its smaller scripts.

**Fixing a finding.** Overflow and text under the floor mean the slide holds too much: split it in two rather than shrink the text, because shrinking only moves the defect to the back row.

## Floors and thresholds

Set per Presentation, under `measure:` in the headmatter of `slides.md`. Each key left out keeps its default.

```yaml
measure:
  floor: 24          # main text, px on the 980 px canvas
  labelFloor: 18     # code and labels
  contrast: 4.5      # minimum ratio for all text
  # contrastLarge overrides contrast for text at least 24 px or 18.66 px bold.
  footer: .slide-footer   # the footer element; false when there is none
```

Both floors are in px at a reference width of 980 px. The script scales them with `canvasWidth` so the text takes the same share of the image. The defaults are the floors for a room nobody has measured. Set `floor` and `labelFloor` to the font floor agreed in `PRESENTATION.md`, which comes from the Setting ([SETTINGS.md](SETTINGS.md#font-floor)). A floor below the Setting's default carries its reason in that same field, because it is a risk taken for the back row, and the presenter should be the one taking it.

The template's footer carries the class `.slide-footer`. A Presentation with another footer names its selector here, so the collision check finds it.

## Known false positives

A naive measurement reports these although the slide is fine. The script leaves them out:

- **Copies kept for screen readers**, such as the MathML copy KaTeX puts beside rendered math: clipped to one pixel on purpose, so their text is not on the slide.
- **Elements hidden until a click**, often waiting translated out of their place or out of a clipping box: anything below 5 % opacity is out of every check.
- **Text dimmed on purpose**: code lines outside the highlighted range, math terms outside the highlighted one, and steps Slidev shows faded before their click. They are out of the contrast check only.

When a new kind of false positive turns up, fix it in `scripts/measure-page.mjs` and add it to this list with its reason, rather than leaving a finding everyone learns to ignore.

## What it leaves to the look

- The dark variant of a theme that follows the system. Both browsers request light mode, so judge that variant on the presenting device.
- Contrast of text over an image or a gradient: there is no single background colour to measure.
- Text drawn by CSS pseudo-elements, and whether text fits inside an SVG shape.
- Text overlapping other text, and anything about whether the slide reads well.

Check these on the screenshots.

## The queue for the presenter

By default the agent checks its own work: at the end of each section it measures until clean, takes the screenshots, looks at each one itself, and fixes what it finds. Then it hands the presenter a **short queue**: only the slides that need the presenter's eye, each with one line on what to judge. A queue holds judgement calls, such as a figure whose legibility is borderline, a dense slide kept dense on purpose, a lowered floor, text over an image, or a choice between two fixes. A section with nothing to judge gets an empty queue, said in one line.

The reason: the presenter is busy while the agent works, and asking them to look at everything means they look at nothing closely. The Visual direction is the exception: the presenter approves it on real slides, whatever the queue holds.

## Inherited files

Files brought in from another Presentation, whether section files, components or styles, pass the same measurement and the same rules as new ones before the Presentation is done. A file that measured clean in its old Presentation was measured under that one's tokens, footer and floor; here it is unmeasured. Copied files are also how an old look enters a new Presentation unexamined, and how a Presentation gets declared done on the strength of a build.
