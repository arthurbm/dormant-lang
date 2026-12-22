// A cobrança de docs/design.md (seção 2), com o total calculado antes da
// espera: no `sleep`, `pedido` e `total` estão vivas.

async function buscarValor(pedido: int): Promise<int> {
  "use step";
  console.log("buscando o valor do pedido", pedido);
  return pedido * 100;
}

async function enviarCobranca(pedido: int, total: int): Promise<boolean> {
  "use step";
  console.log("cobrando", total, "do pedido", pedido);
  return total > 0;
}

export async function cobrar(pedido: int): Promise<string> {
  "use workflow";
  const valor = await buscarValor(pedido);
  const total = valor + 500;
  await sleep(3 * DIA);
  const ok = await enviarCobranca(pedido, total);
  if (ok) {
    return "cobrado";
  }
  return "falhou";
}
