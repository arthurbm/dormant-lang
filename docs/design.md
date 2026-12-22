---
title: "Dormant: workflows duráveis compilados"
subtitle: "Documento de design"
author: "Arthur Brito"
lang: pt-BR
---

# Dormant: workflows duráveis compilados

> **Documento de design.** Descreve a linguagem, a tese e a arquitetura, e é atualizado conforme a implementação avança. Projeto desenvolvido na disciplina de Construção de Compiladores (CIn-UFPE, 2026.2); o plano de marcos está em `roadmap.md`.
>
> **Autor:** Arthur Brito

## 1. Resumo

O **Dormant** é um subconjunto sintático de TypeScript com semântica estendida para **workflows duráveis**: funções que podem pausar por horas ou dias e retomar exatamente de onde pararam, mesmo depois que o processo reinicia.

A proposta é que **o compilador transforme código escrito de forma linear em uma máquina de estados retomável**, usando análise de variáveis vivas sobre código de três endereços (TAC) para persistir apenas o estado necessário em cada pausa. O projeto percorre todas as etapas de um compilador:

- parser (com parser combinators, na biblioteca `nom`);
- verificação de tipos;
- interpretação, com retomada por *replay*;
- representação intermediária;
- otimizações;
- geração de código, com retomada por *snapshot*.

As mesmas análises permitem ao compilador duas coisas que os sistemas de *replay* não fazem: avisar, antes do deploy, quando uma mudança no código impede retomar execuções em andamento, e listar os Steps (os efeitos) que cada Workflow pode causar antes de executá-lo.

## 2. Motivação

Trabalho como engenheiro de IA sênior na Trilha, onde lido diariamente com **workflows duráveis**, tanto em pipelines de processamento de dados quanto em agentes de IA generativa. Um workflow durável é uma função cuja execução precisa sobreviver a falhas: um processo que reinicia, um deploy no meio da execução, uma espera de três dias por um evento externo. Exemplos:

- um pipeline que dispara um agente de IA por documento, espera revisão humana dos casos duvidosos e consolida o resultado;
- um pipeline que processa milhares de lotes;
- uma cobrança que espera o pagamento por dias antes de mandar um lembrete.

Sistemas como **Temporal**, **Vercel Workflow**, **Cloudflare Workflows** e **Restate** resolvem esse problema em produção. Quis estudá-lo pelo lado do compilador: *o que um compilador consegue fazer por um workflow durável que uma biblioteca não consegue?*

Um workflow em Dormant é TypeScript comum, marcado com diretivas (como no Vercel Workflow):

```ts
async function buscarValor(pedido: int): Promise<int> {
  "use step";            // step: única forma de causar efeitos colaterais
  /* consulta um banco ou uma API */
}

async function enviarCobranca(pedido: int, total: int): Promise<boolean> {
  "use step";
  /* chama o gateway de pagamento */
}

export async function cobrar(pedido: int): Promise<string> {
  "use workflow";        // workflow: execução que sobrevive a reinícios
  const valor = await buscarValor(pedido);
  const total = valor + 500;
  await sleep(3 * DIA);  // pode pausar por dias; o processo pode morrer aqui
  const ok = await enviarCobranca(pedido, total);
  if (ok) { return "cobrado"; }
  return "falhou";
}
```

## 3. O problema central: como retomar?

Se o processo morre durante o `sleep`, como continuar a partir da linha seguinte? Existem duas estratégias.

### 3.1 Replay: reexecutar desde o início

O runtime guarda um **log** com o resultado de cada step concluído. Ao retomar, **executa o workflow novamente desde o início**: cada step já registrado devolve o resultado do log em vez de executar de novo.

```mermaid
sequenceDiagram
    participant R as Runtime
    participant W as Workflow
    participant L as Log de eventos
    Note over R,W: o processo reiniciou durante o sleep
    R->>W: executa cobrar(42) desde o início
    W->>L: buscarValor(42) já executou?
    L-->>W: sim, resultado 1000 (step não é chamado)
    W->>W: total = 1000 + 500
    W->>L: sleep já terminou?
    L-->>W: sim
    W->>R: executa enviarCobranca(42, 1500) de verdade
```

É a estratégia do Temporal, do Vercel Workflow, do Cloudflare Workflows, do Restate e do Effect Workflow. Ela tem uma exigência forte: **o código do workflow precisa ser determinístico**. Se o replay seguir outro caminho (por causa de `Math.random()`, `Date.now()` ou de uma mudança no código), o histórico deixa de corresponder à execução. Por isso o Vercel Workflow executa os workflows numa VM com `Math.random()` e `Date.now()` controlados, e o Temporal acusa erros de não-determinismo.

### 3.2 Snapshot: salvar o estado e continuar dali

O runtime salva **em que ponto a execução parou** e **as variáveis ainda necessárias**. Ao retomar, carrega esse estado e segue em frente. Nada é reexecutado.

```mermaid
sequenceDiagram
    participant R as Runtime
    participant S as Armazenamento
    participant W as Workflow compilado
    Note over R,W: o processo reiniciou durante o sleep
    R->>S: carrega o estado salvo
    S-->>R: estado s2, pedido = 42, total = 1500
    R->>W: retoma diretamente no estado s2
    W->>R: executa enviarCobranca(42, 1500)
```

### 3.3 Comparação

| | **Replay** | **Snapshot** |
|---|---|---|
| Mudar o código com execuções em andamento | O código novo precisa reproduzir o histórico gravado pelo antigo: fixar cada execução na versão que a iniciou ou acumular *patches*; um erro só aparece na retomada | **O Checkpoint é dado**: o código novo só precisa saber continuar de cada estado com aquelas variáveis, e uma mudança incompatível é detectável em compilação (Seção 4.2) |
| Determinismo do workflow | Obrigatório (o Vercel Workflow e o Code Mode do pi-durable o impõem com uma VM controlada) | **Não é exigido** no corpo do Workflow; em ambas as estratégias a garantia de execução dos Steps é *pelo menos uma vez* (*at-least-once*), pois uma falha entre o efeito externo e a gravação durável repete o Step |
| Workflows que nunca terminam (um laço com `sleep`) | O histórico cresce sem limite e exige um recomeço explícito (ex.: *Continue-As-New* no Temporal) | Cada volta sobrescreve o Checkpoint |
| Resultados grandes de Steps | Ficam no log e são recarregados em toda retomada | Saem do estado assim que deixam de estar vivos |
| Custo de retomar | Cresce com o histórico, mas costuma ser pequeno perto da espera pelos Steps | Constante: carregar o Checkpoint |
| Liberdade do código | **Total**: qualquer construção da linguagem | **Restrita**: o que está vivo numa pausa precisa ser serializável |
| Observabilidade | **Gratuita**: o histórico é uma trilha de auditoria | Exige registro à parte |
| Onde está a complexidade | No runtime | No **compilador** |

Nenhuma das duas estratégias é melhor em geral: são pontos diferentes de um espaço de projeto. Para um Workflow curto, que termina antes do próximo deploy, a diferença prática é pequena, e o Replay é a escolha sensata: é maduro, dá auditoria de graça e não restringe o código. O custo de reexecutar o histórico, citado com frequência, raramente decide: reexecutar o código de orquestração é barato perto de esperar por chamadas de rede, modelos de IA e `sleep`s.

### 3.4 Quando o Snapshot compensa: execuções que vivem mais que o código

O caso forte a favor do Snapshot não é tamanho nem desempenho. É a **evolução do código**. Muitos Workflows duram mais que o intervalo entre dois deploys: um onboarding com lembretes em D+3 e D+7, uma aprovação humana, uma cobrança mensal, um pipeline de agentes de IA que espera revisão. Cada deploy encontra execuções paradas no meio, que serão retomadas por um código diferente do que as começou.

No Replay, o código novo precisa reproduzir o histórico gravado pelo antigo, e as saídas conhecidas são caras:

- **Fixar a execução na versão antiga.** No Vercel Workflow, "Workflow runs are pinned to the deployment that starts them". Para um Workflow de semanas, isso significa manter deployments antigos vivos por semanas. Fora da Vercel é pior: a documentação do World de Postgres admite que o roteamento entre versões incompatíveis "remain unimplemented" ([`vercel-workflow-worlds.md`](research/vercel-workflow-worlds.md), seção 4).
- ***Patching*.** O Temporal oferece `patched()`/`getVersion`: o código ganha desvios do tipo "se esta execução começou na versão antiga, faça assim", que se acumulam e só podem sair quando a última execução antiga terminar.
- **Erro tardio.** Um patch errado só aparece na retomada, como divergência do Replay (`ReplayDivergenceError` no Vercel Workflow).

**Quebrar um Workflow longo em vários menores é a saída usual, e é um Snapshot escrito à mão.** O *Continue-As-New* do Temporal e o padrão "self-upgrading" do Vercel Workflow encerram a execução e começam outra, passando adiante um estado escolhido pelo programador. A própria documentação do Vercel diz que "the serialized `state` is the migration boundary between versions". Ou seja: quando o Replay dói, os sistemas de Replay recorrem a fronteiras de estado explícitas, feitas à mão. O Dormant gera essas fronteiras em todo Ponto de suspensão e verifica, em compilação, se uma nova versão ainda consegue retomar as execuções em andamento (Seção 4.2).

Os outros casos da tabela são reais, porém secundários:

- **Workflows que nunca terminam**, como uma assinatura que cobra todo mês para sempre. Não é que sejam grandes: eles não acabam, e no Replay o histórico cresce sem limite. Na v1 este caso fica de fora, porque exige `await` dentro de laços ([ADR 0004](adr/0004-v1-scope-cuts.md)).
- **Resultados grandes de Steps.** Uma resposta de modelo de IA de centenas de kilobytes, da qual o Workflow extrai um campo, fica no log do Replay para sempre. No Snapshot, ela sai do Checkpoint assim que deixa de estar viva.
- **Inspecionar e corrigir uma execução travada.** O Checkpoint é legível ("estado s2, `total` = 1500") e pode ser corrigido à mão. No Replay, o estado é implícito, e saber quanto vale `total` exige reexecutar.

O Snapshot também não torna o versionamento trivial. Se uma mudança insere um Ponto de suspensão no meio do Workflow, decidir em que estado novo cada execução antiga continua exige uma decisão humana, uma **Migração**. O ganho é que o problema fica explícito e é detectado em compilação, em vez de estourar na retomada.

## 4. Panorama e posicionamento

