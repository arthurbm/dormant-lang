<!--
  A command and the output it gave, saved: the backup slide for a live demo,
  shown when the demo cannot run (no network, a slow machine, a crash) or
  kept beside it so the audience can read what scrolled past. The output is
  shown exactly as saved, spaces included, in fixed-width characters, so
  columns stay aligned.

  <Terminal
    command="python3 -c 'print(17 % 8)'"
    :output="['1']"
  />

  Give `output` as one string per line, each in single quotes, so Markdown
  cannot strip the leading spaces. Paste the real output; cut lines from the
  middle rather than invent any. `prompt` is `$` by default. `recorded`, when
  given, says under the screen where and when the output was saved, so the
  audience knows it is a recording.

  Colours, font and size follow Slidev's code variables, which every theme
  sets: --slidev-code-background, --slidev-code-foreground,
  --slidev-code-font-family. Optional CSS variables: --terminal-size
  (18 px by default, the label floor), --terminal-background,
  --terminal-color, --terminal-caption-size, --terminal-caption-opacity.
-->
<script setup>
defineProps({
  ariaName: { type: String, default: 'Terminal' },
  command: { type: String, required: true },
  output: { type: [Array, String], default: () => [] },
  prompt: { type: String, default: '$' },
  recorded: { type: String, default: '' },
})
</script>

<template>
  <figure class="terminal" :aria-label="ariaName">
    <pre class="terminal__screen"><span class="terminal__line terminal__command" data-line>{{ prompt }} {{ command }}</span><span
      v-for="(line, i) in (Array.isArray(output) ? output : output.split('\n'))"
      :key="i"
      class="terminal__line"
      data-line
    >{{ line }}</span></pre>
    <figcaption v-if="recorded" class="terminal__caption">{{ recorded }}</figcaption>
  </figure>
</template>

<style scoped>
.terminal {
  margin: 1em 0 0;
}

.terminal__screen {
  width: fit-content;
  max-width: 100%;
  box-sizing: border-box;
  margin: 0;
  padding: 16px 20px;
  overflow: visible;
  border-radius: var(--slidev-code-radius, 4px);
  background: var(--terminal-background, var(--slidev-code-background, transparent));
  color: var(--terminal-color, var(--slidev-code-foreground, currentColor));
  font-family: var(--slidev-code-font-family, ui-monospace, monospace);
  font-size: var(--terminal-size, 18px);
  font-weight: 400;
  line-height: 1.45;
  white-space: pre;
  font-variant-ligatures: none;
}

.terminal__line {
  display: block;
  width: max-content;
  min-height: 1.45em;
}

.terminal__command {
  font-weight: 700;
  margin-bottom: 0.5em;
}

.terminal__caption {
  margin: 8px 0 0;
  font-size: var(--terminal-caption-size, 18px);
  line-height: 1.3;
  opacity: var(--terminal-caption-opacity, 0.75);
}
</style>
