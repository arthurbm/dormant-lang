# Parallel mode

Sections built at the same time by several agents, for a large Presentation when the presenter asks for it. Each worker sees only its brief and its own files, so sections drift apart on whatever was not fixed first: notation, the way emphasis is drawn, the spelling of a term, a style written for one slide. The steps below fix those things before the work splits and look at the whole once it joins.

1. **Alignment, outline and Visual direction are done**, and the running example is locked in `PRESENTATION.md`.
2. **The visual base is finished first**, by one agent: tokens, the shared classes (`slide-columns` for a pair inside a block and `slide-emphasis` for an accent in HTML), the footer, every component two sections share, and the first slide of the Visual direction measured clean. Workers use it and do not change it; a style a section needs goes back to the lead.
3. **One brief for everyone**: `PRESENTATION.md` and this skill's house rules, plus a short brief per worker naming its section, its slides from the outline, and its files.
4. **Disjoint files.** Each worker owns its section files in `pages/` and any component only its section uses. Nobody else writes to them, and no worker writes to a file it does not own. A dev server, if shared, is started by the lead and left running.
5. **A decision log per batch**: what each worker decided that others must know (a spelling, a notation, a component's props), read by the lead before the next batch starts.
6. **Each section passes the measurement** before its worker reports done.
7. **A final visual review of the whole**, by someone who has not written the slides, over the final state of every slide side by side, looking for drift between sections. Each finding is marked to fix, worth fixing, or leave.

While workers run, keep the presenter told what is done, what is running and what comes next, and say plainly when you have stopped to wait.

_Done when_ every section is measured clean and the final review's items marked to fix are fixed.