O **pi-durable** (Earendil, lançado com o Pi 1.0 em outubro de 2026) usa snapshot nas suas *tasks*: em vez de reexecutar código, grava a cada passo um checkpoint com a fase atual e os dados necessários, e ao retomar chama diretamente a fase registrada, sem exigir determinismo. O custo é que o programador precisa **escrever a máquina de estados à mão**: dividir a tarefa em fases nomeadas e decidir o que vai em cada checkpoint. Esquecer uma variável no checkpoint gera um erro que só aparece depois de uma retomada; salvar demais encarece o armazenamento e as migrações.

| | **Código linear** (fácil de escrever) | **Máquina de estados à mão** |
|---|---|---|
| **Replay** | Temporal, Vercel Workflow, Cloudflare Workflows, Restate, Effect Workflow; Code Mode do pi-durable | — |
| **Snapshot** | **Dormant: o compilador gera a máquina de estados** | tasks do pi-durable |

Desde a versão 1.2.0, o pi-durable também oferece um *Code Mode* durável: scripts lineares numa VM QuickJS, retomados por **replay** com determinismo imposto pela própria VM (relógio virtual, *seed* fixa). Ou seja, no pi-durable o replay aparece justamente no componente cujo estado fica dentro de uma VM opaca, enquanto as tasks, de estado explícito, usam checkpoint. Um compilador que conhece o programa e calcula as variáveis vivas consegue produzir esse estado explícito também para código linear.

O Vercel Workflow também tem, desde a versão 5.0, um caminho **híbrido experimental**: com o motor QuickJS, depois de muitos eventos, ele grava um snapshot da memória inteira da VM e, ao retomar, restaura a VM e faz replay só dos eventos posteriores. Esse snapshot é uma otimização, não a fonte da verdade (o log continua sendo), é opaco, só pode ser restaurado pelo mesmo build do motor e precisa ser criptografado, porque contém código e estado executável. O snapshot do Dormant é de outra natureza: gerado pelo compilador, contém só as variáveis vivas, é dado inspecionável e versionável, e é o próprio mecanismo de retomada.

O compilador de C# já faz uma transformação parecida com `async`/`await`: transforma o método numa máquina de estados e move para o objeto de estado apenas as variáveis locais que atravessam um `await`, decididas por análise de fluxo de dados. Mas essa máquina vive só em memória. O Dormant leva a mesma ideia para estados **persistidos**.

### 4.1 O que só um compilador consegue

Uma biblioteca só consegue fazer snapshot se o programador escrever a máquina de estados; **uma linguagem consegue fazê-lo a partir de código linear**, porque o compilador:

1. **enxerga a função inteira** e pode dividi-la em estados em cada Ponto de suspensão;
2. **calcula as variáveis vivas** (*liveness*) em cada ponto e salva exatamente o necessário;
3. **verifica estaticamente** que tudo o que é salvo é serializável e que efeitos colaterais só ocorrem em Steps: regras que os sistemas de Replay só conseguem impor em tempo de execução;
4. **compara versões do Workflow** e avisa, antes do deploy, quando uma mudança impede retomar as execuções em andamento (Seção 4.2);
5. **lista os Steps que cada Workflow pode chamar**, que são também os efeitos que ele pode causar, antes de executá-lo (Seção 4.3).

Os itens 4 e 5 reaproveitam análises que o compilador já faz por causa dos itens 1 a 3: a liveness e a regra de que efeitos só ocorrem em Steps.

### 4.2 Compatibilidade entre versões

O **Stack map** de um Workflow descreve, para cada Ponto de suspensão, quais variáveis estão vivas e com que tipos (além da assinatura do Step esperado). É a especificação do que um Checkpoint daquele ponto contém. Uma execução parada num Ponto de suspensão pode ser retomada por uma nova versão do Workflow se, naquele ponto, as duas versões têm o mesmo Stack map. O que vem depois do ponto pode mudar livremente, pois o código novo só recebe as variáveis salvas.

O exemplo da Seção 2 mostra o erro que esse diagnóstico pega. Suponha que uma nova versão de `cobrar` passe a calcular o total só depois da espera:

```ts
  const valor = await buscarValor(pedido);
  await sleep(3 * DIA);
  const ok = await enviarCobranca(pedido, valor + 500);   // novo: total calculado depois do sleep
```

Agora `valor` está viva no `sleep`, mas os Checkpoints gravados pela versão antiga nesse ponto contêm só `pedido` e `total`. Uma execução que estava dormindo retomaria sem `valor`. No pi-durable, que pede o checkpoint escrito à mão, esse é justamente o erro que só aparece depois de uma retomada. No Dormant, o compilador o aponta na hora:

- junto com o JavaScript, o compilador emite em `<arquivo>.metadata.json` o Stack map de cada Workflow, que fica versionado no repositório com o código;
- ao recompilar, `dormant compat` compara o Stack map novo com o anterior por Ponto de suspensão (`suspensionId`) e aponta quais pontos antigos ficaram incompatíveis e por quê (uma variável viva entrou ou saiu, um tipo ou assinatura de Step mudou, ou um ponto antigo foi removido); pontos extras adicionados apenas no fim ou Workflows novos geram aviso não bloqueante;
- o Runtime grava no Checkpoint o `suspensionId` estável e o `stackMapHash` daquele ponto; se o hash não bater com o do código atual, recusa a retomada com um diagnóstico em vez de seguir com estado errado, como o Code Mode do pi-durable recusa um Replay quando a versão muda.

Na v1, a comparação é simples porque `await` só aparece no nível de comando do Workflow: os Pontos de suspensão formam uma sequência, e cada um é identificado pela posição e pelo que espera (qual Step, ou `sleep`). A v1 só **detecta** a incompatibilidade. Escrever a **Migração** que converte os Checkpoints antigos fica para depois ([ADR 0004](adr/0004-v1-scope-cuts.md)).

### 4.3 Effect set

Como efeitos colaterais só ocorrem em Steps (regra 1 da Seção 6.2), o conjunto de Steps que um Workflow pode chamar é também o conjunto de efeitos latentes que ele pode causar (na linha de *Type and Effect Systems*). O compilador emite esse conjunto, o **Effect set**, em `<arquivo>.metadata.json` junto com o código gerado.

O Effect set é calculado em duas etapas, uma em cada Entrega:

- **Verificador de tipos (Entrega 3):** uma versão conservadora, com todos os Steps chamados no corpo do Workflow.
- **Compilador (Entrega 4):** depois da propagação de constantes, do dobramento de desvios e da remoção de blocos inalcançáveis sobre o TAC, o Effect set é recalculado sobre os `StepCall` alcançáveis, e as chamadas que se provaram inalcançáveis saem dele.

```ts
export async function cobrar(pedido: int): Promise<string> {
  "use workflow";
  const SIMULAR = true;
  const valor = await buscarValor(pedido);
  if (SIMULAR) { return "simulado"; }
  const ok = await enviarCobranca(pedido, valor);   // inalcançável
  ...
}
```

O verificador lista `buscarValor` e `enviarCobranca`. Depois da propagação de constantes, o compilador sabe que o `if` sempre retorna, remove os blocos que ficaram inalcançáveis, e o Effect set final fica só com `buscarValor`.

O uso pretendido é a **aprovação antes de executar**. A tendência de 2025 e 2026 é que agentes de IA escrevam código para chamar ferramentas, em vez de chamá-las uma a uma (Code Mode da Cloudflare; "code execution with MCP" da Anthropic). Quando o código de orquestração é escrito por um modelo, uma pessoa ou um sistema hospedeiro pode revisar o Effect set e aprovar o Workflow uma vez, antes de rodar. Hoje, o Code Mode da Cloudflare pausa a execução a cada ferramenta marcada com `requiresApproval` e a retoma "through replay" ([`alternative-theses.md`](research/alternative-theses.md), tese F).

O Effect set é uma aproximação conservadora: um Step que está nele pode nunca ser chamado, mas um Step que não está nele nunca é. Na v1 ele lista só *quais* Steps; não diz nada sobre os argumentos.

### 4.4 Resumo

Em uma frase: *a ergonomia do Vercel Workflow (código linear) com a semântica do pi-durable (snapshot), e o compilador fazendo a ponte, inclusive entre versões do código.*

**Fronteira com a durabilidade de agentes.** O Dormant não substitui a durabilidade do *loop* de um agente de IA (modelo → ferramenta → modelo). Ali o estado vivo já é dado serializado, a própria conversa, e ferramentas como o OpenCode 2 o tornam durável gravando o histórico num log de eventos e relendo-o ao retomar, sem análise de variáveis. O Dormant torna durável o **código que orquestra** agentes e etapas, cujo estado vive em variáveis locais (índices de laço, acumuladores, decisões de desvio, aprovações) e precisa ser descoberto pelo compilador. Quando esse código é escrito por um modelo, o Effect set diz o que ele pode fazer antes de ele rodar.

## 5. Como o compilador faz isso

No exemplo da Seção 2, os pontos de suspensão são as chamadas de step e o `sleep`. A análise de *liveness* responde, para cada ponto, quais variáveis **ainda podem ser lidas depois dele**:

| Ponto de suspensão | Variáveis vivas (salvas) | Não salvas |
|---|---|---|
| `await buscarValor(pedido)` | `pedido` | — |
| `await sleep(3 * DIA)` | `pedido`, `total` | `valor` (não é mais lida) |
| `await enviarCobranca(pedido, total)` | — | `pedido`, `total` |

A função vira uma máquina de estados em que cada transição atravessa um ponto de suspensão e persiste apenas as variáveis vivas:

```mermaid
flowchart LR
    s0(("s0")) -->|"step buscarValor<br/>salva: pedido"| s1(("s1"))
    s1 -->|"sleep 3 dias<br/>salva: pedido, total"| s2(("s2"))
    s2 -->|"step enviarCobranca<br/>salva: nada"| s3(("s3"))
    s3 --> fim(["retorna"])
```

Um esboço **ilustrativo** dessa máquina, com uma fase por estado (no estilo das *tasks* do pi-durable). O código gerado tem outra forma, descrita nas Seções 5.1 e 7.6:

```js
export const cobrar = workflow({
  s0: ({ pedido }) =>
    callStep("buscarValor", [pedido], { next: "s1", save: { pedido } }),
  s1: ({ pedido }, valor) => {
    const total = valor + 500;
    return sleepFor(3 * DIA, { next: "s2", save: { pedido, total } });
  },
  s2: ({ pedido, total }) =>
    callStep("enviarCobranca", [pedido, total], { next: "s3", save: {} }),
  s3: (_, ok) => done(ok ? "cobrado" : "falhou"),
});
```

