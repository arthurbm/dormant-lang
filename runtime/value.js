// Os valores do Dormant em JavaScript: codec JSON, formatação e `idiv`.
//
// Fonte única, usada pelo prelúdio executável (`prelude.js`) e pelo Runtime.
// O lado Rust do mesmo contrato é `src/value.rs`, e os dois são conferidos no
// mesmo corpus (`tests/fixtures/values/corpus.json`): mudar um texto aqui
// exige mudá-lo lá.
//
// Este arquivo não importa nada, para poder ser copiado sozinho ou embutido
// em outro módulo pelo compilador.

const MARKER = "$dormant";

const NUMBER_MARKERS = new Map([
  ["NaN", NaN],
  ["Infinity", Infinity],
  ["-Infinity", -Infinity],
  ["-0", -0],
]);

// Converte um valor para algo que o `JSON.stringify` grava sem perda. O JSON
// não tem `NaN`, `Infinity`, `-Infinity`, `-0` nem `undefined`: esses valores
// viram um objeto marcado, como `{ "$dormant": "NaN" }`.
export function encode(value) {
  switch (typeof value) {
    case "number":
      for (const [marker, special] of NUMBER_MARKERS) {
        // `Object.is` porque `NaN !== NaN` e `0 === -0`.
        if (Object.is(value, special)) return { [MARKER]: marker };
      }
      return value;
    case "boolean":
      return value;
    case "string":
      if (value.isWellFormed()) return value;
      break;
    case "undefined":
      return { [MARKER]: "void" };
    case "object":
      // `Array.from` visita também os buracos de `[1, , 2]`, que o `map` pula.
      if (Array.isArray(value)) return Array.from(value, encode);
  }
  throw new TypeError(`não é um valor do Dormant: ${describe(value)}`);
}

// Lê, do resultado de um `JSON.parse`, um valor do tipo `type`, escrito como
// no fonte (`"int"`, `"string[][]"`). Recusa com `TypeError` qualquer JSON de
// outro tipo.
export function decode(json, type) {
  return decodeAt(json, type, "");
}

function decodeAt(json, type, path) {
  if (type.endsWith("[]") && Array.isArray(json)) {
    const element = type.slice(0, -2);
    return json.map((item, index) => decodeAt(item, element, `${path}[${index}]`));
  }
  const marker = markerOf(json);
  switch (type) {
    case "int":
      if (Number.isInteger(json)) return json;
      if (NUMBER_MARKERS.has(marker)) return NUMBER_MARKERS.get(marker);
      break;
    case "float":
      // `JSON.parse("1e999")` dá `Infinity`, que só vale na forma marcada.
      if (Number.isFinite(json)) return json;
      if (NUMBER_MARKERS.has(marker)) return NUMBER_MARKERS.get(marker);
      break;
    case "boolean":
      if (typeof json === "boolean") return json;
      break;
    case "string":
      if (typeof json === "string" && json.isWellFormed()) return json;
      break;
    case "void":
      if (marker === "void") return undefined;
      break;
  }
  const where = path === "" ? "" : `em ${path}: `;
  const found =
    type === "int" && Number.isFinite(json) ? "um número fracionário" : describe(json);
  throw new TypeError(`${where}esperava ${type}, veio ${found}`);
}

// Lê um valor sem saber o tipo dele, para quando quem o gravou pode ter sido
// outra versão do programa. Recusa com `TypeError` o que não é um valor, mas não
// confere se os elementos de uma lista são do mesmo tipo.
export function decodeAny(json) {
  return decodeAnyAt(json, "");
}

function decodeAnyAt(json, path) {
  if (Array.isArray(json)) {
    return json.map((item, index) => decodeAnyAt(item, `${path}[${index}]`));
  }
  const marker = markerOf(json);
  if (NUMBER_MARKERS.has(marker)) return NUMBER_MARKERS.get(marker);
  if (marker === "void") return undefined;
  if (typeof json === "boolean" || Number.isFinite(json)) return json;
  if (typeof json === "string" && json.isWellFormed()) return json;
  const where = path === "" ? "" : `em ${path}: `;
  throw new TypeError(`${where}não é um valor do Dormant: ${describe(json)}`);
}

// O texto da marca, se `json` é um objeto marcado sem nenhuma outra chave.
function markerOf(json) {
  if (typeof json !== "object" || json === null || Array.isArray(json)) return undefined;
  const keys = Object.keys(json);
  return keys.length === 1 && keys[0] === MARKER ? json[MARKER] : undefined;
}

function describe(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "uma lista";
  switch (typeof value) {
    case "boolean":
      return "um booleano";
    case "number":
      return Number.isFinite(value) ? "um número" : "um número fora do alcance";
    case "string":
      return value.isWellFormed() ? "uma string" : "uma string com surrogate isolado";
    case "object":
      return "um objeto";
    default:
      return typeof value;
  }
}

// O texto de um valor em `console.log`: uma string sai sem aspas, mas dentro
// de uma lista ganha aspas e escapes.
export function formatValue(value) {
  if (Array.isArray(value)) return `[${value.map(formatElement).join(", ")}]`;
  return String(value);
}

function formatElement(value) {
  return typeof value === "string" ? JSON.stringify(value) : formatValue(value);
}

// A linha que `console.log(a, b, ...)` imprime, sem a quebra no fim.
export function formatLog(args) {
  return args.map(formatValue).join(" ");
}

// Divisão inteira, truncando em direção a zero.
export function idiv(a, b) {
  if (b === 0) throw new RangeError("divisão por zero");
  return Math.trunc(a / b);
}
