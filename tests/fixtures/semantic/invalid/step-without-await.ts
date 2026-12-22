// Sem `await`, `valor` seria uma Promise.
async function buscar(): Promise<int> {
  "use step";
  return 1;
}

export async function principal(): Promise<void> {
  "use workflow";
  const valor = buscar();
}
