//! O verificador: Workflows, Steps, `await` e pureza das auxiliares.

mod semantic_support;

use dormant::Ty;
use dormant::checker::{ExternalStepDecl, check_program_with_external_steps};
use dormant::parse_program;
use dormant::typed::{
    ExprKind, Purity, StepBody, Stmt, SuspensionId, TypedProgram, VarId, WorkflowStmt,
};
use semantic_support::{accepts, check, expr, rejects, var};

const STEPS: &str = "
  async function ler(x: int): Promise<int> { \"use step\"; return x; }
  async function avisar(): Promise<void> { \"use step\"; }
";

/// Um Workflow `w(p: int): Promise<void>` com os Steps `ler` e `avisar`.
fn in_workflow(body: &str) -> String {
    format!("{STEPS} async function w(p: int): Promise<void> {{ \"use workflow\"; {body} }}")
}

// Assinaturas de Workflows e Steps

#[test]
fn workflow_e_step_exigem_async_e_promise() {
    for directive in ["use workflow", "use step"] {
        accepts(&format!(
            "async function f(): Promise<int> {{ \"{directive}\"; return 1; }}"
        ));
        let message = rejects(
            &format!("function f(): Promise<int> {{ \"{directive}\"; return 1; }}"),
            "f",
            "f",
        );
        assert!(message.contains("async"), "{message}");
        let message = rejects(
            &format!("async function f(): int {{ \"{directive}\"; return 1; }}"),
            "f",
            "f",
        );
        assert!(message.contains("Promise<int>"), "{message}");
        rejects(
            &format!("async function f(): Promise<Promise<int>> {{ \"{directive}\"; return 1; }}"),
            "f",
            "Promise",
        );
    }
}

#[test]
fn return_de_workflow_e_step_e_conferido_contra_o_t_de_promise() {
    let program = accepts(
        "async function f(): Promise<float> { \"use step\"; return 1; }
         async function w(): Promise<int[]> { \"use workflow\"; return []; }",
    );
    assert_eq!(program.step("f").unwrap().signature.return_type, Ty::Float);
    let list = Ty::List(Box::new(Ty::Int));
    assert_eq!(program.workflow("w").unwrap().signature.return_type, list);
    rejects(
        "async function f(): Promise<int> { \"use step\"; return \"a\"; }",
        "f",
        "return",
    );
    rejects(
        "async function f(): Promise<int> { \"use workflow\"; }",
        "f",
        "return",
    );
}

#[test]
fn auxiliar_sem_diretiva_nao_pode_ser_async_nem_devolver_promise() {
    let message = rejects("async function f(): void {}", "f", "f");
    assert!(message.contains("async"), "{message}");
    let message = rejects("function f(): Promise<void> {}", "f", "f");
    assert!(message.contains("Promise"), "{message}");
}

// `await` e Pontos de suspensão

#[test]
fn awaits_viram_comandos_numerados_na_ordem_do_fonte() {
    let program = accepts(&in_workflow(
        "const a = await ler(p);
         let b: float = 0.5;
         b = await ler(a + 1);
         await sleep(2 * SEGUNDO);
         await avisar();",
    ));
    let workflow = program.workflow("w").unwrap();
    let suspensions: Vec<_> = workflow
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            WorkflowStmt::StepCall {
                suspension_id,
                dst,
                step,
                ..
            } => Some((suspension_id.0, step.as_str(), *dst)),
            WorkflowStmt::Sleep { suspension_id, .. } => Some((suspension_id.0, "sleep", None)),
            WorkflowStmt::Stmt(_) => None,
        })
        .collect();
    // `p` é a variável 0, `a` a 1 e `b` a 2.
    assert_eq!(
        suspensions,
        [
            (0, "ler", Some(VarId(1))),
            (1, "ler", Some(VarId(2))),
            (2, "sleep", None),
            (3, "avisar", None),
        ]
    );
    // O `int` de `ler` cabe num `float`: a promoção se deduz dos dois tipos.
    assert_eq!(var(&workflow.vars, "b").ty, Ty::Float);
}

#[test]
fn a_numeracao_recomeca_em_cada_workflow_e_conta_pontos_inalcancaveis() {
    let program = accepts(&format!(
        "{STEPS}
         async function a(): Promise<int> {{ \"use workflow\"; return 1; await avisar(); }}
         async function b(): Promise<void> {{ \"use workflow\"; await sleep(1); }}"
    ));
    assert!(matches!(
        program.workflow("a").unwrap().body[1],
        WorkflowStmt::StepCall {
            suspension_id: SuspensionId(0),
            ..
        }
    ));
    assert!(matches!(
        program.workflow("b").unwrap().body[0],
        WorkflowStmt::Sleep {
            suspension_id: SuspensionId(0),
            ..
        }
    ));
}

#[test]
fn resultado_de_sleep_e_void_atribuido_logo_depois() {
    let program = accepts(&in_workflow("const x = await sleep(1);"));
    let body = &program.workflow("w").unwrap().body;
    assert!(matches!(body[0], WorkflowStmt::Sleep { .. }));
    assert_eq!(
        body[1],
        WorkflowStmt::Stmt(Stmt::Assign {
            var: VarId(1),
            value: expr(ExprKind::Void, Ty::Void),
        })
    );
}

#[test]
fn tipos_do_await_sao_conferidos() {
    rejects(&in_workflow("const x: string = await ler(p);"), "w", "x");
    rejects(&in_workflow("let x = \"a\"; x = await ler(p);"), "w", "x");
    rejects(&in_workflow("const x: int = await sleep(1);"), "w", "x");
    rejects(&in_workflow("await ler();"), "w", "ler");
    rejects(&in_workflow("await ler(\"a\");"), "w", "ler");
    rejects(&in_workflow("await sleep(1.5);"), "w", "sleep");
    rejects(&in_workflow("await sleep();"), "w", "sleep");
    rejects(&in_workflow("const x = await ler(x);"), "w", "x");
    rejects(&in_workflow("const x = 1; x = await ler(p);"), "w", "x");
}

#[test]
fn await_so_no_nivel_superior_do_workflow() {
    for body in [
        "if (true) { await avisar(); }",
        "if (true) {} else { await avisar(); }",
        "while (p > 0) { await avisar(); }",
        "if (true) { const x = await ler(1); }",
        "let x = 1; if (true) { x = await ler(1); }",
    ] {
        let message = rejects(&in_workflow(body), "w", "await");
        assert!(message.contains("nível superior"), "{message}");
    }
    rejects("function f(): void { await sleep(1); }", "f", "await");
    for call in ["await avisar();", "await sleep(1);"] {
        rejects(
            &format!("{STEPS} async function s(): Promise<void> {{ \"use step\"; {call} }}"),
            "s",
            "await",
        );
    }
}

#[test]
fn await_so_de_step_e_de_sleep() {
    let helper = "function dobro(x: int): int { return x * 2; }";
    for (awaited, symbol) in [
        ("dobro(1)", "dobro"),
        ("p", "await"),
        ("1 + 2", "await"),
        ("w(1)", "w"),
        ("console.log(1)", "console.log"),
        ("idiv(1, 2)", "idiv"),
        ("inexistente()", "inexistente"),
    ] {
        rejects(
            &format!("{helper} {}", in_workflow(&format!("await {awaited};"))),
            "w",
            symbol,
        );
    }
}

// Matriz de chamadas

#[test]
fn step_e_sleep_sem_await_sao_recusados_no_workflow() {
    for (body, symbol) in [
        ("ler(1);", "ler"),
        ("const x = ler(1);", "ler"),
        ("const x = 1 + ler(1);", "ler"),
        ("if (true) { avisar(); }", "avisar"),
        ("sleep(1);", "sleep"),
    ] {
        let message = rejects(&in_workflow(body), "w", symbol);
        assert!(message.contains("await"), "{message}");
    }
}

#[test]
fn step_e_auxiliar_nao_chamam_step_sleep_nem_workflow() {
    for call in ["avisar", "sleep", "w"] {
        let args = if call == "avisar" { "" } else { "1" };
        rejects(
            &format!(
                "{} async function s(): Promise<void> {{ \"use step\"; {call}({args}); }}",
                in_workflow("")
            ),
            "s",
            call,
        );
        rejects(
            &format!(
                "{} function h(): void {{ {call}({args}); }}",
                in_workflow("")
            ),
            "h",
            call,
        );
    }
}

#[test]
fn workflow_nao_chama_outro_workflow() {
    let other = "async function outro(): Promise<void> { \"use workflow\"; }";
    for call in ["await outro();", "outro();"] {
        rejects(&format!("{other} {}", in_workflow(call)), "w", "outro");
    }
}

// Pureza

fn purity(program: &TypedProgram, helper: &str) -> Purity {
    program.helper(helper).unwrap().purity
}

#[test]
fn pureza_direta_de_cada_construcao() {
    for (body, expected) in [
        ("const x = n + 1; if (x > 2) { return; }", Purity::Pure),
        ("const xs = [n, n / 2];", Purity::Pure),
        ("while (n > 0) { n = n - 1; }", Purity::MayTrap),
        ("const x = idiv(n, 2);", Purity::MayTrap),
        ("const x = n % 2;", Purity::MayTrap),
        ("const xs = [1]; const x = xs[n];", Purity::MayTrap),
        ("if (n > 0) { const x = [-(n % 2)]; }", Purity::MayTrap),
        ("console.log(n);", Purity::Impure),
        ("while (n > 0) { console.log(n % 2); }", Purity::Impure),
        (
            "if (n > 0) {} else if (n < 0) { console.log(n); }",
            Purity::Impure,
        ),
    ] {
        let program = accepts(&format!("function f(n: int): void {{ {body} }}"));
        assert_eq!(purity(&program, "f"), expected, "{body}");
    }
}

#[test]
fn pureza_se_propaga_pelo_grafo_de_chamadas() {
    let program = accepts(
        "function a(): void { b(); }
         function b(): void { c(); }
         function c(): void { console.log(1); }
         function d(n: int): int { return e(n); }
         function e(n: int): int { return n % 2; }
         function g(): int { return 1 + h(); }
         function h(): int { return 1; }",
    );
    for name in ["a", "b", "c"] {
        assert_eq!(purity(&program, name), Purity::Impure, "{name}");
    }
    for name in ["d", "e"] {
        assert_eq!(purity(&program, name), Purity::MayTrap, "{name}");
    }
    for name in ["g", "h"] {
        assert_eq!(purity(&program, name), Purity::Pure, "{name}");
    }
}

#[test]
fn recursao_direta_ou_mutua_pode_nao_terminar() {
    let program = accepts(
        "function fat(n: int): int { if (n < 2) { return 1; } return n * fat(n - 1); }
         function par(n: int): boolean { if (n === 0) { return true; } return impar(n - 1); }
         function impar(n: int): boolean { if (n === 0) { return false; } return par(n - 1); }
         function usa(): boolean { return par(4); }
         function ruidosa(n: int): void { console.log(n); ruidosa(n); }",
    );
    for name in ["fat", "par", "impar", "usa"] {
        assert_eq!(purity(&program, name), Purity::MayTrap, "{name}");
    }
    assert_eq!(purity(&program, "ruidosa"), Purity::Impure);
}

#[test]
fn workflow_so_chama_auxiliar_sem_efeito_e_nao_imprime() {
    let helpers = "function pura(): int { return 1; }
                   function trava(n: int): int { return n % 2; }
                   function imprime(): void { console.log(1); }
                   function indireta(): void { imprime(); }";
    accepts(&format!(
        "{helpers} {}",
        in_workflow("const a = pura() + trava(p) + p % 2; while (a > 5) {}")
    ));
    for name in ["imprime", "indireta"] {
        let message = rejects(
            &format!("{helpers} {}", in_workflow(&format!("{name}();"))),
            "w",
            name,
        );
        assert!(message.contains("console.log"), "{message}");
    }
    rejects(&in_workflow("console.log(p);"), "w", "console.log");
    rejects(
        &in_workflow("if (p > 0) { console.log(p); }"),
        "w",
        "console.log",
    );
    // Um Step pode tudo isso.
    accepts(&format!(
        "{helpers} async function s(): Promise<void> {{ \"use step\"; indireta(); console.log(1); }}"
    ));
}

// Effect set conservador

#[test]
fn effect_set_lista_os_steps_na_ordem_da_primeira_ocorrencia() {
    let program = accepts(&in_workflow(
        "await avisar(); const x = await ler(1); await sleep(1); await avisar(); await ler(x);",
    ));
    assert_eq!(
        program.workflow("w").unwrap().effect_set(),
        ["avisar", "ler"]
    );
}

#[test]
fn effect_set_conservador_inclui_steps_depois_do_return() {
    let program = accepts(&in_workflow("return; await avisar();"));
    assert_eq!(program.workflow("w").unwrap().effect_set(), ["avisar"]);
}

// Steps externos (só com assinatura)

/// A assinatura de `source`, uma função cujo corpo é ignorado.
fn external(source: &str) -> ExternalStepDecl {
    let function = parse_program(source).unwrap().functions.remove(0);
    ExternalStepDecl {
        name: function.name,
        is_async: function.is_async,
        params: function.params,
        return_type: function.return_type,
    }
}

#[test]
fn workflow_e_verificado_contra_a_assinatura_de_um_step_externo() {
    let workflow = |arg: &str| {
        parse_program(&format!(
            "async function w(): Promise<string> {{
               \"use workflow\"; const r = await gerar({arg}); return r;
             }}"
        ))
        .unwrap()
    };
    let steps = [external("async function gerar(n: int): Promise<string> {}")];
    let program = check_program_with_external_steps(&workflow("1"), &steps).unwrap();
    let step = program.step("gerar").unwrap();
    assert_eq!(step.body, StepBody::External);
    assert!(step.signature.export);
    assert_eq!(program.workflow("w").unwrap().effect_set(), ["gerar"]);

    let errors = check_program_with_external_steps(&workflow("\"a\""), &steps).unwrap_err();
    assert_eq!(errors[0].symbol, "gerar");
}

#[test]
fn assinatura_de_step_externo_segue_as_mesmas_regras() {
    let empty = parse_program("").unwrap();
    for (source, symbol) in [
        ("function s(): Promise<int> {}", "s"),
        ("async function s(): int {}", "s"),
        ("async function s(x: any): Promise<int> {}", "any"),
        ("async function s(class: int): Promise<int> {}", "class"),
        ("async function s(x: int, x: int): Promise<int> {}", "x"),
        ("async function sleep(): Promise<int> {}", "sleep"),
    ] {
        let errors = check_program_with_external_steps(&empty, &[external(source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{source}: {errors:?}");
        assert_eq!(errors[0].symbol, symbol, "{source}");
    }
}

#[test]
fn erros_de_workflow_step_e_auxiliar_saem_na_ordem_do_fonte() {
    let errors = check(&format!(
        "{STEPS}
         async function w(): Promise<void> {{ \"use workflow\"; console.log(1); }}
         function h(): void {{ x(); }}
         async function s(): Promise<void> {{ \"use step\"; ler(1); }}"
    ))
    .unwrap_err();
    let functions: Vec<_> = errors.iter().map(|e| e.function.as_str()).collect();
    assert_eq!(functions, ["w", "h", "s"]);
}