As otimizações clássicas ganham dois efeitos visíveis: a eliminação de código morto e a propagação de constantes **reduzem o conjunto de variáveis vivas**, e portanto o estado persistido em cada pausa, e **encolhem o Effect set** (Seção 4.3).

Em cada Ponto de suspensão (`x = await f(a)`), o Checkpoint grava tanto as variáveis vivas (`LV_exit \ {x}`, usando o nome original do fonte) quanto a ação pendente (`pending: step { name, args } | sleep { wakeAt } | done { result }`) antes de disparar o efeito externo, garantindo retomada *at-least-once* mesmo se o processo cair com um Step em andamento ([ADR 0006](adr/0006-e3-e4-contracts-and-islands.md)).

### 5.1 O JavaScript é gerado a partir do TAC

O JavaScript é gerado **a partir do TAC, não da AST**. É o que faz um compilador de C, que gera assembly a partir da sua representação intermediária, e o que o MiniC prevê (TAC → RISC-V ou LLVM IR). O `tsc` e o Babel fazem o contrário: geram JavaScript legível direto da AST.

| Compilador | Gera o alvo a partir de | Alvo |
|---|---|---|
| Compilador de C; MiniC (previsto) | IR (no MiniC, o TAC) | assembly, RISC-V, LLVM IR |
| `tsc`, Babel | AST | JavaScript legível |
| **Dormant** | **TAC otimizado** | JavaScript em forma de máquina de estados |

Assim, o código executado é exatamente o que as otimizações e a liveness analisaram. O obstáculo é que o TAC tem **saltos**: instruções como `ifFalse ok goto L5` ("se `ok` for falso, continue no rótulo `L5`"), e o JavaScript não tem `goto`. A saída é um laço com `switch` sobre uma variável de estado, o padrão do regenerator e do transform de geradores do `tsc`: cada rótulo do TAC vira um `case`, e cada salto vira `$state = N` seguido de `continue`. O final de `cobrar`:

```ts
if (ok) { return "cobrado"; }
return "falhou";
```

vira o TAC

```text
L3:
  ifFalse ok goto L5 else L4
L4:
  return "cobrado"
L5:
  return "falhou"
```

e o JavaScript

```js
while (true) {
  switch ($state) {
    case 3:
      $state = $ok_4 ? 4 : 5; continue;
    case 4:
      return { kind: "done", result: "cobrado" };
    case 5:
      return { kind: "done", result: "falhou" };
  }
}
```

O Checkpoint persiste um identificador estável do Ponto de suspensão (`suspensionId`) e o `stackMapHash` daquele ponto, junto com as variáveis vivas e a ação `pending`. Ao retomar, o código gerado traduz `suspensionId` para o `$state` da versão atual e entra no laço com as variáveis lidas do Checkpoint ([ADR 0006](adr/0006-e3-e4-contracts-and-islands.md)). A alternativa, reconstruir `if` e `while` a partir dos saltos para gerar JavaScript legível, exige um algoritmo próprio, como o Relooper do Emscripten (um compilador de LLVM IR para JavaScript).

## 6. A linguagem

Todo compilador envolve três linguagens com papéis diferentes. No Dormant:

| Papel | Linguagem |
|---|---|
| **Fonte** (o que o programador escreve) | Dormant: subconjunto de TypeScript com as diretivas `"use workflow"` / `"use step"` |
| **Implementação** (em que o compilador é escrito) | Rust |
| **Alvo** (o que o compilador gera) | JavaScript: cada Workflow vira uma máquina de estados (um `switch` sobre o estado + Checkpoint com as variáveis vivas), executada por um Runtime mínimo em JavaScript que agenda os `sleep`s e persiste os Checkpoints, independente do motor JavaScript (Node, Deno, Bun) |

Entre a fonte e o alvo fica o TAC: o caminho de compilação é Dormant → AST → `TypedProgram` → TAC → otimizações e liveness → JavaScript. O interpretador não gera código; executa a árvore tipada (`TypedProgram`) diretamente.

| Questão | Definição |
|---|---|
| **Propósito** | Específico: orquestração durável, sobre uma base de propósito geral |
| **Paradigma** | Imperativo |
| **Sistema de tipos** | Estático; anotações obrigatórias em parâmetros e retornos de funções |
| **Inspiração sintática** | TypeScript: todo programa Dormant é TypeScript válido |
| **Tipos básicos** | `int`, `float`, `boolean`, `string` e listas (`int[]`, `string[]`, …) |
| **Comandos** | `let`/`const`, `if`/`else`, `while`, `return`, chamadas; `await` de steps e `sleep` no nível de comando do workflow |
| **Expressões** | Literais, operadores aritméticos, relacionais e lógicos, chamadas de função, literais e indexação de listas |
| **Prelúdio (stdlib)** | `sleep`, `idiv` (divisão inteira), unidades de tempo (`SEGUNDO`, `MINUTO`, `HORA`, `DIA`), `console.log` e declarações de `int`/`float` como aliases de `number` |

### 6.1 Subconjunto sintático, semântica estendida

O Dormant não é um *superset* de TypeScript (isso exigiria implementar a linguagem inteira). É um **subconjunto**: todo programa Dormant é TypeScript válido, mas nem todo TypeScript é Dormant. O que muda é a **semântica**: o mesmo texto, compilado pelo Dormant, se torna durável.

A compatibilidade é buscada em três níveis:

| Nível | Significado | Como é obtido |
|---|---|---|
| **Sintático** | O parser do TypeScript aceita o arquivo | Diretivas são strings; o resto é TypeScript comum |
| **De tipos** | O `tsc` aceita o arquivo sem erros | Prelúdio com `type int = number`, `type float = number`, `sleep`, `idiv` etc. |
| **Semântico** | Sem reinícios, executar como TypeScript comum num motor JavaScript dá o mesmo resultado | Base dos **testes diferenciais** (Seção 9) |

Uma decisão fechada para preservar o terceiro nível envolve a semântica numérica e de operadores. O operador `/` sempre produz `float`, com divisão inteira fornecida por `idiv(a: int, b: int): int` no prelúdio. Valores `int` sofrem promoção implícita para `float` quando um `float` é esperado, o operador `+` aceita concatenação de `string` com escalares (`int`, `float`, `boolean`), e igualdade (`===`/`!==`) entre listas é proibida porque o JavaScript compara referências enquanto o Checkpoint em JSON serializa por valor.

Outras regras existem pelo mesmo motivo, para que um programa aceito não se comporte de outro jeito em JavaScript:

- **Listas são invariantes.** Uma `int[]` não serve onde se espera `float[]`, embora um `int` sirva onde se espera `float`. A exceção aparente é o literal: em `const xs: float[] = [1, 2]` a lista ainda não tem tipo, e cada elemento é promovido. Sem anotação, `[1, 2.5]` é `float[]`, e `[]` é recusada quando nada no contexto diz de que ela é.
- **`<`, `<=`, `>` e `>=` só comparam números.** O JavaScript ordena strings por unidades UTF-16, e o Rust, por bytes UTF-8; as duas ordens discordam fora do plano básico do Unicode.
- **Escapes de string são uma lista fechada:** `\"`, `\\`, `\n`, `\r`, `\t`, `\0` e `\uXXXX`. Um caractere fora do plano básico, como um emoji, pode ser escrito direto ou com o par de *surrogates* (dois `\uXXXX` seguidos). Metade de um par é recusada, porque não existe em UTF-8 e se perderia no Checkpoint.
- **Um nome vale para o bloco inteiro.** Em JavaScript, um `const x` cobre o `x` de fora desde a chave que abre o bloco, e ler `x` antes da declaração é erro de execução (a *temporal dead zone*). O verificador recusa essa leitura em vez de usar a variável de fora. Parâmetros e corpo da função são um escopo só.
- **O valor de um `return` começa na mesma linha.** Em JavaScript, uma quebra de linha depois do `return` o encerra (a *inserção automática de ponto e vírgula*), e a linha de baixo vira outro comando. O parser recusa o programa nesse caso, em vez de escolher um dos dois sentidos.
- **Uma lista tem no máximo 64 níveis de aninhamento.** O log e o Checkpoint são JSON, e quem lê JSON limita a profundidade. Com o limite no verificador, tudo o que uma execução grava pode ser lido na retomada.
- **`while (true)` conta como caminho que nunca termina** na regra do `return` obrigatório, como no `tsc`, já que a linguagem não tem `break`. Outras condições constantes não são avaliadas.

### 6.2 Regras específicas do verificador de tipos

Além das regras usuais (tipos de operadores, chamadas, imutabilidade de `const`, retorno obrigatório em funções não-`void` e rejeição de identificadores reservados do JavaScript), o verificador impõe:

1. **Efeitos colaterais, inclusive `console.log`, apenas dentro de Steps e de funções auxiliares impuras chamadas por eles.** A pureza das funções auxiliares é inferida por ponto fixo sobre o grafo de chamadas em três classes (Seção 7.2), e um Workflow só pode chamar auxiliares `Pure` ou `MayTrap` ([ADR 0006](adr/0006-e3-e4-contracts-and-islands.md)).
2. **`await` apenas de Steps e de `sleep`**, na raiz de um comando de nível superior do Workflow (nunca dentro de `if`/`while` nem em subexpressões). Funções com `"use workflow"` ou `"use step"` precisam ser `async` e retornar `Promise<T>`, e chamar um Step sem `await` é erro estático.
3. **Sem composição direta de Workflow chamando outro Workflow na v1**, mantendo uma máquina de estados por execução durável ([ADR 0004](adr/0004-v1-scope-cuts.md)).
4. **Tudo o que estiver vivo num Ponto de suspensão deve ser serializável.** Na v1 todos os tipos de valor (`int`, `float`, `boolean`, `string` e listas) são; `Promise<T>` não é tipo de valor armazenável, e a regra passa a ter efeito mais amplo quando a linguagem crescer (Seção 8).

Como consequência da regra 1, o verificador também calcula a versão conservadora do Effect set de cada Workflow (Seção 4.3).

## 7. Arquitetura

```mermaid
flowchart TB
    subgraph FE["Front-end"]
        direction LR
        SRC["Programa .ts"] --> PAR["Parser<br/>(nom)"] --> TC["Verificador<br/>de tipos"] --> INT["Interpretador<br/>(replay)"]
    end
    subgraph OP["Otimização"]
        direction LR
        TAC["Geração<br/>de TAC"] --> CFG["Grafo de fluxo<br/>de controle"] --> OPT["Const. prop.,<br/>DCE, CSE"]
    end
    subgraph DU["Durabilidade"]
        direction LR
        LIV["Liveness nos pontos<br/>de suspensão"] --> GEN["Máquina de estados<br/>(JavaScript)"] --> RT["Runtime mínimo<br/>(Node, Deno ou Bun)"]
        LIV --> CMP["Stack map<br/>e compatibilidade"]
        MAN["Effect set"]
    end
    FE -->|"AST tipada"| OP
    OP -->|"TAC otimizado"| DU
```

