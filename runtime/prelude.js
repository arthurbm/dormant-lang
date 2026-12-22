// O prelúdio executável: instala no escopo global os nomes que todo programa
// Dormant enxerga (`tests/fixtures/prelude.d.ts` os declara para o `tsc`).
//
// Com ele, um programa Dormant roda como TypeScript comum, sem o compilador e
// sem durabilidade:
//
//   node --import ./runtime/prelude.js programa.ts
//
// É a referência ("oráculo") dos testes diferenciais.
import { formatLog, idiv } from "./value.js";

// O maior atraso que o `setTimeout` aceita; acima dele, dispara na hora.
const MAX_TIMEOUT_MS = 2 ** 31 - 1;

const timeScale = Number(process.env.DORMANT_TIME_SCALE ?? "1");
if (!(timeScale > 0 && timeScale < Infinity)) {
  throw new RangeError(
    `DORMANT_TIME_SCALE precisa ser um número maior que 0, veio "${process.env.DORMANT_TIME_SCALE}"`,
  );
}

// Espera em fatias, até o relógio passar do instante combinado.
async function sleep(ms) {
  const wakeAt = Date.now() + ms / timeScale;
  for (let left = ms / timeScale; left > 0; left = wakeAt - Date.now()) {
    await new Promise((resolve) => setTimeout(resolve, Math.min(left, MAX_TIMEOUT_MS)));
  }
}

const SEGUNDO = 1000;
const MINUTO = 60 * SEGUNDO;
const HORA = 60 * MINUTO;
const DIA = 24 * HORA;

Object.assign(globalThis, { SEGUNDO, MINUTO, HORA, DIA, idiv, sleep });

// O `console.log` do Node formata listas e o `-0` ao seu modo e
// interpreta `%s`. Com um argumento só, já formatado, ele apenas o imprime.
const print = console.log.bind(console);
console.log = (...args) => print(formatLog(args));
