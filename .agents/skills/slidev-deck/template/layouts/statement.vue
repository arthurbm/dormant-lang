<!--
  The statement: one sentence alone on the slide, large, to make the audience
  stop on it. Write it as the slide's `# ` heading; a short line under it is
  allowed and stays quieter.

  Optional CSS variables: --slide-statement-size, --slide-statement-width (the
  measure of the sentence, in characters), --slide-statement-detail-opacity.
-->
<template>
  <div class="slidev-layout statement">
    <div class="statement__body"><slot /></div>
  </div>
</template>

<style scoped>
.slidev-layout.statement {
  display: flex;
  flex-direction: column;
  justify-content: center;
  box-sizing: border-box;
  height: 100%;
  text-align: left;
}

.statement__body :slotted(h1) {
  max-width: var(--slide-statement-width, 24ch);
  margin: 0;
  font-size: var(--slide-statement-size, 48px);
  line-height: 1.15;
  text-wrap: balance;
}

.statement__body :slotted(:not(h1)) {
  margin: 0.75em 0 0;
  opacity: var(--slide-statement-detail-opacity, 0.75);
}
</style>
