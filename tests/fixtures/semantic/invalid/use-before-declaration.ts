// O `total` de dentro do `if` cobre o de fora desde a chave do bloco.
function cobrar(valor: int): int {
  const total = valor;
  if (valor > 0) {
    const dobro = total * 2;
    const total = 0;
    return dobro + total;
  }
  return total;
}
