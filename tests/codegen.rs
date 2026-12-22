//! O gerador de JavaScript diante de um TAC que o abaixamento não produz, mas
//! as otimizações podem produzir: constantes no lugar de variáveis, blocos
//! removidos e Steps sem destino (issue #13).

mod common;

use std::fs;

use common::node::{assert_success, node};
use common::snapshot::TempDir;
use dormant::codegen::{RUNTIME_FILE, javascript, runtime};
use dormant::tac::{Constant, Instr, Operand, TacProgram, Terminator, lower};
use dormant::typed::UnaryOp;
use dormant::value::Value;
use dormant::{Ty, TypedProgram, check_program, parse_program};

/// Compila `source` com o TAC alterado por `optimize`, e roda o Workflow `f`,
/// sem argumentos, num processo só. Devolve o que ele imprimiu e o módulo.
#[track_caller]
fn run_optimized(source: &str, optimize: impl FnOnce(&mut TacProgram)) -> (String, String) {
    let program: TypedProgram = check_program(&parse_program(source).unwrap()).unwrap();
    let mut tac = lower(&program);
    optimize(&mut tac);
    let module = javascript(&program, &tac);

    let dir = TempDir::new("codegen");
    fs::write(dir.0.join("f.js"), &module).unwrap();
    fs::write(dir.0.join(RUNTIME_FILE), runtime()).unwrap();
    fs::write(dir.0.join("package.json"), "{\"type\":\"module\"}").unwrap();
    let output = node()
        .arg(dir.0.join("f.js"))
        .args(["--fn", "f", "--checkpoint"])
        .arg(dir.0.join("c.json"))
        .output()
        .unwrap();
    assert_success(&output);
    (String::from_utf8(output.stdout).unwrap(), module)
}

fn float(n: f64) -> Operand {
    Operand::Const(Constant {
        value: Value::Num(n),
        ty: Ty::Float,
    })
}

#[test]
fn constantes_de_qualquer_valor_viram_literais() {
    let (stdout, _) = run_optimized(
        r#"
        async function mostrar(a: float[], b: float, c: float): Promise<void> {
          "use step";
          console.log(a, b, c);
        }
        export async function f(): Promise<float[]> {
          "use workflow";
          const x = 1.0;
          const y = -x;
          const z = x - x;
          await mostrar([x], y, z);
          return [x];
        }
        "#,
        |tac| {
            let special = [
                f64::NAN,
                f64::INFINITY,
                -f64::INFINITY,
                -0.0,
                -1.5,
                1e21,
                5e-324,
            ];
            for block in &mut tac.workflows[0].cfg.blocks {
                for instr in &mut block.instrs {
                    match instr {
                        Instr::ListLit { elements, .. } => {
                            *elements = special.iter().map(|n| float(*n)).collect();
                        }
                        Instr::Unary {
                            op: UnaryOp::Neg,
                            operand,
                            ..
                        } => *operand = float(-2.0),
                        Instr::Binary { lhs, rhs, .. } => {
                            *lhs = float(-3.0);
                            *rhs = float(-4.0);
                        }
                        _ => {}
                    }
                }
            }
        },
    );
    assert_eq!(
        stdout,
        "[NaN, Infinity, -Infinity, 0, -1.5, 1e+21, 5e-324] 2 1\n\
         [{\"$dormant\":\"NaN\"},{\"$dormant\":\"Infinity\"},{\"$dormant\":\"-Infinity\"},\
         {\"$dormant\":\"-0\"},-1.5,1e+21,5e-324]\n"
    );
}

#[test]
fn step_sem_destino_e_blocos_removidos_geram_uma_maquina_menor() {
    let source = r#"
        async function ler(n: int): Promise<int> { "use step"; console.log("ler", n); return n; }
        export async function f(): Promise<int> {
          "use workflow";
          const semUso = await ler(1);
          const simular = true;
          if (simular) { return 7; }
          const b = await ler(2);
          return b;
        }
        "#;
    let (_, whole) = run_optimized(source, |_| {});
    assert!(whole.contains("suspensionId: 1,"), "{whole}");

    let (stdout, module) = run_optimized(source, |tac| {
        let cfg = &mut tac.workflows[0].cfg;
        for block in &mut cfg.blocks {
            match &mut block.terminator {
                Terminator::StepCall { dst, .. } => *dst = None,
                Terminator::JumpIfFalse { next, .. } => {
                    block.terminator = Terminator::Jump { target: *next };
                }
                _ => {}
            }
        }
        cfg.remove_unreachable();
    });
    assert_eq!(stdout, "ler 1\n7\n");
    assert!(!module.contains("suspensionId: 1,"), "{module}");
    assert!(!module.contains("semUso"), "{module}");
}
