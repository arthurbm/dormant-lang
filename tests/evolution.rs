//! Mudar um Workflow com execuções em andamento (docs/design.md, seção 4.2;
//! issue #15). Cada par de versões passa pelo `dormant compat`, pela retomada
//! por Snapshot e pela retomada por Replay.

mod common;

use std::fs;

use common::cli::dormant_command;
use common::durable::{CRASHED, Executor, Finished, Replay, Run};
use common::snapshot::Snapshot;

/// As duas versões de `cobrar`, no fonte e compiladas.
struct Pair {
    sources: [String; 2],
    old: Snapshot,
    new: Snapshot,
}

impl Pair {
    #[track_caller]
    fn new(case: &str) -> Pair {
        let source = |name| format!("tests/fixtures/semantic/evolution/{case}/{name}.ts");
        let sources = [source("before"), source("after")];
        let [old, new] = sources.each_ref().map(Snapshot::build);
        Pair { sources, old, new }
    }

    fn compat(&self) -> Finished {
        Finished::of(
            dormant_command()
                .arg("compat")
                .args([self.old.metadata(), self.new.metadata()]),
        )
    }

    /// Para uma execução da versão antiga no `n`-ésimo Ponto de suspensão e a
    /// retoma na nova, por Snapshot. Se a versão nova a recusa, confere que
    /// ela não executou nada e deixou o Checkpoint como estava.
    #[track_caller]
    fn resume_by_snapshot(&self, n: usize) -> Finished {
        let (out, state) = stop_and_resume(&self.old, &self.new, n);
        if out.code != Some(0) {
            assert_eq!(out.stdout, "");
            assert_eq!(state.before, state.after);
        }
        out
    }

    /// O mesmo, com o interpretador e o log.
    #[track_caller]
    fn resume_by_replay(&self, n: usize) -> Finished {
        let [old, new] = self.sources.each_ref().map(Replay::new);
        stop_and_resume(&old, &new, n).0
    }
}

/// O arquivo de estado antes e depois da retomada.
struct State {
    before: String,
    after: String,
}

#[track_caller]
fn stop_and_resume(old: &dyn Executor, new: &dyn Executor, n: usize) -> (Finished, State) {
    let stopped = Run::new(old, "cobrar", "[42]");
    let flags = ["--crash-after", &n.to_string()];
    stopped.process(&flags).expect_code(CRASHED);
    let resumed = Run::new(new, "cobrar", "[42]");
    fs::copy(&stopped.state.0, &resumed.state.0).unwrap();
    let read = |run: &Run| fs::read_to_string(&run.state.0).unwrap();
    let before = read(&resumed);
    let out = resumed.process(&[]);
    let after = read(&resumed);
    (out, State { before, after })
}

/// `valor + 500` virou `valor + 700`, e a execução parada no `sleep` já tinha
/// emitido a fatura com o total antigo.
#[test]
fn mudar_uma_conta_ja_feita_nao_afeta_o_snapshot_e_quebra_o_replay() {
    let pair = Pair::new("recompute-total");
    let compat = pair.compat().expect_code(0);
    assert!(compat.stdout.starts_with("compatível"), "{compat:?}");
    assert_eq!(compat.stderr, "");

    // No `sleep`, só `fatura` está viva: ninguém refaz a conta.
    let snapshot = pair.resume_by_snapshot(3).expect_code(0);
    assert_eq!(
        snapshot.stdout,
        "Lembrete: a fatura fatura-42-4700 ainda não foi paga.\n\"em atraso\"\n"
    );

    // O Replay recomeça do início, e a conta nova não bate com o log.
    let replay = pair.resume_by_replay(3).expect_code(1);
    assert_eq!(replay.stdout, "");
    for mention in [
        "ReplayDivergenceError",
        "emitirFatura",
        "[42,4700]",
        "[42,4900]",
    ] {
        assert!(replay.stderr.contains(mention), "{}", replay.stderr);
    }
}