- **Implementação:** Rust (ADR 0005). Os motivos:
  - o MiniC, a linguagem de referência da disciplina, é escrito em Rust e tem parser, verificador de tipos, interpretador e TAC: serve de referência de técnica em cada Entrega. Não é base de código: a linguagem, a gramática e a camada durável do Dormant são outras, e o MiniC tem sintaxe de C e ponteiros;
  - o caminho pós-semestre fica direto: SWC e oxc, os transpiladores em que um plugin do Dormant entraria, são Rust, e o crate de análise e geração de código é o que esse plugin precisa;
  - `enum` + `match` exaustivo: esquecer um tipo de nó da AST ou de instrução do TAC é erro de compilação do próprio compilador.

  O custo é aprender Rust junto com os conceitos de compiladores, e ter duas linguagens no projeto: o compilador em Rust; o Runtime e o harness dos testes em JavaScript.
- **Parser:** um **parser combinator** é uma função pequena que reconhece um pedaço da entrada (um número, uma palavra-chave) e se combina com outras em parsers maiores (sequência, alternativa, repetição), de modo que o parser tem a forma da gramática. O Dormant usa a biblioteca de combinators `nom`, a mesma do MiniC. Escrever combinators genéricos próprios em Rust exige funções que recebem e devolvem closures, com lifetimes nos tipos, a parte mais dura da linguagem para quem está começando.
- **Interface:** no semestre, uma CLI com cinco subcomandos: `dormant parse` (Entrega 2), `dormant check` e `dormant run` (Entrega 3), `dormant build -o <dir>` e `dormant compat` (Entrega 4). `check` e `build` aceitam `--islands`, para arquivos que misturam Dormant e TypeScript (Seção 7.9).
- **Alvo:** JavaScript gerado a partir do TAC otimizado (Seção 5.1), executado por um Runtime mínimo em JavaScript que agenda os `sleep`s, chama os Steps e persiste os Checkpoints. O Runtime acessa o armazenamento por uma interface pequena, então roda em qualquer motor JavaScript (Node, Deno, Bun). De reserva fica um segundo back-end sobre o mesmo TAC: bytecode próprio executado por uma VM em Rust (ADR 0005).
- **TAC (código de três endereços):** cada instrução tem no máximo uma operação, o que torna explícitos os valores intermediários.
- **CFG (grafo de fluxo de controle):** organiza o TAC em blocos básicos ligados pelos saltos possíveis. É sobre ele que rodam as análises de fluxo de dados (liveness, propagação de constantes, expressões disponíveis).
- **Saídas além do JavaScript:** para cada Workflow, o compilador emite `<arquivo>.metadata.json` contendo o Stack map, que serve ao diagnóstico de compatibilidade entre versões, e o Effect set (Seções 4.2 e 4.3).
- **Fronteira entre a AST e o TAC:** a geração de TAC recebe a AST tipada do Dormant por uma interface estreita, sem depender do parser. É essa separação que permite, depois do semestre, alimentar a mesma análise com a AST de um transpilador (ver ADR 0005).

### 7.1 Organização do parser (Entrega 2)

O parser lê o texto de um programa da v1 e devolve a sua **AST** (árvore sintática abstrata): a estrutura do programa, já sem espaços, comentários e pontuação. Ele fica na biblioteca do crate `dormant`, em `src/parser/`, com um módulo por camada da gramática de [`grammar.md`](grammar.md). Assim, o código de cada regra se encontra lendo a gramática:

```mermaid
flowchart LR
    SRC["texto .ts"] --> PROG
    subgraph P["src/parser/"]
        direction LR
        PROG["program<br/>Program, Function, Params,<br/>Type, FunctionBody, Directive"] --> STMT["statements<br/>Stmt, VarDecl, Assign, If,<br/>While, Return, Block, Value"]
        STMT --> EXPR["expressions<br/>Or … Primary"]
        EXPR --> LEX["lexical<br/>ident, int, float, string,<br/>palavras reservadas, símbolos"]
        PROG --> LEX
        STMT --> LEX
        STMT -.->|"Type, em VarDecl"| PROG
    end
    PROG --> AST["AST<br/>(src/ast.rs)"]
    PROG -.->|"erro"| ERR["ParseError<br/>linha, coluna, mensagem"]
```

As setas indicam quem chama quem; a tracejada é a única volta: `VarDecl` usa a regra `Type`, que mora em `program` junto com as outras regras das funções. Cada não terminal da gramática é uma função pública com a assinatura de parser do `nom` (recebe o texto, devolve o resto e o valor reconhecido, ou um erro), e os testes de unidade chamam essas funções diretamente. A porta de entrada é `parse_program(texto) -> Result<Program, ParseError>`, usada pela CLI e pelos testes dos programas de exemplo.

- **Camada léxica sem lexer separado.** Não existe uma fase que transforma o texto numa lista de tokens antes do parser. Cada parser de token reconhece o próprio texto e depois consome o espaço e os comentários `//` que vêm em seguida; só o começo do arquivo precisa de um consumo explícito. No diagrama do pipeline (`docs/diagrams/pipeline.png`), as caixas "Lexer" e "Parser" são essas duas camadas do mesmo parser, não duas passagens.
- **Palavras reservadas por palavra inteira.** `while` só casa se o caractere seguinte não puder continuar um identificador, então `whilex` é um nome. Os nomes de tipo (`int`, `string`…) e `Promise` não são reservados: chegam ao verificador como identificadores.
- **Operadores pelo mais longo.** `<=` nunca é lido como `<` seguido de `=`, o `=` da atribuição não casa com o começo de `===`, e o `-` não casa com o começo de `--` (decremento em TypeScript, fora da v1).
- **Precedência por função.** Há uma função por nível, de `Or` (agrupa por último) a `Primary`. Cada nível binário lê `X ( op X )*` e dobra os pares à esquerda, o que dá `a - b - c = (a - b) - c`. A gramática não tem recursão à esquerda, que faria um parser descendente chamar a si mesmo sem consumir nada.
- **Retrocesso controlado com `cut`.** Uma alternativa (`alt`) que falha devolve a entrada intacta para a próxima. Depois de uma palavra reservada que abre um comando ou uma função (`if`, `while`, `return`, `let`, `const`, `function`), e depois do `=` de uma atribuição, o parser usa `cut`: dali em diante só aquela regra serve, e um erro aponta o lugar real da falha em vez de o `alt` voltar atrás e acusar o começo do comando.
- **Parser estrito.** O programa inteiro precisa ser consumido (`all_consuming`); texto que sobra depois da última função é erro, e um arquivo vazio ou só com comentários é um programa sem funções. O `;` é obrigatório.
- **Diretivas só no começo do corpo.** `"use workflow";` e `"use step";` são reconhecidos apenas como o primeiro comando de uma função, como em TypeScript. Em qualquer outro lugar são uma string solta.
- **A AST garante a regra do `await`.** `await` só existe em `Value ::= "await"? Expr`, que aparece em declarações, atribuições e comandos de expressão. Como `Expr` não tem caso para `await`, `g(await f())` é recusado na sintaxe e nem pode ser representado. A AST não guarda posições por enquanto, e as strings guardam o texto como foi escrito, com os escapes intactos.
- **Erros com linha e coluna.** O `nom` informa o resto da entrada no ponto da falha; o offset é o tamanho total menos o desse resto, convertido em linha e coluna (contadas a partir de 1, em caracteres). Quando falta um `;`, a posição recua até o fim do token anterior, onde o `;` devia estar. O parser para no primeiro erro.

### 7.2 Organização do verificador (Entrega 3)

O verificador recebe a AST e devolve a `TypedProgram` (a árvore tipada, em `src/typed.rs`) ou a lista dos erros semânticos. Ele não anota a AST: **elabora** outra árvore, em que tudo o que dependia de contexto já está decidido. O interpretador e a geração de TAC partem dela, e por isso não procuram nomes, não inferem tipos e não precisam tratar o que a linguagem proíbe.

```mermaid
flowchart LR
    AST["AST"] --> SIG
    subgraph C["src/checker/"]
        direction LR
        SIG["1ª passada: signatures<br/>assinaturas"] --> BODY["2ª passada:<br/>statements, suspensions,<br/>expressions"]
        PUR["purity<br/>grafo de chamadas"] --> SIG
        SC["scopes, names, escapes"] --> BODY
    end
    AST --> PUR
    BODY --> TP["TypedProgram<br/>(src/typed.rs)"]
    BODY -.->|"erros"| ERR["SemanticError<br/>função, símbolo, mensagem"]
```

**Duas passadas.** A primeira coleta as assinaturas de todas as funções; a segunda verifica os corpos. Sem a primeira, uma função não poderia chamar outra declarada mais abaixo no arquivo.

**O que muda da AST para a árvore tipada:**

| Na AST | Na `TypedProgram` |
|---|---|
| Uma lista de funções, com ou sem diretiva | Workflows, Steps e auxiliares em listas separadas, cada um com o que é só dele |
| Um nome de variável | `VarId`, único na função. Duas variáveis `x` em blocos diferentes têm `VarId`s diferentes, e o nome do fonte fica guardado para o Stack map |
| `await` em qualquer declaração, atribuição ou comando | `StepCall` ou `Sleep`, com o `suspensionId` contado de 0 na ordem do fonte. Eles só cabem no nível superior de um Workflow: um comando dentro de `if` não consegue representar uma suspensão |
| `int` usado onde se espera `float` | Um nó `Promote` em volta da expressão. Só o resultado de um Step guardado numa variável `float` não tem nó; ali a promoção se deduz dos dois tipos |
| `+` | `Add` (soma) ou `Concat` (concatenação) |
| `idiv(a, b)`, `DIA`, `console.log(x)` | Um operador, um literal e um nó `Log` |
| Texto da string como foi escrito | O valor, com os escapes decodificados |

O corpo de um Step pode ser `Local` ou `External`. No segundo caso só a assinatura é conhecida, e o verificador confere as chamadas contra ela; é o que o modo `--islands` usa (Seção 7.9).

