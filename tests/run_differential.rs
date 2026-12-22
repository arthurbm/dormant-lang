//! `dormant run` contra o oráculo: o mesmo programa, no interpretador e como
//! TypeScript comum no Node, imprime e devolve a mesma coisa, byte a byte
//! (issue #11).

mod common;

use common::durable::{Replay, Run};
use common::oracle::run_oracle;

const INVOICE: &str = "tests/fixtures/valid/invoice.ts";

/// Uma execução sem quedas precisa imprimir o mesmo que o oráculo.
#[track_caller]
fn assert_same_as_oracle(path: &str, function: &str, args: &str) {
    let expected = run_oracle(path, function, args).stdout;
    let run = Run::new(&Replay::new(path), function, args)
        .process(&[])
        .expect_code(0);
    assert_eq!(run.stdout, expected, "{path} {function} {args}");
    assert_eq!(run.stderr, "", "{path} {function} {args}");
}

#[test]
fn fatura_sem_quedas_imprime_o_mesmo_que_o_oraculo() {
    assert_same_as_oracle(INVOICE, "cobrar", "[42]");
}
