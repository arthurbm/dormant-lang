# Delivery and the day

How a Presentation leaves the project: the backup PDF, the exports sent around, the published site, and the day it is presented. Commands and flags are in Slidev's bundled reference (`node_modules/@slidev/cli/skills/slidev/references/core-exporting.md` and `core-hosting.md`); this file holds the decisions and their reasons.

## Before the first upload: are the notes public?

The alignment asks it ([ALIGNMENT.md](ALIGNMENT.md#the-questions)); if the answer is still open, ask before uploading and record it in `PRESENTATION.md`. A built site carries every speaker note in its JavaScript unless it is built without them, and once a site is published, caches and copies keep what it held.

The template's `build` script leaves the notes out (`slidev build --without-notes`). Remove the flag only when the presenter says the notes may be public. Hiding the presenter view (`presenter: dev`) or setting a `remote:` password does not protect them: the first still ships the notes in the bundle, and the second is checked in the browser. To keep notes on a published site and still private, put the whole site behind the host's own login.

## The backup PDF

`pnpm run export` writes `exports/presentation.pdf`. Regenerate it after every change, then open it. On the day it is what gets shown when the laptop, the network or the projector fails, and a backup older than the last change is the one that fails on stage.

- The export renders each slide at its last click and does not wait for animations: a figure that animates as it appears needs to take its final state in print mode (see [MOTION.md](MOTION.md)), or a `--wait` on the export.
- It needs `playwright-chromium`, which the template lists. With pnpm 11 its build script must be allowed, which the template's `pnpm-workspace.yaml` does; see [TRAPS.md](TRAPS.md).
- Keep the name and the folder: the hosting example keeps `exports/` out of the upload.

## A Presentation that is also sent around

When a Presentation is presented and then sent, the copy that is sent is an export from the same source ([SETTINGS.md](SETTINGS.md#presented-and-then-sent) says which one fits):

- **Notes alongside**: `slidev export-notes --output exports/presentation-notes.pdf`, one block per slide with its notes, for a reader who wants what was said.
- **One page per click**: `slidev export --with-clicks --output exports/presentation-clicks.pdf`, when the builds carry the argument (a figure that grows, a reveal that answers a question). Without it, each slide is one page at its last click.

Regenerate these with the backup, after every change.

## PowerPoint

Both PowerPoint exports attach speaker notes, even after a site build with `--without-notes`. For private notes, export from a copy with the notes removed and verify the Notes pane is empty before sharing.

- `--format pptx` makes each page a picture. It opens anywhere and edits nowhere.
- `--format pptx-editable` rebuilds text, lists and solid boxes as native shapes, which can be edited. It keeps as pictures every SVG (Mermaid and Pele diagrams, hand-drawn figures), canvas, video, iframe and typeset formula, and anything drawn with a gradient, a filter, a blend, a clip or a transform; a slide that would be mostly pictures becomes one picture. Fonts are named, not embedded, so the recipient needs them installed. It exports one slide per click by default, and prints what it turned into pictures: read that list to the presenter.

It is usable when the slides are mostly text and boxes and the recipient will edit words. A Presentation built on figures arrives as pictures.

## Hosting

These rules hold for any host:

1. **What leaves is the built site.** The host serves `dist/`, and nothing else in the project reaches it: source extracts in `sources/`, review material in `review/` (screenshots, measurement reports, the fact check, the rehearsal guide), the PDFs in `exports/` (the notes PDF holds every note), and `PRESENTATION.md`. Whatever is uploaded can be read by whoever reaches the deployment. With a command that uploads a folder, give it `dist/`; with a host that builds from the project, an ignore file keeps the rest out.
2. **Deep links reach a slide.** The slide number is in the path, so reloading `/12` must not give a 404. `slidev build` writes `_redirects` (read by Netlify and Cloudflare Pages) and `404.html` (GitHub Pages); any other host needs a rewrite of every path to `index.html`, or a build with `--router-mode hash`.
3. **A site under a path** (`example.com/slides/name/`) is built with `--base /slides/name/`.
4. **Open the published site on another device before the day**: the cover, a deep link, a slide with a figure, and the fonts.

The template carries one worked example, for Vercel: `vercel.json` builds on the host, serves `dist/` with the rewrite of rule 2, and skips Playwright’s browser download for a site-only build. For a download button, set `download: https://example.org/public.pdf` to a separately published PDF. Setting `download: true` generates the PDF during the build and needs Chromium on the host. `.vercelignore` keeps the private files out of the upload. Deploy with `vercel deploy` from the project folder. For another host, delete both files and follow the four rules with that host's own configuration.

## The day

- **A published site does not sync between devices.** On a built site the presenter view and the slides follow each other only between tabs of the same browser on one device; a phone opening `/presenter` on the published address drives only itself. Sync goes through Slidev's dev server. To control the slides from a phone, present from the dev server started with `--remote <password>` on a network the phone shares, and open `/presenter` on the phone; otherwise control from the laptop. Settle this when the alignment records how the slides will be controlled.
- **The dev server runs in the presenter's terminal, not in the agent's session.** Give the presenter the command (`pnpm dev`, or `pnpm dev --remote <password>` when a phone controls the slides) and let them start it. A server started in an agent's session stops when the session does; and any browser on the same machine, an agent's measuring browser included, follows and drives the presenter's slides. Start a server of your own only to measure or look, on another port, and stop it when done.
- **Fonts and the network.** Web fonts load from their provider while the slides run; see [TRAPS.md](TRAPS.md) before a room whose network is unknown.

## Two offers at the end

Offer these when the slides are done. Run each only when the presenter says yes.

- **A fact check**, when the content is technical. An agent that has not seen the work reads the slides and the notes against the sources in `PRESENTATION.md` and checks every claim, number, piece of code and citation. Its report goes to `review/fact-check.md`, and the presenter decides on each finding. The agent that wrote the slides reads what it meant to write; fresh eyes read what is there.
- **A rehearsal guide**, in `review/rehearsal.md`: a card per slide with its point and the first sentence to say; the elapsed time each slide should start at; what to cut, in order, if the Presentation runs late; and the questions the audience is likely to ask, each with a short answer.