**Literais de lista em duas etapas.** O tipo de quase toda expressão se descobre de baixo para cima. Um literal de lista é a exceção, porque `[1, 2]` pode ser `int[]` ou `float[]`. O verificador monta primeiro um rascunho, em que a lista ainda não tem tipo, e o fixa quando o contexto (uma anotação, um parâmetro, um retorno) diz qual é. Sem contexto, usa o menor tipo que serve para todos os elementos.

**Pureza em três classes.** A pureza de uma auxiliar diz o que uma chamada a ela pode causar além de devolver um valor:

| Classe | O corpo tem | Consequência |
|---|---|---|
| `Pure` | Só cálculo e chamadas a outras `Pure` | Se ninguém usa o resultado, a chamada pode ser removida |
| `MayTrap` | `while`, recursão, `idiv`, `%` ou indexação | Pode falhar ou não terminar: um Workflow pode chamá-la, mas o otimizador não pode removê-la |
| `Impure` | `console.log` | Só Steps podem chamá-la |

O verificador e o otimizador perguntam a mesma coisa em momentos diferentes: um classifica auxiliares, o outro decide se remove uma instrução. Quais operações podem falhar está escrito uma vez, em `src/operators.rs`, junto com o texto e o resultado de cada operador. Se fossem duas listas e um operador novo faltasse numa delas, a remoção de código morto apagaria um erro do programa.

A classe depende também das funções chamadas, que podem chamar a primeira de volta. O cálculo é um **ponto fixo**: parte do que cada corpo chama diretamente e repete "eu alcanço o que elas alcançam" até nada mais mudar. Uma auxiliar que alcança a si mesma é recursiva, e a classe final é a pior entre as de tudo o que ela alcança.

**Erros.** A AST não guarda posições, então um erro semântico é localizado pela função e pelo símbolo (``função `principal`: `console.log`: …``). O verificador relata todos os erros, na ordem do fonte. Uma declaração com erro deixa a variável marcada, e os usos dela não geram outros erros em cascata.

### 7.3 Valores, codec e oráculo

Um mesmo valor passa por três lugares: o interpretador em Rust, o Runtime em JavaScript e os arquivos em disco (o log do Replay e o Checkpoint). Se um deles escrever um número de outro jeito, o Replay acusa divergência onde não há, ou os testes diferenciais reprovam um programa correto. Por isso a representação de valores é um contrato único, com um lado em Rust (`src/value.rs`) e outro em JavaScript (`runtime/value.js`):

```mermaid
flowchart LR
    CORPUS["corpus de vetores<br/>(tests/fixtures/values)"] -.->|"confere"| RS["src/value.rs"]
    CORPUS -.->|"confere"| JS["runtime/value.js"]
    RS --> INT["Interpretador<br/>(log do Replay)"]
    JS --> RT["Runtime<br/>(Checkpoint)"]
    JS --> PRE["runtime/prelude.js<br/>(oráculo)"]
```

- **Números.** `int` e `float` são o mesmo `f64` em execução, como o `number` do JavaScript; quem os distingue é o tipo declarado. O texto de um número é sempre o que `String(n)` dá em JavaScript (`1e21` é escrito `1e+21`).
- **Codec JSON.** O JSON não representa `NaN`, `Infinity`, `-Infinity`, `-0` nem a ausência de valor de `void`. O codec os grava como um objeto marcado, `{ "$dormant": "NaN" }`, `{ "$dormant": "void" }` e assim por diante. A marca não se confunde com dados do programa, porque a linguagem não tem objetos. A leitura recebe o tipo declarado e recusa o que não for dele, apontando o elemento (`em [1]: esperava int, veio um número fracionário`).
- **Duas igualdades.** O `===` da linguagem segue a norma IEEE 754, como em JavaScript: `NaN !== NaN` e `0.0 === -0.0`. A conferência do Replay e a propagação de constantes precisam de outra pergunta, "é o mesmo valor?", e comparam os bits: `NaN` é igual a si mesmo e `0.0` é diferente de `-0.0`.
- **`formatValue`.** `console.log(a, b)` imprime os argumentos separados por espaço. Uma string sai sem aspas; dentro de uma lista, ganha aspas e escapes (`["a", "b"]`). O formato é próprio, porque o do `console.log` nativo muda entre motores.
- **Oráculo.** Um **oráculo** é quem diz a resposta certa num teste. Aqui é o próprio Node: ele apaga as anotações de tipo do arquivo `.ts` (*type stripping*, sem flag a partir do Node 22.18) e executa o programa com `runtime/prelude.js`, que instala `sleep`, `idiv`, as unidades de tempo e o `console.log` do Dormant. A variável de ambiente `DORMANT_TIME_SCALE` divide a duração dos `sleep`s, e cinco dias de espera cabem num teste. A última linha impressa é o retorno, no codec JSON, para que as três execuções da Seção 9 possam ser comparadas byte a byte.

### 7.4 TAC, CFG e análises de fluxo de dados (Entrega 4)

O back-end parte da `TypedProgram` e não depende do parser nem da AST:

```mermaid
flowchart LR
    TP["TypedProgram"] --> LOW["tac::lower"] --> OPT["opt::optimize"] --> TAC["TacProgram<br/>um CFG por função"]
    TAC --> LV["analysis<br/>solve_mfp + Variáveis vivas"]
    LV --> MD["codegen::metadata"]
    TP -->|"assinaturas dos Steps e<br/>Effect set conservador"| MD
    TAC -.->|"--emit-tac"| TXT["arquivo.tac"]
    MD --> JSON["arquivo.metadata.json"]
```

**TAC em blocos básicos.** Um **bloco básico** é uma sequência de instruções que executa sempre inteira: só se entra pelo começo e só se sai pelo fim. O último comando de um bloco é o seu terminador, que diz para onde a execução vai. No Dormant há cinco: `Jump`, `JumpIfFalse`, `Return`, `StepCall` e `Sleep`. Os dois últimos encerram o bloco porque um Ponto de suspensão divide a execução em dois processos possíveis, e assim a retomada sempre cai no começo de um bloco. O meio e o fim do bloco são tipos diferentes no compilador, então um salto no meio de um bloco não pode ser representado.

O texto de `<arquivo>.tac` mostra essa forma, já com as otimizações da Seção 7.7. Este é um trecho de `cobrar`, do exemplo da fatura:

```text
L1:
  total = valor + 500
  suspend #1 fatura = step emitirFatura(pedido, total) goto L2
L2:
  suspend #2 sleep(259200000) goto L3
```

`#1` é o `suspensionId`, que não muda com as otimizações; `L2` é o rótulo do bloco, que pode mudar.

**Variáveis e temporários.** O TAC tem dois tipos de lugar. Uma variável do fonte é um `VarId`; um temporário (`$t0`) guarda o resultado parcial de uma expressão. Quando duas variáveis da função têm o mesmo nome, o `.tac` escreve `x#2` e `x#3`. Só variáveis do fonte podem estar num Checkpoint, porque o número de um temporário não significa nada para outra versão do programa. O abaixamento garante isso, já que um temporário só é lido no comando que o criou. O cálculo do Stack map confere, e para o compilador se a regra for quebrada.

**Curto-circuito.** `a && b` só avalia `b` se `a` for verdadeiro. No TAC isso vira um desvio: se `a`, o resultado é `b`; senão, é `false`. O `||` é o caso espelhado.

**O que não vira TAC.** Comandos depois de um `return`, ou depois de um `while (true)`, não geram blocos. O laço `while (true)` também não testa a condição, pela mesma regra com que o verificador dispensa o `return` depois dele. A promoção de `int` para `float` não gera instrução, porque não muda o número.

**Um algoritmo para todas as análises.** Uma **análise de fluxo de dados** calcula um fato para a entrada e a saída de cada bloco. O fato de um bloco depende do fato dos vizinhos, e num laço ele depende de si mesmo. A saída é repetir a propagação pelos saltos até nada mudar, o que se chama ponto fixo. O **Monotone Framework** (Nielson, Nielson e Hankin) separa o que é comum do que varia: `solve_mfp` é o algoritmo, e cada análise fornece as peças.

| Peça | Papel | Variáveis vivas | Available Expressions |
|---|---|---|---|
| Direção | De onde vêm os fatos | *backward*: dos sucessores | *forward*: dos predecessores |
| `⊔` (`join`) | Como juntar dois caminhos | `∪`: basta um caminho ler | `∩`: todos precisam ter calculado |
| `⊑` | Quando um fato já está contido no outro | `⊆` | `⊇` |
| `⊥` (`bottom`) | O ponto de partida | `∅` | todas as expressões da função |
| `ι` | O fato na borda da função | `∅`: nada é lido depois do `return` | `∅`: nada foi calculado antes da entrada |
| `transfer` | O efeito de um bloco | escrever mata, ler torna vivo | escrever um operando ou o lugar do resultado mata, calcular gera; um Ponto de suspensão mata tudo |

MFP é a sigla de *maximal fixed point*. O nome vem da literatura que ordena os fatos ao contrário; na ordem usada aqui, é a menor solução. As duas análises da tabela estão em quadrantes opostos (*backward* com união, *forward* com interseção) e rodam no mesmo algoritmo. A terceira instância é a Propagação de constantes. A Seção 7.7 mostra o que as otimizações fazem com as respostas.

**Do resultado ao Stack map.** Como todo Ponto de suspensão encerra um bloco, as Variáveis vivas na saída desse bloco (`LV_exit`) são as que a retomada ainda pode ler. O Checkpoint guarda `LV_exit` menos o destino do Step, que ainda não tem valor quando o Checkpoint é gravado.

**`stackMapHash`.** O hash de um ponto é `sha256:` seguido do SHA-256 deste JSON, sem espaços e com `vars` em ordem alfabética:

```json
{"kind":"step","step":{"name":"consultarPagamento","params":["string"],"returnType":"boolean"},"vars":{"fatura":"string"}}
```

Num `sleep`, `step` é `null`. O `suspensionId` e o resto do Workflow ficam de fora, e por isso editar um trecho não invalida os Checkpoints dos outros pontos.

**Effect set refinado.** São os Steps dos `StepCall` que algum caminho do CFG alcança. Sem otimizações, ele só difere do conservador quando há código depois de um `return` ou de um `while (true)`. A propagação de constantes o reduz mais (Seção 4.3), e o cálculo é o mesmo.

### 7.5 Organização do interpretador e do Replay (Entrega 3)

`dormant run` executa um Workflow direto da `TypedProgram`, sem gerar código. O interpretador é do tipo *tree-walking*: para avaliar um nó da árvore, avalia os filhos e combina os valores. Fica em `src/interpreter/`, em três partes:

