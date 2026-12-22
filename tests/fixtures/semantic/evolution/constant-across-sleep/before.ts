// Uma constante lida antes e depois da espera. A Propagação de constantes a
// tira do Checkpoint: no `sleep`, só `pago` está viva.
async function cobrarPreco(pedido: int, preco: int): Promise<int> {
  "use step";
  console.log("cobrado: " + preco);
  return preco;
}

export async function cobrar(pedido: int): Promise<boolean> {
  "use workflow";
  const preco = 500;
  const pago = await cobrarPreco(pedido, preco);
  await sleep(3 * DIA);
  return pago === preco;
}
