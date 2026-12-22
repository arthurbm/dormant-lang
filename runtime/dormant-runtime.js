// O Runtime do Dormant: executa os Workflows compilados por `dormant build`.
//
// O módulo gerado traz a lógica (uma máquina de estados síncrona por Workflow),
// e este arquivo faz tudo o que ela não pode fazer: chamar os Steps, esperar
// os `sleep`s e gravar os Checkpoints.
//
// O compilador grava em `<dir>/dormant-runtime.js` este arquivo com o texto de
// `value.js` no lugar da linha abaixo, que precisa continuar igual à de
// `src/codegen/runtime.rs`.
import { decode, decodeAny, encode, formatLog, formatValue, idiv } from "./value.js";
import { randomUUID } from "node:crypto";
import * as fs from "node:fs";
import { basename, dirname, isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import { inspect } from "node:util";

// ---------------------------------------------------------------------------
// As operações que o código gerado não faz sozinho.

// Uma operação sem resultado definido, que interrompe o programa.
export class RuntimeError extends Error {
  constructor(caller, message) {
    super(`erro de execução: função \`${caller}\`: ${message}`);
  }
}

export function checkedIdiv(a, b, caller) {
  try {
    return idiv(a, b);
  } catch (err) {
    throw new RuntimeError(caller, err.message);
  }
}

export function checkedRem(a, b, caller) {
  if (b === 0) throw new RuntimeError(caller, "resto por zero");
  return a % b;
}

export function checkedIndex(list, index, caller) {
  // Um `int` pode ser `NaN` ou infinito, e nenhum dos dois está no intervalo.
  if (index >= 0 && index < list.length) return list[index];
  throw new RuntimeError(
    caller,
    `índice ${formatValue(index)} fora dos limites de uma lista de tamanho ${list.length}`,
  );
}

// `console.log`. O texto já vai formatado e num argumento só, para que o
// motor não o formate do seu jeito nem interprete `%s`.
export function log(...args) {
  console.log(formatLog(args));
}

// ---------------------------------------------------------------------------
// A execução.

// O pedido não pode ser atendido, e nada foi executado.
export class UsageError extends Error {}

// A retomada foi recusada: o Checkpoint é de outra coisa ou está corrompido.
export class CheckpointError extends Error {
  constructor(message) {
    super(`retomada recusada: ${message}`);
  }
}

// A queda pedida em `crash`.
export class SimulatedCrash extends Error {}

// Executa um Workflow até o `return` e devolve o valor.
//
// - `program` é o `$program` de um módulo gerado, e `workflow`, um nome dele.
// - `args` é o texto de um array JSON, com um valor por parâmetro.
// - `store` guarda o Checkpoint: `load()` devolve o último texto gravado, ou
//   `null`, e `save(text)` o troca por outro, inteiro ou nada. Os dois podem
//   ser assíncronos. Se já há um Checkpoint, a execução continua a partir dele
//   e `args` é ignorado.
// - `timeScale` divide a duração de todo `sleep`.
// - `crash` simula uma queda no `n`-ésimo Ponto de suspensão novo deste
//   processo: `{ when: "after", n }`, logo depois de gravá-lo, ou
//   `{ when: "before", n }`, depois do efeito dele e antes da gravação
//   seguinte. Um `sleep` não tem efeito, e a queda vem antes de gravá-lo.
//
// Um Step roda pelo menos uma vez: se o processo cair entre o efeito dele e o
// Checkpoint seguinte, a retomada o chama de novo.
export async function execute(
  program,
  { workflow: name, args = "[]", store, timeScale = 1, crash = null },
) {
  const workflow = ownValue(program.workflows, name);
  let reached = 0;
  const crashIf = (when) => {
    if (crash?.when !== when || crash.n !== reached) return;
    const moment = when === "after" ? "depois" : "antes";
    throw new SimulatedCrash(`queda simulada ${moment} de gravar o Ponto de suspensão ${reached}`);
  };

  // Grava o que a máquina de estados pediu e devolve o Checkpoint como ele
  // será lido numa retomada. A execução continua do que foi lido, e não do que
  // estava na memória: assim, retomar e seguir em frente são o mesmo caminho.
  const commit = async (action) => {
    const suspends = action.kind !== "done";
    if (suspends) reached += 1;
    if (action.kind === "sleep") crashIf("before");
    const text = writeCheckpoint(name, workflow, action, timeScale);
    await store.save(text);
    if (suspends) crashIf("after");
    return readCheckpoint(program, name, text);
  };

  const saved = await store.load();
  let checkpoint;
  if (saved === null) {
    if (workflow === undefined) throw new UsageError(`não há um Workflow \`${name}\``);
    requireSteps(program.steps);
    const vars = readArgs(name, workflow, args);
    checkpoint = await commit(advance(workflow, workflow.startState, vars));
  } else {
    // Quem decide aqui é o Checkpoint. Se o Workflow dele não existe mais, a
    // recusa é da retomada, e não um engano em `--fn`. E uma execução
    // concluída devolve o retorno sem precisar dos Steps.
    checkpoint = readCheckpoint(program, name, saved);
    if (checkpoint.pending.kind !== "done") requireSteps(program.steps);
  }
  while (checkpoint.pending.kind !== "done") {
    const { state, vars, pending } = checkpoint;
    let result;
    if (pending.kind === "step") {
      result = await runStep(program.steps[pending.name], pending);
      crashIf("before");
    } else {
      await sleepUntil(pending.wakeAt);
    }
    checkpoint = await commit(advance(workflow, state, vars, result));
  }
  return checkpoint.pending.result;
}

// Roda a máquina de estados até ela pedir a próxima ação.
function advance(workflow, state, vars, result) {
  return withoutOverflow(() => workflow.run(state, vars, result));
}

// Um Step externo vem do módulo que o `tsc` gera, que pode ser mais antigo que
// este. Melhor saber antes de causar o primeiro efeito.
function requireSteps(steps) {
  for (const [name, { run }] of Object.entries(steps)) {
    if (typeof run === "function") continue;
    throw new Error(
      `o módulo do \`tsc\` não exporta o Step \`${name}\`; compile o fonte de novo com o \`tsc\``,
    );
  }
}

async function runStep({ run, returnType, external = false }, { name, args }) {
  let result;
  try {
    // Os argumentos saíram do texto do Checkpoint agora mesmo. O Step pode
    // alterar as listas que recebe: ninguém mais as tem.
    result = await withoutOverflow(() => run(...args));
  } catch (err) {
    if (err instanceof RuntimeError) throw err;
    // Só um Step escrito fora do Dormant lança outra coisa.
    throw new Error(`o Step \`${name}\` lançou um erro: ${describeThrown(err)}`, { cause: err });
  }
  if (!external) return result;
  try {
    return adopt(result, returnType, "");
  } catch (err) {
    throw new Error(
      `o Step \`${name}\` devolveu um valor fora do tipo declarado, \`${returnType}\`: ${err.message}`,
    );
  }
}

// O JavaScript deixa lançar qualquer valor, e não só erros.
function describeThrown(thrown) {
  if (typeof thrown?.stack === "string") return thrown.stack;
  return typeof thrown === "string" ? thrown : show(thrown);
}

// Confere que um valor vindo de fora do Dormant é do tipo `type` e o copia.
// O `tsc` já conferiu o Step, mas para ele `int` é `number`, e um `as any`
// deixa passar tudo. A cópia separa o Workflow das listas que o Step ainda
// pode alterar.
//
// É mais estrito que o `decode`: um `int` calculado pelo Dormant pode chegar a
// `NaN`, como em JavaScript, mas aqui `NaN` é quase sempre um engano do Step.
function adopt(value, type, path) {
  if (type.endsWith("[]") && Array.isArray(value)) {
    const element = type.slice(0, -2);
    // A cópia é pela posição, como o programa lê a lista. O array pode ter
    // outro iterador, e o `map` pularia os buracos de `[1, , 2]`.
    return Array.from({ length: value.length }, (_, index) => {
      const at = `${path}[${index}]`;
      if (Object.hasOwn(value, index)) return adopt(value[index], element, at);
      throw new TypeError(`em ${at}: esperava ${element}, veio um buraco`);
    });
  }
  switch (type) {
    case "int":
      if (Number.isInteger(value)) return value;
      break;
    case "float":
      if (typeof value === "number") return value;
      break;
    case "boolean":
      if (typeof value === "boolean") return value;
      break;
    case "string":
      if (typeof value === "string" && value.isWellFormed()) return value;
      break;
    case "void":
      // Em TypeScript, `void` não promete `undefined`: diz que quem chama não
      // deve usar o valor.
      return undefined;
  }
  const where = path === "" ? "" : `em ${path}: `;
  throw new TypeError(`${where}esperava ${type}, veio ${show(value)}`);
}

// Um valor qualquer em pouco texto, sem executar código dele.
function show(value) {
  return inspect(value, {
    depth: 1,
    breakLength: Infinity,
    customInspect: false,
    maxArrayLength: 5,
    maxStringLength: 100,
  });
}

// A recursão do programa usa a pilha do motor. O erro de estouro não diz a
// função do Dormant, mas a pilha diz: os nomes gerados começam com `$$`.
function withoutOverflow(run) {
  try {
    return run();
  } catch (err) {
    if (!(err instanceof RangeError && /call stack/i.test(err.message))) throw err;
    const [, caller = "?"] = /\$\$(\w+)/.exec(err.stack) ?? [];
    throw new RuntimeError(caller, "chamadas aninhadas demais");
  }
}

// O maior atraso que o `setTimeout` aceita; acima dele, dispara na hora.
const MAX_TIMEOUT_MS = 2 ** 31 - 1;

// Espera em fatias, até o relógio chegar a `wakeAt`.
async function sleepUntil(wakeAt) {
  for (let left = wakeAt - Date.now(); left > 0; left = wakeAt - Date.now()) {
    await new Promise((resolve) => setTimeout(resolve, Math.min(left, MAX_TIMEOUT_MS)));
  }
}

function readArgs(name, { params }, text) {
  let json;
  try {
    json = JSON.parse(text);
  } catch (err) {
    throw new UsageError(`\`--args\` não é um array JSON: ${err.message}`);
  }
  if (!Array.isArray(json)) throw new UsageError(`\`--args\` não é um array JSON: ${text}`);
  if (json.length !== params.length) {
    throw new UsageError(
      `\`${name}\` espera ${params.length} argumento(s), e \`--args\` tem ${json.length}`,
    );
  }
  const vars = params.map(({ name: param, type }, index) => {
    try {
      return [param, decode(json[index], type)];
    } catch (err) {
      throw new UsageError(`argumento ${index + 1} (\`${param}\`): ${err.message}`);
    }
  });
  return Object.fromEntries(vars);
}

// ---------------------------------------------------------------------------
// O Checkpoint.

// O texto do Checkpoint de uma ação da máquina de estados.
function writeCheckpoint(name, workflow, action, timeScale) {
  let pending;
  switch (action.kind) {
    case "step":
      pending = { kind: "step", name: action.name, args: action.args.map(encode) };
      break;
    case "sleep":
      pending = { kind: "sleep", wakeAt: encode(Date.now() + action.durationMs / timeScale) };
      break;
    case "done":
      pending = { kind: "done", result: encode(action.result) };
      break;
  }
  const { suspensionId = null, vars = {} } = action;
  const checkpoint = {
    workflow: name,
    suspensionId,
    stackMapHash: workflow.points[suspensionId]?.stackMapHash ?? null,
    vars: Object.fromEntries(Object.entries(vars).map(([key, value]) => [key, encode(value)])),
    pending,
  };
  return `${JSON.stringify(checkpoint, null, 2)}\n`;
}

// Lê um Checkpoint: o que falta fazer (`pending`) e, se a execução não acabou,
// o estado e as variáveis com que a máquina continua. Tudo é conferido contra
// o Stack map do código atual, porque o arquivo pode ser de outra versão do
// programa ou ter sido alterado.
function readCheckpoint(program, name, text) {
  let json;
  try {
    json = JSON.parse(text);
  } catch (err) {
    throw new CheckpointError(`o arquivo não é um Checkpoint: ${err.message}`);
  }
  if (typeof json?.workflow !== "string" || !isObject(json.pending)) {
    throw new CheckpointError(
      "o arquivo não é um Checkpoint: faltam os campos `workflow` e `pending`",
    );
  }
  if (json.workflow !== name) {
    throw new CheckpointError(`o Checkpoint é do Workflow \`${json.workflow}\`, e não de \`${name}\``);
  }

  const workflow = ownValue(program.workflows, name);
  if (workflow === undefined) {
    throw new CheckpointError(
      `o Checkpoint é do Workflow \`${name}\`, que não existe nesta versão do programa`,
    );
  }
  const { suspensionId: id, pending } = json;
  if (pending.kind === "done") {
    // A execução acabou, talvez em outra versão do programa, com outro tipo de
    // retorno. Quem reabre recebe o valor como foi gravado.
    const result = readField(pending.result, decodeAny, "pending.result");
    return { pending: { kind: "done", result } };
  }

  if (!Number.isInteger(id)) {
    throw corrupted("suspensionId", "esperava o número de um Ponto de suspensão");
  }
  const point = ownValue(workflow.points, id);
  if (point === undefined) {
    throw new CheckpointError(
      `o Checkpoint é do ponto #${id} de \`${name}\`, que não existe nesta versão do programa`,
    );
  }
  if (json.stackMapHash !== point.stackMapHash) {
    throw new CheckpointError(
      `o Checkpoint é de outra versão do programa: o Stack map do ponto #${id} de \`${name}\` mudou`,
    );
  }
  const vars = readVars(json.vars, point.vars);
  return { state: point.state, vars, pending: readPending(pending, point, program.steps) };
}

// Confere que há exatamente as variáveis do Stack map, cada uma do seu tipo.
function readVars(json, types) {
  if (!isObject(json)) throw corrupted("vars", "esperava um objeto");
  const unknown = Object.keys(json).find((key) => !Object.hasOwn(types, key));
  if (unknown !== undefined) {
    throw corrupted("vars", `a variável \`${unknown}\` não está no Stack map`);
  }
  const vars = Object.entries(types).map(([key, type]) => {
    if (!Object.hasOwn(json, key)) throw corrupted("vars", `falta a variável \`${key}\``);
    return [key, readField(json[key], ofType(type), `vars.${key}`)];
  });
  return Object.fromEntries(vars);
}

function readPending(json, point, steps) {
  const kind = point.step === null ? "sleep" : "step";
  if (json.kind !== kind) {
    throw corrupted("pending.kind", `esperava "${kind}", veio ${JSON.stringify(json.kind)}`);
  }
  if (kind === "sleep") {
    return { kind, wakeAt: readField(json.wakeAt, ofType("float"), "pending.wakeAt") };
  }

  if (json.name !== point.step) {
    throw corrupted("pending.name", `esperava "${point.step}", veio ${JSON.stringify(json.name)}`);
  }
  const { params } = steps[point.step];
  if (!Array.isArray(json.args) || json.args.length !== params.length) {
    throw corrupted("pending.args", `esperava uma lista com ${params.length} argumento(s)`);
  }
  const args = params.map((type, index) =>
    readField(json.args[index], ofType(type), `pending.args[${index}]`),
  );
  return { kind, name: json.name, args };
}

// Lê um campo com `read`, que lança um erro se o valor não serve.
function readField(json, read, field) {
  if (json === undefined) throw corrupted(field, "o campo falta");
  try {
    return read(json);
  } catch (err) {
    throw corrupted(field, err.message);
  }
}

function ofType(type) {
  return (json) => decode(json, type);
}

function corrupted(field, message) {
  return new CheckpointError(`o Checkpoint está corrompido: \`${field}\`: ${message}`);
}

function isObject(json) {
  return typeof json === "object" && json !== null && !Array.isArray(json);
}

// `object[key]`, sem alcançar o que todo objeto herda (`toString`).
function ownValue(object, key) {
  return Object.hasOwn(object, key) ? object[key] : undefined;
}

// O arquivo que `path` indica, seguindo os links simbólicos. O último pode
// apontar para um arquivo que ainda não existe, e o `realpath` não o segue.
//
// Quem resolve o caminho é o sistema: o `path.resolve` e o `realpathSync` sem
// `native` apagam `link/..` do texto, e o `..` sobe a partir do alvo do link.
function linkTarget(path) {
  try {
    return fs.realpathSync.native(path);
  } catch (err) {
    if (err.code !== "ENOENT") throw err;
    const link = fs.lstatSync(path, { throwIfNoEntry: false });
    if (!link?.isSymbolicLink()) return path;
    const target = fs.readlinkSync(path);
    if (isAbsolute(target)) return linkTarget(target);
    return linkTarget(`${fs.realpathSync.native(dirname(path))}/${target}`);
  }
}

// Guarda o Checkpoint num arquivo. Se `path` é um link simbólico, o Checkpoint
// é o alvo dele. Se é relativo, vale a partir de `directory`.
export function fileStore(path, directory = process.cwd()) {
  // Um Step externo pode trocar o diretório do processo, e o Checkpoint não
  // pode mudar de lugar no meio da execução. O texto é só emendado, porque o
  // `path.resolve` apagaria `link/..` (ver `linkTarget`).
  const file = isAbsolute(path) ? path : `${directory}/${path}`;
  return {
    load() {
      let bytes;
      try {
        bytes = fs.readFileSync(file);
      } catch (err) {
        if (err.code === "ENOENT" && fs.existsSync(dirname(linkTarget(file)))) return null;
        throw new UsageError(`${path}: não consegui abrir o Checkpoint: ${err.message}`);
      }
      // Lido direto como texto, um byte estragado viraria `\ufffd`, e a
      // execução seguiria com um valor que o programa nunca produziu.
      try {
        return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
      } catch {
        throw new CheckpointError("o arquivo não é um Checkpoint: não está em UTF-8");
      }
    },
    // Escreve num arquivo ao lado e o renomeia, o que o sistema faz de uma vez
    // só: quem abrir `path` encontra o Checkpoint antigo ou o novo, nunca um
    // pedaço. O `flush` garante que o conteúdo chega ao disco antes do nome.
    // Se a máquina cair e perder só a troca de nome, fica o Checkpoint
    // anterior, e a retomada repete o último Step, como em qualquer queda.
    //
    // O arquivo ao lado fica no diretório do alvo, porque a troca só é atômica
    // dentro de um sistema de arquivos. O nome é sorteado e o `wx` exige que
    // ele não exista: um arquivo de outra pessoa ou de outro processo nunca é
    // tocado.
    save(text) {
      let temporary;
      try {
        const target = linkTarget(file);
        temporary = `${target}.${randomUUID()}.tmp`;
        fs.writeFileSync(temporary, text, { flag: "wx", flush: true });
        fs.renameSync(temporary, target);
      } catch (err) {
        if (temporary !== undefined) removeQuietly(temporary);
        throw new Error(`não consegui gravar o Checkpoint: ${err.message}`);
      }
    },
  };
}

// Apaga um arquivo que talvez exista. Se não der, o erro que importa é o que
// levou a apagá-lo.
function removeQuietly(path) {
  try {
    fs.rmSync(path, { force: true });
  } catch {}
}

// ---------------------------------------------------------------------------
// A CLI dos módulos gerados. As opções e as mensagens são as de `dormant run`
// (`src/cli/run.rs`), com `--checkpoint` no lugar de `--log`.

// O módulo gerado importa o Runtime antes do módulo do usuário, que pode trocar
// o diretório do processo ao ser carregado.
const START_DIRECTORY = process.cwd();

const PROGRAM_ERROR = 1;
const USAGE_ERROR = 2;
const SIMULATED_CRASH = 3;

// Se o módulo em `url` é o programa principal, e não um módulo importado.
export function isEntryPoint(url) {
  const module = fileURLToPath(url);
  const [, script] = process.argv;
  // Em `node -e`, o que vem depois do código é argumento, e não um script.
  const evaluates = process.execArgv.some((arg) => /^(-e|-p|-pe|--eval|--print)(=|$)/.test(arg));
  if (script === undefined || evaluates) return false;
  // O Node aceita o caminho sem a extensão, mas só a acrescenta se não há um
  // arquivo com o nome exato. O caminho do módulo já vem sem links.
  const main = [script, `${script}.js`].find(isFile);
  return main !== undefined && fs.realpathSync(main) === fs.realpathSync(module);
}

function isFile(path) {
  try {
    return fs.statSync(path).isFile();
  } catch {
    return false;
  }
}

// Executa o que a linha de comando pede e encerra o processo.
export async function main(program, url) {
  const file = basename(fileURLToPath(url));
  const code = await runCommand(program, file, process.argv.slice(2));
  // O `exit` derruba o que um Step tenha deixado aberto, mas também cortaria
  // uma saída ainda não escrita.
  for (const stream of [process.stdout, process.stderr]) {
    await new Promise((resolve) => stream.write("", resolve));
  }
  process.exit(code);
}

async function runCommand(program, file, argv) {
  let path;
  try {
    const { checkpoint, ...options } = parseOptions(argv);
    path = checkpoint;
    const store = fileStore(path, START_DIRECTORY);
    const result = await Promise.race([
      execute(program, { ...options, store }),
      stalledStep(store),
    ]);
    console.log(JSON.stringify(encode(result)));
    return 0;
  } catch (err) {
    if (err instanceof UsageError) {
      console.error(err.message);
      console.error(
        `uso: node ${file} --fn <nome> --checkpoint <c.json> [--args '<json>'] ` +
          "[--crash-after <n> | --crash-before <n>] [--time-scale <fator>]",
      );
      return USAGE_ERROR;
    }
    if (err instanceof CheckpointError) {
      console.error(`${file}: ${path}: ${err.message}`);
      return PROGRAM_ERROR;
    }
    console.error(`${file}: ${err.message}`);
    return err instanceof SimulatedCrash ? SIMULATED_CRASH : PROGRAM_ERROR;
  }
}

// Falha se não resta nada em andamento no processo e a execução ainda espera.
// Só um Step externo chega a isso, com uma Promise que ninguém vai resolver: a
// espera de um `sleep` conta como algo em andamento. Sem esta conferência, o
// Node sairia com o código 13 e um aviso que não fala do Step.
async function stalledStep(store) {
  await new Promise((resolve) => process.once("beforeExit", resolve));
  const { pending } = JSON.parse(store.load());
  throw new Error(
    `o Step \`${pending.name}\` não terminou: a Promise que ele devolveu está pendente, e não há ` +
      "mais nada em andamento que possa resolvê-la",
  );
}

const OPTIONS = [
  "--fn",
  "--args",
  "--checkpoint",
  "--time-scale",
  "--crash-after",
  "--crash-before",
];

function parseOptions(argv) {
  const values = new Map();
  for (let i = 0; i < argv.length; i += 2) {
    const [option, value] = argv.slice(i, i + 2);
    if (!OPTIONS.includes(option)) {
      const problem = option.startsWith("--") ? "opção desconhecida" : "argumento inesperado";
      throw new UsageError(`${problem}: \`${option}\``);
    }
    // Uma opção no lugar do valor é um valor esquecido.
    if (value === undefined || value.startsWith("--")) {
      throw new UsageError(`falta o valor de \`${option}\``);
    }
    if (values.has(option)) throw new UsageError(`\`${option}\` repetida`);
    values.set(option, value);
  }

  const after = readCount(values, "--crash-after");
  const before = readCount(values, "--crash-before");
  if (after !== undefined && before !== undefined) {
    throw new UsageError("`--crash-after` e `--crash-before` não podem ser usadas juntas");
  }
  let crash = null;
  if (after !== undefined) crash = { when: "after", n: after };
  if (before !== undefined) crash = { when: "before", n: before };
  for (const option of ["--fn", "--checkpoint"]) {
    if (!values.has(option)) throw new UsageError(`falta \`${option}\``);
  }
  return {
    workflow: values.get("--fn"),
    args: values.get("--args"),
    checkpoint: values.get("--checkpoint"),
    timeScale: readScale(values.get("--time-scale") ?? "1"),
    crash,
  };
}

// Um inteiro maior ou igual a 1, escrito só com dígitos.
function readCount(values, option) {
  const text = values.get(option);
  if (text === undefined) return undefined;
  if (/^\d+$/.test(text) && Number(text) >= 1) return Number(text);
  throw new UsageError(`\`${option}\` precisa ser um inteiro maior ou igual a 1, veio \`${text}\``);
}

// Um decimal finito maior que 0. O `Number` sozinho aceitaria também `0x10`,
// espaços e o texto vazio.
function readScale(text) {
  const scale = Number(text);
  if (/^\+?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(text) && scale > 0 && scale < Infinity) {
    return scale;
  }
  throw new UsageError(`\`--time-scale\` precisa ser um número maior que 0, veio \`${text}\``);
}