```mermaid
flowchart LR
    TP["TypedProgram"] --> RUN
    subgraph I["src/interpreter/"]
        direction LR
        RUN["mod<br/>percorre o Workflow e<br/>trata os Pontos de suspensão"] --> EV["eval<br/>expressões, comandos,<br/>Steps e auxiliares"]
        RUN --> LOG["log<br/>grava, relê e confere"]
        RUN --> CL["clock<br/>espera até um instante"]
    end
    LOG <--> F["log .jsonl"]
    EV --> OUT["stdout"]
```

A avaliação (`eval`) não sabe que existe um log. Só o nível superior do Workflow tem Pontos de suspensão, e é ali que o log entra.

**O log.** É um arquivo JSON Lines (um objeto JSON por linha). A primeira linha diz o que foi pedido, e cada Ponto de suspensão atingido acrescenta uma:

```json
{"kind":"header","workflow":"cobrar","args":[42]}
{"kind":"step","index":0,"suspensionId":0,"name":"buscarValor","args":[42],"result":4200}
{"kind":"step","index":1,"suspensionId":1,"name":"emitirFatura","args":[42,4700],"result":"fatura-42-4700"}
{"kind":"sleep","index":2,"suspensionId":2,"durationMs":259200000,"wakeAt":1793000000000}
```

O Step é gravado **depois** do efeito, porque o resultado só existe então. O `sleep` é gravado **antes** da espera, com o instante absoluto de acordar (`wakeAt`, em milissegundos desde 1970). Assim o tempo em que o processo ficou parado também conta, e a retomada espera só o que falta.

**A retomada.** O corpo do Workflow roda de novo desde o início. Em cada Ponto de suspensão, o interpretador consome o próximo evento do log:

```mermaid
flowchart TB
    P["Ponto de suspensão"] --> Q{"há evento<br/>no log?"}
    Q -->|"não"| N["executa o efeito<br/>e grava a linha"]
    Q -->|"sim"| C{"é o evento que o<br/>código pede agora?"}
    C -->|"sim"| R["usa o resultado do log<br/>ou espera o que falta"]
    C -->|"não"| D["ReplayDivergenceError"]
```

São conferidos a espécie, o `index`, o `suspensionId`, o nome, os argumentos, a duração e o tipo do resultado, além do cabeçalho. Argumentos se comparam por bits (Seção 7.3). Evento sobrando depois do `return` também é divergência, e um `--fn` diferente do Workflow do log também, inclusive se o Workflow saiu do programa. Um `--fn` que não existe só é erro de uso (código `2`) quando ainda não há log. A mensagem cita a linha do log e os dois lados: `args de emitirFatura: o log tem [42,4700], o código atual pede [42,4900]`.

**Quedas.** Uma queda no meio da escrita só estraga a última linha. Ao reabrir o log, uma última linha sem quebra e cortada é descartada; se só faltava a quebra, o evento é aproveitado. Uma linha completa e ilegível não vem de uma queda, e é divergência.

Entre o efeito de um Step e a gravação da linha existe um intervalo. Se o processo morre nele, a retomada não tem como saber que o efeito aconteceu e o executa de novo: a garantia é **pelo menos uma vez** (*at-least-once*). As opções `--crash-after <n>` e `--crash-before <n>` simulam a morte do processo (código de saída `3`) depois e antes da gravação do `n`-ésimo Ponto de suspensão novo, e `--time-scale <fator>` divide a duração dos `sleep`s.

**Erros de execução.** Divisão inteira ou resto por zero e índice fora dos limites encerram a execução com código `1`, e o log fica como estava antes do Step que falhou. O mesmo vale para a recursão sem fim: a recursão do programa vira recursão do interpretador, que por isso roda numa pilha própria e conta os nós da árvore em avaliação, parando antes que ela acabe. Um laço infinito não é detectado.

### 7.6 JavaScript gerado e Runtime (Entrega 4)

`dormant build invoice.ts -o out` grava quatro arquivos, e um quinto (`invoice.tac`) com `--emit-tac`:

| Arquivo | Conteúdo |
|---|---|
| `invoice.js` | O programa: uma função por Workflow, Step e auxiliar, e o registro `$program` |
| `dormant-runtime.js` | O Runtime, igual para todos os programas, com o codec de `runtime/value.js` embutido |
| `package.json` | `{"type":"module"}`, para o Node ler os `.js` como módulos. Se o diretório já tem um com esse tipo, ele fica como está; se tem um de outro tipo ou que não dá para ler, o comando recusa |
| `invoice.metadata.json` | Os Stack maps e os Effect sets (Seção 7.4) |

**O trampolim.** A lógica do Workflow é uma função síncrona, que não espera nada nem toca o disco. Ela roda até o próximo Ponto de suspensão e devolve um pedido. O Runtime atende o pedido e a chama de novo, no estado seguinte. Essa ida e volta se chama trampolim: a função "quica" de volta no laço que a chamou.

```mermaid
sequenceDiagram
    participant W as Workflow compilado
    participant R as Runtime
    participant C as Checkpoint
    participant S as Step
    R->>W: estado de início, pedido = 42
    W-->>R: step buscarValor(42), vivas: pedido
    R->>C: grava o ponto #0 e o pedido pendente
    R->>S: buscarValor(42)
    S-->>R: 4200
    R->>W: retomada do ponto #0, resultado 4200
    W-->>R: step emitirFatura(42, 4700), vivas: nenhuma
    R->>C: grava o ponto #1 e o pedido pendente
```

A função recebe `($state, $vars, $resumeVal)` e devolve `{ kind: "step", suspensionId, vars, name, args }`, `{ kind: "sleep", suspensionId, vars, durationMs }` ou `{ kind: "done", result }`.

**Os estados.** O `case N` é o bloco `LN` do `.tac`. Depois deles vêm o estado de início, que lê os parâmetros, e um estado de retomada por Ponto de suspensão, que põe as variáveis vivas e o resultado do Step de volta nos seus lugares:

```js
case 16: // retomada do ponto #3
  $fatura_3 = $vars.fatura;
  $pago_4 = $resumeVal;
  $state = 4; continue;
```

O número do estado pode mudar a cada compilação. Por isso o Checkpoint guarda o `suspensionId`, e o registro `$program` traduz um no outro. A mesma tabela tem o `stackMapHash` e os tipos das variáveis de cada ponto, e o Runtime não precisa abrir o `metadata.json`.

**Nomes.** Todo nome gerado começa com `$`, que não existe em nomes do Dormant. Uma variável leva também o seu número (`$fatura_3`), porque o JavaScript gerado declara todas no mesmo escopo e o fonte pode ter dois `x` em blocos diferentes. O nome do fonte só aparece no Checkpoint.

**O Checkpoint.** É um arquivo JSON, trocado inteiro a cada Ponto de suspensão:

```json
{
  "workflow": "cobrar",
  "suspensionId": 3,
  "stackMapHash": "sha256:83e4…",
  "vars": { "fatura": "fatura-42-4700" },
  "pending": { "kind": "step", "name": "consultarPagamento", "args": ["fatura-42-4700"] }
}
```

`pending` é o que falta fazer: um Step, um `sleep` (com o instante absoluto de acordar, `wakeAt`) ou nada (`done`, com o retorno). A ordem é sempre a mesma: gravar o pendente, executar o efeito, avançar a máquina, gravar o próximo. Se o processo morre depois do efeito e antes da próxima gravação, a retomada repete o Step. A garantia é a mesma do Replay, pelo menos uma vez. As duas estratégias diferem no momento da gravação: o log do Replay registra um Step depois que ele conclui, e o Checkpoint registra antes de ele começar.

A gravação escreve num arquivo ao lado, força o conteúdo para o disco e troca o nome (`rename`). O sistema de arquivos faz a troca de uma vez, e quem abre o Checkpoint encontra o antigo ou o novo, nunca um pedaço. O nome do arquivo ao lado é sorteado a cada gravação, para nunca coincidir com um que já exista, e ele é apagado se a gravação falhar. Se `--checkpoint` é um link simbólico, o Checkpoint é o alvo: tudo acontece no diretório dele, e o link continua no lugar. Um caminho relativo vale a partir do diretório em que o processo começou, mesmo que o módulo do usuário (Seção 7.9) troque de diretório.

**Um caminho só.** Depois de gravar um Checkpoint, o Runtime continua a partir do que gravou, relido pelo mesmo código da retomada, e não do que estava na memória. Seguir em frente e retomar são assim a mesma operação.

**Quando a retomada é recusada.** O arquivo pode ser de outro Workflow, de outra versão do programa, ou nem ser um Checkpoint. O Runtime confere, nesta ordem, o Workflow (que precisa ser o de `--fn` e ainda existir no programa), a existência do ponto, o `stackMapHash`, e então cada variável e cada argumento contra os tipos declarados. Qualquer diferença encerra com código `1`, dizendo o campo, e o arquivo fica intacto. Num Checkpoint `done` não há o que retomar: a execução terminou, e a versão do código não importa mais. O Runtime confere só o Workflow e devolve o retorno como foi gravado, mesmo que a versão atual declare outro tipo ou que o módulo do `tsc` (Seção 7.9) não exporte mais um Step. O codec descreve cada valor por si, e por isso dá para lê-lo sem saber o tipo.

**A CLI.** O módulo gerado é também um programa, e recebe as opções de `dormant run` com `--checkpoint` no lugar de `--log`:

```sh
node out/invoice.js --fn cobrar --args '[42]' --checkpoint c.json --crash-after 3 --time-scale 1000000
node out/invoice.js --fn cobrar --checkpoint c.json   # continua do sleep
```

Se o arquivo já existe, a execução é retomada e `--args` é ignorado. Um `--fn` que não existe no programa é erro de uso (código `2`) numa execução nova, e retomada recusada (código `1`) se já há um Checkpoint. Outro módulo também pode importar `$program` e chamar `execute`, do Runtime, com o seu próprio armazenamento: um objeto com `load()` e `save(texto)`.

**Erros de execução.** `idiv`, `%` e indexação passam por funções do Runtime que conferem os operandos, com as mesmas mensagens do interpretador. A recursão usa a pilha do motor JavaScript, que tem limite menor que a do interpretador: no Node, alguns milhares de chamadas aninhadas. Passar dele também é erro de execução.

### 7.7 Otimizações (Entrega 4)

`opt::optimize` reescreve o TAC de cada função em três passes, sempre nesta ordem. Cada passe pergunta a uma análise o que vale em cada ponto do programa e troca instruções com base na resposta.

