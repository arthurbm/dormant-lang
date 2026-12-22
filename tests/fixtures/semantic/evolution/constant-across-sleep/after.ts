// A mesma cobrança de before.ts, com outro preço. O Stack map é o mesmo, e uma
// execução em andamento retoma com o preço novo.
async function cobrarPreco(pedido: int, preco: int): Promise<int> {
  "use step";
  console.log("cobrado: " + preco);
  return preco;
}

export async function cobrar(pedido: int): Promise<boolean> {
  "use workflow";
  const preco = 700;
  const pago = await cobrarPreco(pedido, preco);
  await sleep(3 * DIA);
  return pago === preco;
}
