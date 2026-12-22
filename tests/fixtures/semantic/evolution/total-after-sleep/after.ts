// A cobrança de docs/design.md (seção 4.2), com o total calculado depois da
// espera: no `sleep`, `pedido` e `valor` estão vivas. Os Pontos de suspensão
// são os mesmos de before.ts, mas um Checkpoint antigo não tem `valor`.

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
  await sleep(3 * DIA);
  const ok = await enviarCobranca(pedido, valor + 500);
  if (ok) {
    return "cobrado";
  }
  return "falhou";
}
