// Um Step não chama outro.
async function buscar(): Promise<int> {
  "use step";
  return 1;
}

async function buscarDuasVezes(): Promise<int> {
  "use step";
  return buscar();
}
