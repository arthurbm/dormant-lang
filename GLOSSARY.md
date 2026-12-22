# Dormant

Vocabulário do Dormant: um subconjunto de TypeScript para workflows duráveis, desenvolvido como projeto da disciplina de Construção de Compiladores (CIn-UFPE, 2026.2).

## Durabilidade

**Workflow**:
Função marcada com a diretiva `"use workflow"` cuja execução sobrevive a reinícios do processo; só causa efeitos colaterais chamando Steps.
_Avoid_: job, fluxo, task

**Step**:
Função marcada com a diretiva `"use step"`; a única unidade de efeito colateral de um Workflow, cujo resultado fica registrado.
_Avoid_: passo, activity, tarefa

**Ponto de suspensão**:
Um lugar do Workflow onde a execução pode pausar e ser retomada depois, possivelmente em outro processo: um `await` de Step ou um `sleep`.
_Avoid_: pausa, yield

**Replay**:
Estratégia de retomada que reexecuta o Workflow desde o início, devolvendo de um log os resultados dos Steps já concluídos.
_Avoid_: reexecução, journaling

**Snapshot**:
Estratégia de retomada que, em cada Ponto de suspensão, salva um Checkpoint e, ao retomar, continua dali sem reexecutar nada.
_Avoid_: fotografia

**Checkpoint**:
O registro salvo por um Snapshot: o estado atual da máquina de estados e os valores das variáveis vivas naquele Ponto de suspensão.
_Avoid_: dump, imagem da memória

**Variável viva**:
Uma variável cujo valor ainda pode ser lido depois de um ponto do programa. Num Ponto de suspensão, as variáveis vivas são o conteúdo do Checkpoint.
_Avoid_: estado vivo, variável ativa

**Stack map**:
A tabela que o compilador emite para cada Workflow: para cada Ponto de suspensão, as variáveis vivas e seus tipos. Descreve o conteúdo dos Checkpoints; o termo vem dos coletores de lixo e compiladores de runtime (como o LLVM), embora aqui os valores fiquem num Checkpoint, e não numa pilha.
_Avoid_: Layout de Checkpoints, schema, formato do estado, continuation frame

**Migração**:
A conversão dos Checkpoints de execuções em andamento para o Stack map de uma nova versão do Workflow.
_Avoid_: upgrade

**Effect set**:
O conjunto de Steps que um Workflow pode chamar e, portanto, o conjunto de efeitos colaterais que ele pode causar (da literatura de *Type and Effect Systems*). É *conservador* no verificador e *refinado* depois das otimizações.
_Avoid_: Manifesto de Steps, permissões, capacidades, allowlist

## Linguagem

**Runtime**:
O programa que executa o JavaScript gerado pelo compilador: agenda os `sleep`s, chama os Steps e persiste os Checkpoints.
_Avoid_: engine, motor

## Arquivos mistos

**Ilha**:
Uma função que o modo `--islands` reconhece num arquivo TypeScript: um Workflow, lido inteiro, ou um Step externo, do qual só a assinatura é lida (da literatura de *Island Grammars*).
_Avoid_: bloco Dormant, região

**Água**:
Tudo o que não é ilha num arquivo misto, inclusive o corpo dos Steps externos. O Dormant a atravessa sem entender, e quem a compila é o `tsc`.
_Avoid_: resto, código estrangeiro

**Step externo**:
Um Step cujo corpo é TypeScript livre, fora do alcance do compilador. O Runtime confere o retorno dele contra o tipo declarado.
_Avoid_: Step importado, Step nativo

**Módulo irmão**:
O arquivo `<arquivo>.dormant.js` que o Dormant gera ao lado do `<arquivo>.js` do `tsc`. Tem os Workflows e importa os Steps externos.
_Avoid_: wrapper, bundle

## Testes

**Oráculo**:
Quem diz a resposta certa num teste diferencial: o mesmo programa, executado como TypeScript comum no Node.
_Avoid_: gabarito, referência

## Roadmap

**Entrega**:
Uma das quatro etapas do projeto, uma por etapa do compilador: definição da linguagem; gramática + parser; tipos + interpretador; IR + otimização + geração de código.
_Avoid_: marco, milestone

**Compilador base**:
A parte de cada Entrega que é uma etapa completa de compilador mesmo sem durabilidade: parser, verificador de tipos, interpretador e TAC com otimizações para o subconjunto de TypeScript.
_Avoid_: núcleo, MVP

**Camada durável**:
A parte de cada Entrega construída sobre o Compilador base para dar suporte a Workflows (diretivas, regras de tipos, Replay, Snapshot).
_Avoid_: extensão, diferencial
