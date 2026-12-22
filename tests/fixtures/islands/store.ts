// Um arquivo misto: Steps em TypeScript livre e Workflows em Dormant.
//
// As declarações do prelúdio valem só para o `tsc`; o Workflow não roda como
// TypeScript, e sim no módulo que o Dormant gera.
import { appendFileSync } from "node:fs";
import { setTimeout as esperar } from "node:timers/promises";

type int = number;
type float = number;
declare function sleep(ms: int): Promise<void>;
declare const DIA: int;

interface Produto {
  nome: string;
  precos: { centavos: number; moeda: "BRL" | "USD" }[];
}

class Catalogo<T extends { nome: string }> {
  #itens = new Map<string, T>();

  com(item: T): this {
    this.#itens.set(item.nome, item);
    return this;
  }

  buscar(nome: string): T | undefined {
    return this.#itens.get(nome);
  }
}

const catalogo = new Catalogo<Produto>()
  .com({ nome: "livro", precos: [{ centavos: 4200, moeda: "BRL" }, { centavos: 800, moeda: "USD" }] })
  .com({ nome: "caneta", precos: [{ centavos: 350, moeda: "BRL" }] });

/* Um efeito visível de fora: uma linha por chamada. "use step"; } */
const registrar = (evento: string): void => {
  const arquivo = process.env["LOJA_DIARIO"];
  if (arquivo) appendFileSync(arquivo, `${evento}\n`);
};

export async function cotar(nomes: string[]): Promise<int[]> {
  "use step";
  await esperar(1);
  registrar(`cotar ${nomes.map((nome) => `"${nome}"`).join(", ")}`);
  const centavos = nomes.map((nome) => {
    const produto = catalogo.buscar(nome);
    if (!produto) throw new Error(`não há "${nome}" no catálogo {${nomes.length}}`);
    return produto.precos.find(({ moeda }) => moeda === "BRL")!.centavos;
  });
  nomes.length = 0; // a lista é do Step, e mudá-la não afeta o Workflow
  return centavos;
}

export async function comprar(nomes: string[]): Promise<string> {
  "use workflow";
  const precos = await cotar(nomes);
  const total = precos[0] + precos[1];
  await sleep(3 * DIA);
  const reserva = await reservar(nomes, total / 100);
  await avisar(reserva);
  return reserva + ": " + total;
}

export async function reservar(nomes: string[], valor: float): Promise<string> {
  "use step";
  registrar(`reservar ${nomes.join("+")} ${valor.toFixed(2)}`);
  return `R-${nomes.length}`;
}

export async function avisar(reserva: string): Promise<void> {
  "use step";
  registrar(`avisar ${reserva}`);
}

async function nada(): Promise<void> {
  "use workflow";
}

export default { registrar, nada };
