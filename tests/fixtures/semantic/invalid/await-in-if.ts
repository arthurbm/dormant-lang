// Na v1, `await` só no nível superior do Workflow.
async function lembrar(): Promise<void> {
  "use step";
}

export async function principal(atrasado: boolean): Promise<void> {
  "use workflow";
  if (atrasado) {
    await lembrar();
  }
}
