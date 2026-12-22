# House rules

These are the opinions of this skill's author about how a slide should read, each with its reason and the strength of the evidence behind it. They are defaults, not law: a Presentation may depart from any of them when its case calls for it, and the departure goes under Departures in `PRESENTATION.md` so the next session knows it was chosen. Where an installed writing or design skill goes further than a rule here, it governs.

## How strong a reason is

Each rule ends with the kind of evidence behind it. `+` joins two kinds; _indirect_ means the evidence was about something close, adapted here.

- _meta-analysis_: many experiments pooled. Strong when the situation is similar.
- _experiment_: one or a few controlled studies. Medium to strong; one study does not generalise.
- _review_: a published review or theoretical argument.
- _observation_: data showing that something happens, not why.
- _standard_: a norm such as WCAG or a platform's guidelines. Strong as a requirement, silent about learning.
- _docs_: first-party documentation. Strong about what a tool does, silent about what an audience understands.
- _expert_: books, talks and practitioners.
- _practice_: learned in the Presentations this skill was distilled from, by finding the problem on a real slide.
- _taste_: the author's preference. Depart freely.
- _inference_: reasoned from evidence that measured something else.

## Slides

- **Every content slide is titled with a sentence that asserts something, in two lines at most.** The audience gets the point from the title even when they miss the sentence that went with it; a sentence headline with visual evidence beneath it improved comprehension over topic titles. _experiment, on the whole package_. The cover, a section opener, and a question whose answer the title would give away keep other titles.
- **One idea per slide; a slide that does not fit becomes two.** Shrinking text below the floor trades legibility for nothing, and a slide holding two ideas splits attention between them. _meta-analysis, indirect + practice_
- **Each colour keeps one role across the Presentation, and each slide has one emphasis.** Colour carries meaning only when it means the same thing every time, and emphasis works when there is little of it. Meaning never rests on colour alone. _standard + meta-analysis, indirect_
- **Every term is defined on a slide before it is used, and code is shown before its variables are named.** One undefined word loses part of the room for the rest of the slide; naming the parts before the process helps novices. _meta-analysis, indirect + practice_
- **Equations are set as math; monospace is for code.** A formula in monospace reads as a program, and a notation that changes between sections is rework in all of them. _practice_
- **Third-party code goes on a slide only when it is real and checked against its source.** The presenter will be asked about it and has to defend it; when the real code does not fit, show its signature or its core loop, or move it to the notes. _practice_
- **The slide does not narrate its clicks, and carries no backstage labels** such as "Act 2" or "Setup". On-screen text that repeats the speech hurts what is heard, and a caption per click makes the slide read like the presenter's script; the script belongs in the notes. _experiment + practice_
- **Slide shapes vary with the content: a quotation, a statement alone, a full-bleed image, a pause.** Eighty slides from one template flatten the arc and stop the eye from noticing change. The template's layouts give a section opener, a statement and a full figure, and Slidev's own give the rest ([STRUCTURE.md](STRUCTURE.md#layouts)). _expert + taste_
- **Structure comes from space, alignment and thin rules.** A comparison is a table, a sequence is arrows, a cause is a diagram, and an argument is spoken. That leaves out the generic kit: grids of equal cards, pills and badges, small uppercase labels above titles, neutral grey panels. They give equal weight to unequal ideas, frame things that are not a group, and read as machine-made. _review + expert, indirect; the machine-made look is blog-level evidence_. Test one by removing it: if the relation between the ideas stays the same, it was decoration.
- **An image goes on a slide only when it explains the idea.** Interesting but irrelevant material measurably hurts learning, and a picture that explains nothing reads as filler. Agree what the image must show, and where it sits, before making or finding it. _meta-analysis_
- **Every slide comes from one file per section.** An agent can then edit a section without touching the rest, and parallel work never shares a file. _practice_
- **Every slide has speaker notes in the agreed format, with its time.** The times summed against the Duration are how the outline's contract is kept in rehearsal, and a slide without notes is where the presenter stalls. _practice_

## Speaker notes

Two formats, chosen in the alignment. Both carry the slide's time, and both follow two Slidev facts: a line starting with `[click]` is highlighted in presenter view when that click is reached, so there is one such line per click, in order; and consecutive lines merge into one paragraph, so separate lines need a blank line between them.

**Short prompts**, for a presenter sure of the subject. The first line is enough at a glance.

```md
<!--
Start from the cost the audience already feels.

[click] Double the list, double the search.

1 min
-->
```

**Full script**, for a presenter still learning the subject: a ready sentence to say on arriving, a line per click, the questions likely to come, and the time.

```md
<!--
"A list of a million names takes up to a million comparisons."

[click] "Double the list, and the worst case doubles with it."

### If asked

**"What about a sorted list?"**

Binary search: about twenty comparisons for a million. That is the next slide.

### Time

1 min
-->
```
