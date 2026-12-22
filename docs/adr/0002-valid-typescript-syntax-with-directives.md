---
status: accepted
---

# Sintaxe: subconjunto de TypeScript válido, com diretivas

Todo programa Dormant é TypeScript válido: workflows e steps são marcados pelas diretivas `"use workflow"` e `"use step"` (como no Vercel Workflow) e `sleep()`, `int`, `float` etc. vêm de um prelúdio declarado em TS. O Dormant é, portanto, um **subconjunto sintático de TypeScript com semântica estendida** (o mesmo texto, compilado pelo Dormant, se torna durável), não um superset. A meta é compatibilidade em três níveis: sintático (o parser do TS aceita), de tipos (o `tsc` aceita, via prelúdio) e semântico (sem reinícios, rodar no Bun dá o mesmo resultado — base dos testes diferenciais).

## Considered Options

- **Palavras-chave novas (`workflow function`, `step`)**: mais explícito, mas perde editores, `tsc` e execução no Bun, e cada palavra nova vira decisão a justificar.
- **Sintaxe totalmente nova**: muito ambicioso sem ganho para a tese, que está na semântica (como pausar e retomar), não na sintaxe.
- **Superset de TypeScript**: exigiria implementar o TS inteiro.

## Consequences

- O nível 3 de compatibilidade fixa a semântica dos números. O operador `/` sempre devolve `float`, a divisão inteira fica em `idiv(a, b)` no prelúdio, valores `int` sofrem promoção implícita para `float` quando esperado e o interpretador opera em `f64` como o JavaScript (ver ADR 0006).
- O modo opcional `--islands` (ADR 0006) permite misturar Steps escritos em TypeScript livre no mesmo arquivo sem alterar a gramática estrita da Entrega 2.
- A mesma sintaxe serve para o caminho pós-semestre (um transform de TypeScript real), sem retrabalho.
