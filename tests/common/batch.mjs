// Roda muitos Workflows num processo só, para o teste diferencial gerado
// (`tests/opt_differential.rs`).
//
// Lê, do arquivo dado como argumento, um array de casos
// `{ dir, workflow, types, args, oracle }`, com `args` no codec JSON, e escreve
// um array com o que cada um fez.
// `<dir>/program.js` é o módulo compilado, e `<dir>/source.ts`, o fonte com um
// `export` para cada Workflow.
import { readFileSync } from "node:fs";
import { decode, encode, formatLog } from "../../runtime/value.js";

let lines = [];
console.log = (...args) => lines.push(formatLog(args));

// O que `run` imprimiu, e o valor devolvido ou a mensagem do erro.
async function observe(run) {
  lines = [];
  try {
    const result = JSON.stringify(encode(await run()));
    return { lines, result };
  } catch (err) {
    return { lines, error: err.message };
  }
}

async function runCase({ dir, workflow, types, args, oracle }) {
  const { $program } = await import(`${dir}/program.js`);
  const { execute } = await import(`${dir}/dormant-runtime.js`);
  const timeScale = 1e12;
  const run = (store) =>
    observe(() => execute($program, { workflow, args: JSON.stringify(args), store, timeScale }));

  // Cada Checkpoint gravado, com o que já tinha sido impresso até ali.
  const saved = [];
  const whole = await run({
    load: () => null,
    save: (text) => void saved.push({ text, printed: [...lines] }),
  });
  // Retomar de qualquer um deles tem que completar a mesma execução.
  const resumed = [];
  for (const { text, printed } of saved) {
    const rest = await run({ load: () => text, save: () => {} });
    resumed.push({ ...rest, lines: [...printed, ...rest.lines] });
  }

  let plain = null;
  if (oracle) {
    const source = await import(`${dir}/source.ts`);
    const values = args.map((arg, index) => decode(arg, types[index]));
    plain = await observe(() => source[workflow](...values));
  }
  return { whole, resumed, plain };
}

const outcomes = [];
for (const each of JSON.parse(readFileSync(process.argv[2], "utf8"))) outcomes.push(await runCase(each));
process.stdout.write(JSON.stringify(outcomes));
