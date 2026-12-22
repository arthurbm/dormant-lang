// As três classes de pureza e quem pode chamar cada uma.

// Pure: só devolve um valor.
function comTaxa(valor: int): int {
  return valor + 500;
}

// MayTrap: recursão pode não terminar.
function fatorial(n: int): int {
  if (n < 2) {
    return 1;
  }
  return n * fatorial(n - 1);
}

// Impure: chega a console.log através de outra auxiliar.
function imprimir(texto: string): void {
  console.log("[log] " + texto);
}

function imprimirValor(valor: int): void {
  imprimir("valor = " + valor);
}

async function publicar(valor: int): Promise<int> {
  "use step"; // um Step chama auxiliares de qualquer classe
  imprimirValor(comTaxa(valor));
  return valor;
}

export async function calcular(n: int): Promise<int> {
  "use workflow"; // um Workflow, só as que não têm efeito
  let total = comTaxa(fatorial(n));
  total = await publicar(total);
  while (total > 1000) {
    total = total - 1000;
  }
  total = await publicar(total);
  return total;
}

// Um segundo Workflow, sem nenhum Step.
export async function esperar(): Promise<void> {
  "use workflow";
  await sleep(5 * SEGUNDO);
}