```mermaid
flowchart LR
    TAC["TAC"] --> CP["Propagação de constantes<br/>+ blocos inalcançáveis"] --> CSE["CSE"] --> DCE["DCE"] --> OUT["TAC otimizado"]
    A1["Propagação de constantes<br/>(forward)"] -.-> CP
    A2["Available Expressions<br/>(forward, ∩)"] -.-> CSE
    A3["Variáveis vivas<br/>(backward, ∪)"] -.-> DCE
    MFP["solve_mfp"] --> A1 & A2 & A3
```

O contrato é que o programa otimizado imprime e devolve o mesmo, falha nos mesmos lugares com a mesma mensagem e chama os mesmos Steps. O interpretador executa a árvore tipada, sem otimizações, e serve de comparação nos testes.

Neste exemplo, `conferir` contém um `idiv`:

```ts
const SIMULAR = true;
const valor = await buscarValor(pedido);
const conferido = conferir(valor);
const semLeitor = valor * 7;
const total = valor + valor * 2;
if (SIMULAR) { return total + valor * 2; }
const pago = await enviarCobranca(total);
```

vira

```text
L0:
  suspend #0 valor = step buscarValor(pedido) goto L1
L1:
  conferido = call conferir(valor) [pode falhar]
  $t0 = valor * 2
  total = valor + $t0
  goto L2
L2:
  $t1 = $t0
  $t2 = total + $t1
  return $t2
```

**Propagação de constantes.** Para cada lugar, a análise guarda um de três fatos: `Undef` (nenhum caminho escreveu aqui), `Const` (todos os caminhos deixam este valor) ou `Overdefined` (não é constante, ou não dá para saber). O fato só sobe nessa ordem, no máximo duas vezes, e por isso a repetição termina. Parâmetros e resultados de Steps são sempre `Overdefined`. Uma conta entre constantes é feita em compilação, pela mesma função que o interpretador usa, e a leitura de um lugar constante vira o valor.

- Um desvio com condição constante vira um salto, e os blocos que ninguém mais alcança saem. Isso pode tirar um dos caminhos que se encontravam adiante e revelar mais constantes, então o passe repete enquanto resolver algum desvio.
- Dois valores são o mesmo se têm os mesmos bits. Com o `===` da linguagem, `NaN` seria diferente de si mesmo e a análise nunca pararia, e `0` e `-0` se confundiriam, embora `1 / x` os distinga.
- Continuam no programa `idiv` e `%` por zero, para falhar em execução, a indexação, e a concatenação com um `float`, cujo texto fica por conta de quem executa. O tipo que conta é o do lugar lido: em `const x: float = 2`, o valor sozinho pareceria `int`.
- Um texto dobrado para em 1 KB. O resultado é copiado para cada leitura, e `s + s` repetido em trinta linhas geraria gigabytes.

**CSE** (*common subexpression elimination*, eliminação de subexpressões comuns). Uma conta que já foi feita vira a leitura do lugar que a guardou, o **representante**. O fato da análise é o par expressão e representante. Nos livros, Available Expressions guarda só a expressão, e quem reescreve ainda precisa descobrir onde está o valor. Com o par, a própria interseção responde: se um ramo guarda `a + b` em `x` e o outro em `y`, nenhum par vale nos dois, e a conta é refeita.

- Entram na análise os operadores que não podem falhar. `idiv`, `%`, indexação e chamadas ficam como estão.
- Um Ponto de suspensão mata todas as expressões. Do outro lado só existe o que está no Checkpoint, e reaproveitar um valor o obrigaria a crescer. É isso também que mantém os temporários fora dos Checkpoints.
- Duas contas são iguais se têm o mesmo operador e os mesmos operandos escritos. `a + b` e `b + a` são contas diferentes, e uma expressão repetida com várias operações só é reaproveitada na primeira delas, porque as seguintes leem temporários diferentes.

**DCE** (*dead code elimination*, eliminação de código morto). Sai a instrução cujo destino não é uma Variável viva, se ela só calcula um valor. O passe repete, porque uma conta removida deixa de ler os seus operandos, e quem os calculava pode morrer em seguida. As três classes de pureza da Seção 7.2 decidem o que é removível:

| Instrução com o destino morto | O que a DCE faz |
|---|---|
| Cópia, operador que não falha, lista, chamada `Pure` | Remove |
| `idiv`, `%`, indexação, chamada `MayTrap` | Mantém: removê-la apagaria um erro ou um laço infinito |
| `console.log`, chamada `Impure`, `sleep` | Mantém: é um efeito |
| Step | Mantém a chamada e descarta só o destino |

O `.tac` marca a classe das chamadas que não são puras, com `[pode falhar]` ou `[impura]`, para se ver por que uma chamada sem leitor continua ali.

**O que muda na durabilidade.** O Stack map e o Effect set refinado são calculados depois dos três passes. Uma constante não atravessa mais o Ponto de suspensão, porque o código da retomada já a contém, e uma variável que só um código morto lia também não. No exemplo, `SIMULAR` sai do Checkpoint e `enviarCobranca` sai do Effect set refinado. A contrapartida é que ligar ou mudar uma otimização pode mudar o `stackMapHash` de um ponto, como qualquer edição do programa.

### 7.8 Comparação entre versões (Entrega 4)

`dormant compat` recebe o `metadata.json` da versão que está em produção e o da versão nova, e responde antes do deploy à pergunta que o Runtime faria na retomada. Para o exemplo da Seção 4.2, com o total calculado depois da espera:

```text
$ dormant compat antigo.metadata.json novo.metadata.json
incompatível: Workflow `cobrar`, ponto #1 (`sleep`)
  - `total: int` deixou de ser Variável viva, e o Checkpoint antigo ainda a guarda
  - `valor: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda
os Checkpoints parados nos lugares acima não retomam na versão nova; os dos outros pontos, sim
```

**O hash decide, os campos explicam.** Cada ponto da versão antiga é comparado com o de mesmo `suspensionId` na nova. Quem dá o veredito é o `stackMapHash`, o mesmo valor que o Runtime confere, e assim os dois sempre concordam. O hash só diz que algo mudou. O motivo vem da comparação dos campos, e todos os motivos de um ponto são listados.

| Situação | Resultado | Código |
|---|---|---|
| O Workflow ou o ponto antigo não existe na versão nova | incompatível | `1` |
| O hash do ponto mudou: a espécie (Step ou `sleep`), o nome do Step, os tipos dos parâmetros, o tipo de retorno ou as Variáveis vivas | incompatível | `1` |
| O hash mudou e os campos são os mesmos: arquivo editado ou gravado por outra versão do compilador | incompatível | `1` |
| Os campos mudaram e o hash é o mesmo: arquivo editado | aviso | `0` |
| Workflow ou ponto que só existe na versão nova | aviso | `0` |
| Arquivo que não abre ou não é um `metadata.json` do Dormant | erro de uso | `2` |

O diagnóstico e os avisos saem em `stderr`. Sem incompatibilidades, um resumo sai em `stdout`.

**O que a comparação não vê.** O `suspensionId` é a posição do ponto no fonte. Um ponto inserido no meio desloca os seguintes, e cada um passa a ser comparado com o vizinho. Em geral isso aparece como incompatibilidade. Se os dois vizinhos têm o mesmo Stack map (dois `sleep`s seguidos com as mesmas Variáveis vivas, por exemplo), a comparação e o Runtime os aceitam, e a execução antiga retoma no ponto que ocupa aquela posição. O aviso de ponto novo é o sinal para conferir.

A comparação também não olha o que o código faz com as Variáveis vivas. "Compatível" quer dizer que o Checkpoint tem tudo de que a versão nova precisa para continuar, e não que o resultado seria o de alguma das versões sozinha. Uma constante mostra a diferença:

```ts
const preco = 500; // a versão nova troca por 700
const pago = await cobrarPreco(pedido, preco);
await sleep(3 * DIA);
return pago === preco;
```

A Propagação de constantes tira `preco` do Checkpoint (Seção 7.7), e o Stack map das duas versões é o mesmo. Uma execução que pagou 500 e estava na espera retoma comparando com 700 e devolve `false`, embora cada versão, do começo ao fim, devolva `true`. É a mesma propriedade que deixa corrigir o código de uma execução em andamento, vista pelo lado ruim: o que vem depois do Ponto de suspensão é sempre o da versão nova. O Replay para com `ReplayDivergenceError` no mesmo caso, porque compara os argumentos do Step. Se o valor precisa ser o do início da execução, ele tem de vir de um parâmetro ou do retorno de um Step, que a análise não considera constantes.

### 7.9 Arquivos mistos: o modo `--islands` (Entrega 4)

Um Step de verdade usa SDKs, classes, closures e tudo o que o Dormant deixa de fora. Com `--islands`, os Steps são escritos em TypeScript livre, no mesmo arquivo dos Workflows. O Dormant compila só os Workflows, e o `tsc` compila o arquivo inteiro, sem nenhuma alteração:

```mermaid
flowchart LR
    SRC["app.ts"] --> TSC["tsc"] --> JS["out/app.js<br/>Steps e o resto"]
    SRC --> ISL["dormant build<br/>--islands"] --> SIB["out/app.dormant.js<br/>Workflows"]
    SIB -->|"import * as $user"| JS
    SIB --> RT["out/dormant-runtime.js"]
