// `Promise` não é tipo de valor.
async function buscar(): Promise<int> {
  "use step";
  return 1;
}

export async function principal(): Promise<void> {
  "use workflow";
  const pendente: Promise<int> = buscar();
}
