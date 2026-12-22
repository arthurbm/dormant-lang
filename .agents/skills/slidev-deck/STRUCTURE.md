# Layouts and structure components

What the template gives every Presentation for the shape of its slides: four layouts in `layouts/`, the footer, and three components in `components/`. Each one works under any theme, by the contract at the end of this file, so a Presentation that keeps another theme can copy them in too. Pieces for shapes that only some Presentations have (an agenda, a comparison, a closing slide) are in the Kit, copied in when a slide needs one ([KIT.md](KIT.md)).

## Layouts

A slide takes a layout with `layout:` in its frontmatter. A slide with none is a content slide: an asserting title and what proves it.

| Layout | Use it for | What goes on the slide |
|---|---|---|
| `cover` | The first slide, and nothing else. | `# The Presentation's title`, then a line or two (presenter, occasion, date). No footer. |
| `section` | The first slide of each section file. | Nothing, or one line that frames the section. The number and the name come from the section's `section:` in `slides.md`; the trail of every section, with this one marked, sits at the bottom. No footer. |
| `statement` | One sentence the audience should stop on: the thesis, a turn in the argument, the line to remember. | `# The sentence`, and at most one quieter line under it. |
| `figure` | An image or figure that is the whole point of the slide: a photograph, a diagram, a result. | With `image:` (and `alt:`), the image fills the slide edge to edge and the text written on the slide is its caption; `fit: contain` shows the whole image instead of filling. Without `image:`, what is written on the slide is the figure, and `caption:` gives the caption. |

**Keep the shapes varied.** A Presentation made only of content slides flattens its own arc: every slide looks equally important, and the eye stops noticing change ([HOUSE-RULES.md](HOUSE-RULES.md#slides)). Open each section with `section`, give the thesis and each turn a `statement`, let the figures that carry the argument take a whole slide, and between them use Slidev's own shapes where they fit: `quote` for a quotation, `fact` for a single number, `two-cols` for a side-by-side. When the outline is written, read its titles as a sequence and mark which slides change shape; a run of five content slides in a row is the place to look.

## Structure components

- **The footer** (`slide-bottom.vue`): the section, the slide's `source:` and its number, on every slide but the cover and the section openers, and any slide with `footer: false`. Put references in `source:` to leave the title free for the claim.
- **`SectionTrail`**: the trail on a section opener. It reads the sections from the Presentation itself: each slide's `section:`, in the order they first appear, with the current slide's own marked. Adding, renaming or reordering a section in `slides.md` changes every trail; nothing lists the sections by hand.
- **`Figure`**: an image found while the slides run, so a missing file never breaks the build. `<Figure src="images/cache.png" alt="…" caption="…" />` shows `public/images/cache.png`; while the file is missing, the slide shows a dashed frame saying so and naming the file. Keep images in `public/`; a path next to a section file is not found. The `figure` layout uses it for `image:`.
- **`StepFigure`**: an example of a figure that changes state on each click (a sequence of stages, one revealed per click, the latest marked). Rewrite it for the subject, or delete it when no slide uses it; the pattern is the part to keep ([MOTION.md](MOTION.md#three-rules)). The slide sets `clicks:` in its frontmatter and passes the count in, `<StepFigure :step="$clicks" :stages="[…]" />`; each state is a class, and a CSS transition moves between them, so going back retraces the path.

## Working in any theme

Every component and layout the skill ships, the Kit's included, and every one written for a Presentation that may change its look, holds to this contract. It is what lets a Presentation keep another theme and still use them.

- **Its own style, scoped.** It carries a `<style scoped>` block and uses none of the template's classes. Text written on the slide and passed into a layout is styled with `:slotted()`.
- **Colour and font from the theme.** Text takes `currentColor` and the inherited font. The one colour every theme defines is Slidev's `--slidev-theme-primary`, used for marks, rules and bars, not for small text: under some themes it is too light to read.
- **Size text for the agreed floor.** Inherit body type or scale it in `em` so it follows the active theme. For a fixed size such as an 18 px label on a 980 px canvas, scale it with the canvas width. The [measurement](MEASUREMENT.md#floors-and-thresholds) catches both small inherited type and fixed sizes that fall short.
- **Optional variables for adjustment**, named after the component (`--section-trail-color`) and always read with a fallback, `var(--section-trail-color, currentColor)`. It never reads a Preset's token (`--color-*`, `--font-*`) directly. The template connects the two in `styles/index.css`, where it sets each component's variables from its tokens; a Presentation with another theme sets them, or leaves the fallbacks.
- **Labels marked.** Text that is a label by role but sits in a list item or paragraph (a trail, a caption) carries `data-measure="label"`, so the measurement holds it to the label floor ([MEASUREMENT.md](MEASUREMENT.md#what-it-reports)).

A slide's own `<style>` that reads the template's tokens follows the same rule when the Presentation may change theme: give each token a fallback (`stroke: var(--color-text, currentColor)`), or the figure loses its strokes under a theme that does not define them, and the measurement does not notice.