```

```sh
tsc app.ts --outDir out --target es2022 --module nodenext --strict
dormant build --islands app.ts -o out
node out/app.dormant.js --fn comprar --args '[["livro"]]' --checkpoint c.json
```

O módulo gerado vai ao lado do módulo do `tsc`, e por isso é chamado de **módulo irmão**. Ele tem a mesma CLI, o mesmo Checkpoint e o mesmo `metadata.json` da Seção 7.6. A ordem dos dois comandos não importa. A saída do `tsc` precisa ser ESM (`"type": "module"` no `package.json` do projeto).

**Ilhas e água.** Uma *Island Grammar* descreve em detalhe só as construções que interessam (as **ilhas**) e trata o resto do arquivo como **água**, que se atravessa sem entender. `parse_islands`, em `src/island/`, conhece duas ilhas:

| No nível superior do arquivo | O que é lido |
|---|---|
| Função com `"use workflow";` | A função inteira, pelo parser da Entrega 2. Um erro dentro dela é erro do arquivo, com linha e coluna |
| Função exportada com `"use step";` | A assinatura, que só usa tipos do Dormant. O corpo é água |
| Qualquer outra coisa | Nada: é água |

Para atravessar a água basta saber onde cada `{` fecha. O scanner reconhece comentários, strings e templates, com `${ }` aninhados, porque uma chave ou uma diretiva dentro deles é só texto.

**O censo.** O perigo desse método é o silêncio: um Workflow com um engano na forma viraria água e sumiria da saída. Por isso todo literal de string do arquivo, com aspas simples ou duplas, cujo texto é exatamente `use workflow` ou `use step` precisa ser a diretiva de uma ilha. Se não é, o arquivo é recusado:

| Caso | Exemplo |
|---|---|
| A diretiva não é o primeiro comando de uma função de topo | Numa arrow function, num método, numa função aninhada, num `export default` ou depois de outro comando |
| A diretiva está incompleta | Com aspas simples, sem o `;`, ou seguida de outra coisa (`"use workflow", 1;`) |
| O texto é um valor | `registrar("use step")`, `case "use step":`, um membro de enum |
| O corpo de uma função de topo começa por algo muito parecido | `"use workflows"`, `"Use step"`, `"use worflow"` |

O censo não tenta descobrir se a string é uma diretiva fora do lugar ou um valor. Um palpite errado esconderia um Workflow, e recusar um valor legítimo custa pouco: o texto entre crases (`` `use step` ``), dentro de outra string ou num comentário é livre. A regra vale também no corpo dos Steps e no dos Workflows.

O último caso é o único que olha para textos parecidos. São ignorados maiúsculas, espaços e pontuação, e é aceita como engano uma letra trocada, a mais, a menos ou fora de ordem. Diretivas de outras ferramentas, como `"use strict"` e `"use client"`, ficam longe o bastante e passam. Um Step sem `export` e uma chave que não fecha também são erros.

**O que um Workflow enxerga.** Os Steps e o prelúdio. Uma função comum do arquivo é TypeScript, cuja pureza o verificador não conhece, e chamá-la é erro. O prelúdio é só do compilador: para o `tsc`, o arquivo declara os tipos e nomes que usa (`type int = number;`, `declare function sleep(ms: int): Promise<void>;`), e os Steps não o têm em execução. Se o arquivo tem um `idiv` próprio, o mesmo texto num Workflow quer dizer uma coisa para o `tsc` e outra para o Dormant. Para isso não passar em silêncio, um nome do prelúdio usado num Workflow só é aceito em dois casos: o arquivo o declara no topo com `declare function`, `declare const` ou `declare let`, e aí o próprio `tsc` não deixa existir outro; ou o nome não aparece fora dos Workflows, a não ser como propriedade (`contas.idiv`), em textos e em comentários. Como no censo, a regra não tenta adivinhar se o nome solto é uma variável, um parâmetro ou uma chave. O erro mostra a linha de `declare` que resolve o caso em que não há conflito. Os Steps podem ter o `sleep` deles, se nenhum Workflow usa o do prelúdio.

**A fronteira.** Para o `tsc`, `int` é `number`, e um `as any` deixa passar qualquer coisa. O Runtime confere então o retorno de cada Step externo contra o tipo declarado, elemento por elemento, antes que ele chegue ao Workflow:

```text
app.dormant.js: o Step `cotar` devolveu um valor fora do tipo declarado, `int[]`: em [1]: esperava int, veio 1.5
```

| Tipo declarado | O que é aceito |
|---|---|
| `int` | Inteiro finito. `NaN`, que um cálculo do Dormant pode produzir, aqui é recusado: vindo de um Step, é quase sempre um engano |
| `float` | Qualquer número |
| `string` | String sem metade de um par de surrogates |
| `T[]` | Um array de verdade, sem buracos, com todos os elementos do tipo `T`. É lido pela posição, e não pelo iterador |
| `void` | Qualquer valor, que é descartado. Em TypeScript, `void` diz que quem chama não deve usar o retorno, e não que ele é `undefined` |

O valor recusado encerra com código `1`, e o Step continua pendente no Checkpoint. Como o Step já executou, retomar repete o efeito dele. O mesmo acontece se o Step lança um erro ou devolve uma Promise que nunca se resolve. Nesse último caso o Node desistiria sozinho, com o código `13`; o módulo gerado percebe que não há mais nada em andamento no processo, cita o Step e sai com `1`. Se algo continua em andamento, como um `setInterval`, não há como saber que o Step parou, e o processo espera. As listas são copiadas nos dois sentidos: o que o Step alterar numa lista que recebeu ou devolveu não chega ao Workflow nem ao Checkpoint.

**Limitação: expressões regulares.** Saber se um `/` divide ou abre uma regex exige a gramática inteira do TypeScript, e o scanner trata todo `/` como símbolo. Uma regex com aspas, crases ou chaves desequilibradas (`/"/g`) desencontra a leitura. Em geral isso aparece como erro, e a mensagem cita as expressões regulares. Pode passar despercebido se o desencontro se desfizer adiante: uma regex com `/*` dentro, por exemplo, abre um comentário que acaba no próximo `*/`, e o que houver entre os dois some. A saída é escrever a regex com `new RegExp("...")` ou deixá-la noutro arquivo. O Effect set impresso por `dormant check --islands` mostra quais Workflows foram vistos.

`dormant run` recusa `--islands`, porque o interpretador não executa TypeScript.

## 8. Escopo da primeira versão

**Fora da primeira versão:**

- `await` dentro de laços ou blocos aninhados;
- Workflow chamando outro Workflow (composição aninhada de Workflows);
- igualdade (`===`/`!==`) entre listas e comparação ordenada (`<`/`>`) entre strings;
- `try`/`catch`;
- steps em paralelo (o `await` é uma pausa sequencial, não concorrência);
- objetos e classes;
- closures;
- generics e union types;
- módulos (no modo `--islands`, a parte em TypeScript pode importar; Seção 7.9);
- Migração de execuções em andamento para uma nova versão do Workflow (a v1 só detecta a incompatibilidade; Seção 4.2).

**Closures** são o corte menos óbvio. Para salvar uma closure viva numa pausa seria preciso salvar o seu código, que pode mudar entre versões, e as variáveis que ela captura, que podem ser compartilhadas com outras closures (salvá-las separadamente criaria cópias e mudaria o comportamento). O caminho de evolução já está mapeado:

1. Permitir closures, proibindo apenas que uma closure esteja **viva num ponto de suspensão**. A própria análise de liveness verifica isso, numa regra análoga à exigência de `Send` para valores mantidos através de um `.await` em Rust.
2. Depois, aplicar **defuncionalização** (Reynolds) para torná-las serializáveis.

## 9. Estratégia de testes

- **Testes do parser e do verificador de tipos** (`cargo test`): programas válidos, com a AST esperada, e inválidos, com as mensagens de erro esperadas. Os programas do verificador ficam em `tests/fixtures/semantic/`, e os aceitos também passam pelo `tsc`.
- **Testes diferenciais** (`tests/differential.rs`)**:** o mesmo programa executado (a) como TypeScript comum no Node (o oráculo da Seção 7.3), (b) no interpretador do Dormant e (c) compilado; as saídas devem coincidir, com e sem reinícios. Erros de execução ficam fora do oráculo e são comparados só entre (b) e (c).
- **Programas gerados** (`tests/opt_differential.rs`)**:** um gerador determinístico escreve 120 programas, com 1.800 execuções, e compara o interpretador, que não otimiza, com o JavaScript otimizado, inclusive nas mensagens de erro e na retomada a partir de cada Checkpoint. As execuções sem erro também passam pelo oráculo.
- **Testes de retomada:** para cada ponto de suspensão de um programa, interromper a execução naquele ponto, retomar, e verificar que a saída final é a mesma de uma execução sem interrupções, tanto no replay quanto no snapshot.
- **Testes de compatibilidade** (`tests/evolution.rs` e `tests/compat_cli.rs`)**:** pares de versões de um mesmo Workflow, com os Pontos de suspensão que o diagnóstico deve apontar como incompatíveis (ou nenhum). Cada par também é executado: a versão antiga para em cada ponto, e o Runtime da nova precisa recusar exatamente os pontos que o `dormant compat` apontou.
- **Testes do Effect set:** Steps em código que a propagação de constantes e a remoção de blocos inalcançáveis provam inalcançável saem do Effect set refinado; os demais permanecem.
- **Testes do modo `--islands`** (`tests/islands.rs`, `tests/islands_cli.rs` e `tests/islands_tsc.rs`)**:** o mesmo Workflow, cercado de pedaços de TypeScript escolhidos para confundir o scanner, precisa dar a mesma AST que sozinho. O arquivo cortado em cada byte não pode travar o scanner. A fronteira do Runtime é testada com um módulo já em JavaScript, e um teste à parte usa o `tsc` real.

## 10. Referências

**Sistemas de workflows duráveis**

- Temporal — documentação: <https://docs.temporal.io>
- Vercel Workflow — como funciona a transformação de código: <https://workflow-sdk.dev/docs/how-it-works/code-transform>
- Cloudflare Workflows — regras de workflows: <https://developers.cloudflare.com/workflows/build/rules-of-workflows>
- Restate — execução durável: <https://docs.restate.dev/concepts/durable_execution>
- pi-durable (Earendil): <https://github.com/earendil-works/pi> e <https://earendil.com/posts/pi-durable/>
- Effect — workflows e cluster: <https://effect.website>
- OpenCode 2 (Anomaly) — durabilidade de sessões de agente por log de eventos: <https://anoma.ly/notes/opencode-2-0/>

**Transformação de código em máquinas de estados**

- Compilador de C# (Roslyn) — geração de máquinas de estados para `async`/`await`: <https://github.com/dotnet/roslyn>
- regenerator — transformação de generators e `async` em máquinas de estados em JavaScript: <https://github.com/facebook/regenerator>
- A. Zakai, *Emscripten: An LLVM-to-JavaScript Compiler* — o Relooper, que reconstrói laços e desvios a partir de saltos: <https://github.com/emscripten-core/emscripten/blob/main/docs/paper.pdf>
- Servidor web do Racket — continuações serializáveis geradas pelo compilador.

**Implementação**

- `nom` — parser combinators em Rust: <https://github.com/rust-bakery/nom>
- L. Moonen, *Generating Robust Parsers using Island Grammars*, WCRE 2001: <https://ir.cwi.nl/pub/4325>
- MiniC — a linguagem de referência da disciplina, em Rust: <https://github.com/rbonifacio/MiniC>

**Livros**

- K. Cooper, L. Torczon. *Engineering a Compiler*.
- F. Nielson, H. R. Nielson, C. Hankin. *Principles of Program Analysis*.
- B. Pierce. *Types and Programming Languages*.
