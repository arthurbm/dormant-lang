// O Workflow chega a console.log através de duas auxiliares.
function imprimir(texto: string): void {
  console.log(texto);
}

function avisar(texto: string): void {
  imprimir("aviso: " + texto);
}

export async function principal(): Promise<void> {
  "use workflow";
  avisar("oi");
}
