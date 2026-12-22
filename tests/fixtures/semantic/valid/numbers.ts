// Números, strings e listas: as regras de tipo que diferem do que o texto
// sugere à primeira vista.

function media(xs: float[], n: int): float {
  let soma: float = 0; // `int` promovido para `float`
  let i = 0;
  while (i < n) {
    soma = soma + xs[i];
    i = i + 1;
  }
  return soma / n; // `/` sempre dá `float`
}

function metade(n: int): int {
  return idiv(n, 2); // trunca em direção a zero
}

function resumo(nome: string, nota: float, aprovado: boolean): string {
  return nome + ": " + nota + " (" + aprovado + ")";
}

function vazias(): int[][] {
  const linhas: int[][] = [[], [1, 2], []];
  if (linhas[1][0] === 1) {
    return linhas;
  }
  return [];
}

async function registrar(linha: string): Promise<void> {
  "use step";
  console.log(linha, vazias());
}

export async function avaliar(aluno: string, bonus: int): Promise<float> {
  "use workflow";
  const notas = [7, 8.5, 9]; // mistura vira float[]
  const nota = media(notas, 3) + bonus;
  await registrar(resumo(aluno, nota, nota >= 7));
  await registrar("metade do bônus: " + metade(bonus) + ", resto " + bonus % 2);
  return nota;
}