/// O total passou a ser calculado depois do `sleep`. Os Pontos de suspensão
/// são os mesmos, mas o Checkpoint antigo não tem `valor`.
#[test]
fn ler_outra_variavel_depois_do_sleep_e_incompativel_antes_do_deploy() {
    let pair = Pair::new("total-after-sleep");
    let compat = pair.compat().expect_code(1);
    assert_eq!(compat.stdout, "");
    let lines: Vec<_> = compat.stderr.lines().collect();
    assert_eq!(
        lines[..3],
        [
            "incompatível: Workflow `cobrar`, ponto #1 (`sleep`)",
            "  - `total: int` deixou de ser Variável viva, e o Checkpoint antigo ainda a guarda",
            "  - `valor: int` passou a ser Variável viva, e o Checkpoint antigo não a guarda",
        ]
    );
    assert!(!compat.stderr.contains("ponto #0"), "{}", compat.stderr);
    assert!(!compat.stderr.contains("ponto #2"), "{}", compat.stderr);

    // Quem ignorar o aviso encontra a mesma recusa na retomada.
    let snapshot = pair.resume_by_snapshot(2).expect_code(1);
    for mention in ["retomada recusada", "Stack map", "ponto #1", "`cobrar`"] {
        assert!(snapshot.stderr.contains(mention), "{}", snapshot.stderr);
    }

    // A conta dá o mesmo resultado nas duas versões, e o Replay a refaz.
    let replay = pair.resume_by_replay(2).expect_code(0);
    assert_eq!(replay.stdout, "cobrando 4700 do pedido 42\n\"cobrado\"\n");
}

#[test]
fn o_runtime_recusa_exatamente_os_pontos_que_o_compat_aponta() {
    for (case, points) in [("recompute-total", 7), ("total-after-sleep", 3)] {
        let pair = Pair::new(case);
        let compat = pair.compat();
        for n in 1..=points {
            let refused = compat.stderr.contains(&format!("ponto #{} ", n - 1));
            let out = pair.resume_by_snapshot(n);
            assert_eq!(out.code, Some(i32::from(refused)), "{case}, {n}: {out:?}");
        }
    }
}

/// Acabou: não há o que retomar, e o Checkpoint não diz o tipo que o retorno
/// tinha quando foi gravado.
#[test]
fn execucao_concluida_devolve_o_retorno_em_qualquer_versao() {
    let version = |return_type: &str, value: &str| {
        Snapshot::build_source(&format!(
            r#"export async function cobrar(pedido: int): Promise<{return_type}> {{
              "use workflow"; await sleep(1); return {value};
            }}"#
        ))
    };
    let results = [
        ("string", r#""pago""#, "\"pago\"\n"),
        ("int", "pedido", "42\n"),
        ("float[]", "[0.5, -0.0]", "[0.5,{\"$dormant\":\"-0\"}]\n"),
        ("boolean", "true", "true\n"),
    ];
    let new = version("int[][]", "[[pedido]]");
    for (return_type, value, stdout) in results {
        let old = version(return_type, value);
        let finished = Run::new(&old, "cobrar", "[42]");
        assert_eq!(finished.process(&[]).expect_code(0).stdout, stdout);
        let reopened = Run::new(&new, "cobrar", "[42]");
        fs::copy(&finished.state.0, &reopened.state.0).unwrap();
        assert_eq!(reopened.process(&[]).expect_code(0).stdout, stdout);
    }
}

/// Um limite da comparação (docs/design.md, seção 7.8). A constante não está
/// no Checkpoint, e a retomada usa a da versão nova: o preço cobrado é um, e o
/// comparado depois da espera é outro. Nenhuma das duas versões, sozinha,
/// devolveria `false`.
#[test]
fn uma_constante_mudada_vale_para_o_que_vem_depois_da_retomada() {
    let pair = Pair::new("constant-across-sleep");
    pair.compat().expect_code(0);
    for version in [&pair.old, &pair.new] {
        let out = Run::new(version, "cobrar", "[42]").process(&[]);
        assert!(out.expect_code(0).stdout.ends_with("true\n"));
    }
    let out = pair.resume_by_snapshot(2).expect_code(0);
    assert_eq!(out.stdout, "false\n");
    let out = pair.resume_by_replay(2).expect_code(1);
    assert!(
        out.stderr.contains("ReplayDivergenceError"),
        "{}",
        out.stderr
    );
}
