# What the Setting changes

The Setting decides five things before any slide exists: the font floor, the background, how much text a slide carries, how much it moves, and how it reaches its audience. The values below are defaults. Each carries the strength of its evidence, in the words defined in [HOUSE-RULES.md](HOUSE-RULES.md#how-strong-a-reason-is); most rest on inference from research that measured something nearby, so they are warnings to weigh, never prohibitions. A Presentation that departs from one records it under Departures in `PRESENTATION.md`.

Sizes are px on Slidev's canvas at 980 px wide, which is 552 px high; the whole canvas scales, so what matters is the fraction of the slide's height.

| | In a room | On a call | Read alone |
|---|---|---|---|
| **Font floor** | 24 px main text, 18 px code and labels when the room is unknown; worked out from the room when it is known (below). _standard + inference_ | 24 px main text, 20 px code and labels, regular weight or heavier. The floor does not drop: a slide in half a laptop screen or on a phone is as small as the back row sees it. _inference; nobody has measured legibility through a screen share_ | 16 to 18 px body, 14 px fine print, for a laptop or print; 24 px or more when phones are a stated way of reading it. _inference + standard_ |
| **Background** | Light by default, above all in a lit room; dark suits a dark stage. _experiment on screens, inference for projectors_ | Light. Dark text on light reads better on screens, and the gain grows as text gets smaller. _experiment_ | Light and printable. _experiment + expert_ |
| **Text density** | The title asserts, the body shows the evidence, the explanation is spoken. _experiment, on the package as a whole_ | As in a room, and the title carries more: audio drops and people join late, and the title is what survives a missed sentence. _experiment, indirect + inference_ | Full sentences, since nobody fills the gaps. One idea and one asserting headline per page, about 100 words and 250 at most, a summary and contents first, each figure labelled on itself. _expert, with experiments favouring text when the reader sets the pace_ |
| **Motion** | Animate a change of state; keep structure still. A movement the eye must follow takes about 0.8 to 1.25 s. The presenter sets the pace; nothing advances alone. _meta-analysis (small effect) + experiment, indirect_ | Instant reveals by click. A movement the audience must follow becomes two still states and a highlight. _docs + inference_ | None is seen. One page per step where the steps are the content; the final state elsewhere. _docs + inference_ |
| **Delivery** | Live from the laptop, presenter view on the second screen, a backup PDF. _practice_ | Share the window or tab of the slides, not the screen; presenter view in a window that is not shared, or on another device. The call's video optimisation stays off for slides. _docs_ | A PDF with an outline, or a hosted build with a download button; opened on a phone before it is sent. _docs + inference_ |

## Font floor

In a room you know, let `R` be the distance to the last row divided by the height of the projected image, both in the same unit: 9 m from an image 1.8 m high gives `R = 5`. Fluent reading needs the text to subtend a minimum angle, which on this canvas works out to a font of about `3.85 × R` px, assuming an x-height of half the font size. So 24 px covers a room up to about `R = 6`, and 18 px about `R = 4.7`; past that, code and labels rise with the main text. _review + inference_. Reading the smallest needed text from the last row, in the room's own light, beats any of these numbers.

A source in the footer that nobody needs in order to follow may go down to 14 px; say it aloud when it matters. Text contrast stays at 4.5:1 or more in every Setting, from luminance and not from hue, because a projector washes colour out and the usual video format of a call keeps colour at half resolution. _standard + inference_

A lower floor than the Setting's default is allowed when the Presentation needs it: write the floor and its reason in the Agreement.

## On a call

Warn the presenter before they choose the animation level: screen sharing keeps text sharp by dropping frames, so a fade or a path arrives as a few uneven jumps. Every major vendor documents the trade-off and none publishes the frame rate. A reveal that ends on a still frame suits it; when motion is the content (a video, a demo), the call's mode for video is switched on for that part and off again. Ask them to test on a real call, watching from a phone held sideways and from a laptop with the share in half the window: that test replaces the back row.

The one remedy for attention with randomised support is a question at a planned point, a poll or an answer in the chat. _experiment, on recorded lectures; its transfer to live calls is inference_. Whether to ask one is still the presenter's call.

## Read alone

A Presentation made to be read alone follows different rules from one that is spoken, because the voice that fills the gaps is gone: full sentences on the page, the conclusion on the first content page, contents and page numbers, figures that explain themselves without the page next to them. Builds collapse to their final state in a PDF, so a slide whose clicks hide or replace content is redrawn as panels side by side, or exported one page per click when the steps are the point. A reader who was not briefed, asked to state each page's point, is the test.

## Presented and then sent

When the presenter will present and then send the link, the Setting is where it is presented, and the copy that is sent comes from the export, not from a second version of the slides: a PDF with the notes alongside, when the notes say what the slides leave to the voice, or one page per click, when the steps are the content. Plan for it in the notes and in the outline, not after.

The [research note](https://github.com/arthurbm/skills/blob/main/docs/research/slides-on-calls-and-read-alone.md) gives the sources for these defaults and identifies gaps in the evidence.
