<!--
  A comparison as a table: the options side by side as columns, one row per
  thing they are compared on, and the option the slide argues for marked.
  It replaces a grid of cards, which frames each option as a box of equal
  weight and hides that they are measured on the same rows.

  <Compare
    :options="['List', 'Set']"
    :rows="[['Duplicates', 'allowed', 'removed'], ['Indexing', 'yes', 'no']]"
    mark="Set"
  />

  Each row is its criterion followed by one value per option. `mark` names
  the option to set apart (bold, with a bar above it); leave it out to mark
  none. `criterion` heads the first column (empty by default).

  Optional CSS variables: --compare-size (the text, inherited by default),
  --compare-rule (the lines between rows), --compare-mark (the bar above the
  marked option, Slidev's primary colour by default).
-->
<script setup>
defineProps({
  options: { type: Array, required: true },
  rows: { type: Array, required: true },
  mark: { type: String, default: '' },
  criterion: { type: String, default: '' },
})
</script>

<template>
  <table class="compare">
    <thead>
      <tr>
        <th class="compare__criterion" scope="col">{{ criterion }}</th>
        <th
          v-for="option in options"
          :key="option"
          class="compare__option"
          :class="{ 'compare--marked': option === mark }"
          scope="col"
        >{{ option }}</th>
      </tr>
    </thead>
    <tbody>
      <tr v-for="([name, ...values], r) in rows" :key="r">
        <th class="compare__criterion" scope="row">{{ name }}</th>
        <td
          v-for="(value, c) in values"
          :key="c"
          class="compare__value"
          :class="{ 'compare--marked': options[c] === mark }"
        >{{ value }}</td>
      </tr>
    </tbody>
  </table>
</template>

<style scoped>
.compare {
  width: 100%;
  margin: 0;
  border-collapse: collapse;
  border: 0;
  background: none;
  font-size: var(--compare-size, inherit);
  line-height: 1.3;
  font-variant-numeric: tabular-nums;
}

.compare tr {
  background: none;
  border: 0;
}

.compare th,
.compare td {
  padding: 10px 24px 10px 0;
  text-align: left;
  vertical-align: top;
  background: none;
  border: 0;
  border-top: 4px solid transparent;
  border-bottom: 1px solid var(--compare-rule, color-mix(in srgb, currentColor 30%, transparent));
  color: currentColor;
  font-size: inherit;
  text-transform: none;
  letter-spacing: normal;
}

.compare thead th {
  font-weight: 500;
  border-bottom: 2px solid currentColor;
}

.compare__value {
  font-weight: 400;
}

.compare__criterion {
  font-weight: 400;
}

.compare thead .compare__option.compare--marked {
  font-weight: 700;
  border-top-color: var(--compare-mark, var(--slidev-theme-primary));
}

.compare__value.compare--marked {
  font-weight: 650;
}
</style>
