# Sources and outline

## Sources first

When the content comes from a book, a paper, code or an earlier Presentation, read it before proposing an order. The order of a good Presentation usually comes from the material, and an outline drafted before the reading gets rebuilt after it.

Extract what the slides will rely on into `sources/` in the project, one file per source, with the page, section, or file and line of each extract. A citation or a quoted line of code on a slide then comes from a file you can check, not from memory. In a PDF, check the offset between printed and file page numbers, which can change from chapter to chapter, and look at pages with formulas as images, because text extraction mangles symbols. When the source that matters is not in reach, say so and ask for it rather than outlining from what is.

_Done when_ every source the Presentation will cite has been read, its extract is in `sources/`, and the Sources section of `PRESENTATION.md` names each one.

## The outline

The outline is cheap to change and slides are not, so cutting and reordering happen here. Propose it in the Outline section of `PRESENTATION.md`:

- **the arc** in a line, serving the thesis of the Agreement;
- **the running example**, one, carried through the Presentation. Choose it with the presenter, check it against the real constraints of the subject (run it when there is something to run), and then lock it: every later slide, and any agent given part of the work, uses it as written;
- **the sections, each with its minutes**, and the minutes add up to the Duration;
- **under each section, every slide's title** as the sentence it asserts;
- **what is cut first** if time runs short.

An outline that stops at sections lets each section grow by half once it is written. The title of each slide is where "one idea per slide" is decided, and a title that will not fit in two lines is usually two slides.

Count minutes by what is said and clicked, not by slides: a slide that walks an algorithm through its steps can take four minutes, a statement twenty seconds. About a minute per content slide is a starting guess, not a rule. _expert_

_Done when_ the presenter approves the outline as written in `PRESENTATION.md`, with its minutes adding up to the Duration.
