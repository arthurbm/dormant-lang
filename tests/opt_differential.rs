//! As otimizações não mudam o que um programa faz: centenas de Workflows
//! gerados rodam no interpretador, que não é otimizado, e no JavaScript
//! otimizado, e os dois imprimem, devolvem e falham do mesmo jeito (issue #14).
//!
//! O gerador é determinístico. Um caso que falhe se repete a cada execução, e a
//! mensagem traz o programa inteiro.

mod common;
mod semantic_support;

use std::fmt::Write as _;
use std::fs;
use std::panic::resume_unwind;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;

use common::durable::{Finished, TempPath};
use common::node::node;
use common::snapshot::TempDir;
use dormant::TypedProgram;
use dormant::codegen::{RUNTIME_FILE, javascript, runtime};
use dormant::interpreter::{RunError, RunOptions, run_workflow};
use dormant::opt::optimize;
use dormant::tac::{Instr, TacProgram, Terminator, lower};
use dormant::value::{Value, decode};
use semantic_support::accepts;
use serde::Deserialize;
use serde_json::json;

const PROGRAMS: u64 = 120;
const WORKFLOWS: usize = 5;
/// Todas as funções geradas têm os mesmos parâmetros.
const PARAMS: [(&str, Ty); 4] = [
    ("a", Ty::Int),
    ("b", Ty::Float),
    ("c", Ty::Bool),
    ("s", Ty::Str),
];

/// Os argumentos de cada Workflow, no codec JSON. Há zeros dos dois sinais e
/// `NaN`, que são onde uma conta dobrada mais erra.
fn arguments() -> [serde_json::Value; 3] {
    [
        json!([0, 0, false, ""]),
        json!([3, -1.5, true, "1"]),
        json!([-2, { "$dormant": "-0" }, true, "é"]),
    ]
}

/// O que uma execução fez.
#[derive(Debug, PartialEq, Eq, Deserialize)]
struct Outcome {
    lines: Vec<String>,
    result: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Compiled {
    whole: Outcome,
    /// Uma retomada a partir de cada Checkpoint.
    resumed: Vec<Outcome>,
    /// O fonte como TypeScript comum, se o programa não falha.
    plain: Option<Outcome>,
}

/// Quantos grupos de programas rodam ao mesmo tempo, cada um com o seu Node.
const WORKERS: u64 = 4;

#[test]
fn programas_gerados_fazem_o_mesmo_com_e_sem_otimizacoes() {
    let root = TempDir::new("generated");
    let summary = thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|worker| {
                let seeds = (worker..PROGRAMS).step_by(WORKERS as usize);
                scope.spawn(|| check_programs(seeds, &root.0))
            })
            .collect();
        let mut total = Summary::default();
        for worker in workers {
            total.merge(worker.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        total
    });

    // `--nocapture` mostra o que o corpus exercitou.
    println!("{summary:#?}");
    let Summary {
        runs,
        failed,
        resumed,
        before,
        after,
    } = &summary;
    assert_eq!(*runs, PROGRAMS as usize * WORKFLOWS * arguments().len());
    assert!(*failed > runs / 20 && *failed < runs / 2, "{summary:#?}");
    assert!(resumed > runs, "{summary:#?}");
    assert!(
        after.computations < before.computations * 9 / 10,
        "{summary:#?}"
    );
    assert!(after.branches < before.branches, "{summary:#?}");
    assert!(after.steps < before.steps, "{summary:#?}");
    assert!(
        after.discarded_results > before.discarded_results,
        "{summary:#?}"
    );
}

/// O que o corpus exercitou.
#[derive(Debug, Default)]
struct Summary {
    runs: usize,
    failed: usize,
    resumed: usize,
    before: Size,
    after: Size,
}

impl Summary {
    fn merge(&mut self, other: Summary) {
        self.runs += other.runs;
        self.failed += other.failed;
        self.resumed += other.resumed;
        self.before.merge(&other.before);
        self.after.merge(&other.after);
    }
}

/// Uma execução: os dados para o Node, o que o interpretador fez e o fonte.
struct Case {
    input: serde_json::Value,
    expected: Outcome,
    source: Rc<str>,
}

/// Gera um programa por semente e compara todas as execuções de todos.
fn check_programs(seeds: impl Iterator<Item = u64>, root: &Path) -> Summary {
    let mut summary = Summary::default();
    let mut cases = Vec::new();
    for seed in seeds {
        let source: Rc<str> = Generator::program(seed).into();
        let program = accepts(&source);
        let mut tac = lower(&program);
        summary.before.add(&tac);
        optimize(&mut tac);
        summary.after.add(&tac);
        let dir = root.join(seed.to_string());
        write_program(&dir, &source, &program, &tac);

        for workflow in &program.workflows {
            let types: Vec<_> = workflow.signature.params.iter().map(|p| &p.ty).collect();
            for args in arguments() {
                let values = args.as_array().unwrap().iter().zip(&types);
                let values = values.map(|(json, ty)| decode(json, ty).unwrap()).collect();
                let name = &workflow.signature.name;
                let expected = interpret(&program, name, values);
                let input = json!({
                    "dir": dir,
                    "workflow": name,
                    "types": types.iter().map(|ty| ty.to_string()).collect::<Vec<_>>(),
                    "args": args,
                    // `%` por zero e índice fora dos limites não são erros em
                    // JavaScript.
                    "oracle": expected.error.is_none(),
                });
                cases.push(Case {
                    input,
                    expected,
                    source: source.clone(),
                });
            }
        }
    }

    let compiled = run_in_node(&cases);
    assert_eq!(compiled.len(), cases.len());
    for (case, compiled) in cases.iter().zip(&compiled) {
        let Case {
            input,
            expected,
            source,
        } = case;
        let context = format!("{} {}\n{source}", input["workflow"], input["args"]);
        assert_eq!(compiled.whole, *expected, "{context}");
        for (point, outcome) in compiled.resumed.iter().enumerate() {
            assert_eq!(outcome, expected, "retomada {point}: {context}");
        }
        if let Some(plain) = &compiled.plain {
            assert_eq!(plain, expected, "oráculo: {context}");
        }
        summary.runs += 1;
        summary.failed += usize::from(expected.error.is_some());
        summary.resumed += compiled.resumed.len();
    }
    summary
}

/// O tamanho do TAC, para conferir que os passes tiveram o que fazer.
#[derive(Debug, Default)]
struct Size {
    computations: usize,
    branches: usize,
    steps: usize,
    discarded_results: usize,
}

impl Size {
    fn merge(&mut self, other: &Size) {
        self.computations += other.computations;
        self.branches += other.branches;
        self.steps += other.steps;
        self.discarded_results += other.discarded_results;
    }

    fn add(&mut self, tac: &TacProgram) {
        let functions = tac.workflows.iter().chain(&tac.steps).chain(&tac.helpers);
        for block in functions.flat_map(|function| &function.cfg.blocks) {
            let computes =
                |instr: &&Instr| !matches!(instr, Instr::Copy { .. } | Instr::Log { .. });
            self.computations += block.instrs.iter().filter(computes).count();
            match &block.terminator {
                Terminator::JumpIfFalse { .. } => self.branches += 1,
                Terminator::StepCall { dst, .. } => {
                    self.steps += 1;
                    self.discarded_results += usize::from(dst.is_none());
                }
                _ => {}
            }
        }
    }
}

fn write_program(dir: &Path, source: &str, program: &TypedProgram, tac: &TacProgram) {
    fs::create_dir_all(dir).unwrap();
    for (name, contents) in [
        ("program.js", javascript(program, tac)),
        (RUNTIME_FILE, runtime()),
        ("source.ts", source.to_string()),
        ("package.json", "{\"type\":\"module\"}".to_string()),
    ] {
        fs::write(dir.join(name), contents).unwrap();
    }
}

/// O interpretador força cada evento do log para o disco, e são milhares. A
/// durabilidade do log tem os seus testes; aqui ele vai para um disco em
/// memória, se o sistema tem um.
fn log_path() -> TempPath {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let in_memory = Path::new("/dev/shm");
    if !in_memory.is_dir() {
        return TempPath::new("generated-log");
    }
    let index = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("dormant-generated-log-{}-{index}", std::process::id());
    TempPath(in_memory.join(name))
}

fn interpret(program: &TypedProgram, workflow: &str, args: Vec<Value>) -> Outcome {
    let log = log_path();
    let options = RunOptions {
        time_scale: 1e12,
        crash: None,
    };
    let mut out = Vec::new();
    let workflow = program.workflow(workflow).unwrap();
    let result = run_workflow(program, workflow, args, &log.0, options, &mut out);
    let lines = String::from_utf8(out).unwrap();
    let (result, error) = match result {
        Ok(value) => (Some(serde_json::to_string(&value).unwrap()), None),
        Err(err @ RunError::Runtime(_)) => (None, Some(err.to_string())),
        Err(err) => panic!("{err}"),
    };
    Outcome {
        // Os textos gerados não têm quebra de linha.
        lines: lines.lines().map(String::from).collect(),
        result,
        error,
    }
}

fn run_in_node(cases: &[Case]) -> Vec<Compiled> {
    let inputs: Vec<_> = cases.iter().map(|case| &case.input).collect();
    let file = TempPath::with("cases", serde_json::to_vec(&inputs).unwrap());
    // O prazo de `Finished::of` importa aqui: uma otimização errada pode criar
    // um laço infinito.
    let out = Finished::of(
        node()
            .args(["--import", "./runtime/prelude.js", "tests/common/batch.mjs"])
            .arg(&file.0)
            .env("DORMANT_TIME_SCALE", "1000000000000"),
    )
    .expect_code(0);
    serde_json::from_str(&out.stdout).unwrap()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ty {
    Int,
    Float,
    Bool,
    Str,
    List,
}

impl Ty {
    const ALL: [Ty; 5] = [Ty::Int, Ty::Float, Ty::Bool, Ty::Str, Ty::List];

    fn text(self) -> &'static str {
        match self {
            Ty::Int => "int",
            Ty::Float => "float",
            Ty::Bool => "boolean",
            Ty::Str => "string",
            Ty::List => "int[]",
        }
    }
}

/// O que a função em construção pode fazer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Sem laços, `idiv`, `%` nem indexação: o verificador a dá por `Pure`.
    PureHelper,
    Helper,
    Step,
    Workflow,
}

struct Variable {
    name: String,
    ty: Ty,
    assignable: bool,
}

/// Escreve programas bem tipados que terminam. As variáveis têm nomes únicos,
/// e uma expressão já escrita pode aparecer de novo enquanto as variáveis dela
/// estiverem no escopo, o que dá trabalho à CSE.
struct Generator {
    state: u64,
    names: usize,
    out: String,
    role: Role,
    scope: Vec<Variable>,
    written: Vec<(Ty, String)>,
    loops: usize,
    /// As auxiliares já escritas: nome, tipo de retorno e se é `Pure`.
    helpers: Vec<(String, Ty, bool)>,
    steps: Vec<(String, Ty)>,
}

impl Generator {
    fn program(seed: u64) -> String {
        let mut generator = Generator {
            state: seed,
            names: 0,
            out: "async function mostrar(texto: string): Promise<void> \
                  { \"use step\"; console.log(texto); }\n"
                .to_string(),
            role: Role::Helper,
            scope: Vec::new(),
            written: Vec::new(),
            loops: 0,
            helpers: Vec::new(),
            steps: Vec::new(),
        };
        for index in 0..4 {
            let role = [Role::PureHelper, Role::Helper][index % 2];
            let (name, ty) = generator.function(role, 3);
            let is_pure = role == Role::PureHelper;
            generator.helpers.push((name, ty, is_pure));
        }
        for _ in 0..3 {
            let step = generator.function(Role::Step, 2);
            generator.steps.push(step);
        }
        for _ in 0..WORKFLOWS {
            generator.function(Role::Workflow, 9);
        }
        generator.out
    }

    /// SplitMix64: poucos bits de estado, e sementes vizinhas dão sequências
    /// sem relação.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn name(&mut self, prefix: &str) -> String {
        self.names += 1;
        format!("{prefix}{}", self.names)
    }

    fn function(&mut self, role: Role, stmts: usize) -> (String, Ty) {
        let ty = self.pick(&Ty::ALL);
        let name = self.name("f");
        self.role = role;
        self.written.clear();
        let params = PARAMS
            .map(|(name, ty)| format!("{name}: {}", ty.text()))
            .join(", ");
        self.scope = PARAMS
            .map(|(name, ty)| Variable {
                name: name.to_string(),
                ty,
                assignable: true,
            })
            .into();
        let result = ty.text();
        match role {
            Role::PureHelper | Role::Helper => {
                writeln!(self.out, "function {name}({params}): {result} {{").unwrap();
            }
            Role::Step | Role::Workflow => {
                let (export, directive) = match role {
                    Role::Step => ("", "use step"),
                    _ => ("export ", "use workflow"),
                };
                writeln!(
                    self.out,
                    "{export}async function {name}({params}): Promise<{result}> {{ \"{directive}\";"
                )
                .unwrap();
            }
        }
        for _ in 0..stmts {
            if role == Role::Workflow && self.chance(35) {
                self.suspension();
            } else {
                self.stmt(2, ty);
            }
        }
        self.show_some_variables();
        let value = self.expr(ty, 2);
        writeln!(self.out, "return {value};\n}}").unwrap();
        (name, ty)
    }

    /// Imprime metade das variáveis, para que um valor errado apareça. A outra
    /// metade pode ficar sem leitor, e é o que a DCE procura.
    fn show_some_variables(&mut self) {
        let mut shown = String::from("\"\"");
        for index in 0..self.scope.len() {
            if self.scope[index].ty != Ty::List && self.chance(50) {
                write!(shown, " + \" \" + {}", self.scope[index].name).unwrap();
            }
        }
        match self.role {
            Role::Step => writeln!(self.out, "console.log({shown});").unwrap(),
            Role::Workflow => writeln!(self.out, "await mostrar({shown});").unwrap(),
            Role::PureHelper | Role::Helper => {}
        }
    }

    fn suspension(&mut self) {
        if self.chance(25) {
            let duration = self.pick(&["1", "3 * DIA", "a * 0 + 5"]);
            writeln!(self.out, "await sleep({duration});").unwrap();
            return;
        }
        let index = self.below(self.steps.len());
        let (step, ty) = self.steps[index].clone();
        let args = self.args(2);
        let old = self.assignable(ty);
        if self.chance(20) {
            writeln!(self.out, "await {step}({args});").unwrap();
        } else if let (true, Some(old)) = (self.chance(50), old) {
            writeln!(self.out, "{old} = await {step}({args});").unwrap();
        } else {
            let name = self.name("v");
            writeln!(self.out, "const {name} = await {step}({args});").unwrap();
            self.declare(name, ty, false);
        }
    }

    fn declare(&mut self, name: String, ty: Ty, assignable: bool) {
        self.scope.push(Variable {
            name,
            ty,
            assignable,
        });
    }

    fn assignable(&mut self, ty: Ty) -> Option<String> {
        self.variable(|var| var.ty == ty && var.assignable)
    }

    fn variable(&mut self, wanted: impl Fn(&Variable) -> bool) -> Option<String> {
        let found: Vec<_> = self.scope.iter().filter(|var| wanted(var)).collect();
        let names: Vec<_> = found.iter().map(|var| var.name.clone()).collect();
        self.pick_recent(names)
    }

    /// Escolhe um item, em geral entre os últimos. Os defeitos de uma
    /// otimização aparecem quando o programa volta ao que acabou de escrever:
    /// lê de novo, sobrescreve, repete a conta.
    fn pick_recent<T>(&mut self, mut items: Vec<T>) -> Option<T> {
        if items.is_empty() {
            return None;
        }
        let recent = if self.chance(70) { 3 } else { items.len() };
        let index = items.len() - 1 - self.below(recent.min(items.len()));
        Some(items.swap_remove(index))
    }

    fn stmt(&mut self, depth: usize, result: Ty) {
        let ty = self.pick(&Ty::ALL);
        match self.below(100) {
            0..45 => {
                let value = self.value(ty);
                let keyword = self.pick(&["const", "let"]);
                let name = self.name("v");
                writeln!(self.out, "{keyword} {name}: {} = {value};", ty.text()).unwrap();
                self.declare(name, ty, keyword == "let");
            }
            45..53 => {
                // `x = x + y;`, e a mesma conta pode voltar logo depois, já com
                // outro valor.
                if let Some(name) = self.assignable(Ty::Int) {
                    let operand = self.leaf(Ty::Int);
                    let value = format!("({name} + {operand})");
                    writeln!(self.out, "{name} = {value};").unwrap();
                    self.written.push((Ty::Int, value));
                }
            }
            53..58 => {
                // A conta volta depois de o lugar que a guardou receber outra
                // coisa.
                let (first, second) = (self.name("v"), self.name("v"));
                let value = self.binary(Ty::Int, &["+", "-", "*"], Ty::Int, 0);
                let other = self.leaf(Ty::Int);
                writeln!(self.out, "let {first}: int = {value};").unwrap();
                writeln!(self.out, "{first} = {other};").unwrap();
                writeln!(self.out, "const {second}: int = {value};").unwrap();
                self.declare(first, Ty::Int, true);
                self.declare(second, Ty::Int, false);
            }
            58..65 => {
                let value = self.value(ty);
                if let Some(name) = self.assignable(ty) {
                    writeln!(self.out, "{name} = {value};").unwrap();
                }
            }
            65..80 if depth > 0 => {
                let cond = self.expr(Ty::Bool, 2);
                writeln!(self.out, "if ({cond}) {{").unwrap();
                self.block(depth, result, true);
                if self.chance(60) {
                    writeln!(self.out, "}} else {{").unwrap();
                    self.block(depth, result, false);
                }
                writeln!(self.out, "}}").unwrap();
            }
            80..90 if depth > 0 && self.role != Role::PureHelper => {
                // O contador não é atribuível, e por isso o laço termina.
                let counter = self.name("i");
                let limit = self.below(4);
                writeln!(self.out, "let {counter} = 0;").unwrap();
                self.declare(counter.clone(), Ty::Int, false);
                writeln!(self.out, "while ({counter} < {limit}) {{").unwrap();
                self.loops += 1;
                self.block(depth, result, false);
                self.loops -= 1;
                writeln!(self.out, "{counter} = {counter} + 1;\n}}").unwrap();
            }
            _ if self.role == Role::Step => {
                let args = self.args(2);
                writeln!(self.out, "console.log({args});").unwrap();
            }
            _ => {
                let call = self.call(None, 2);
                if let Some(call) = call {
                    writeln!(self.out, "{call};").unwrap();
                }
            }
        }
    }

    /// Os comandos de um bloco, sem as chaves. O que ele declara sai do escopo
    /// no fim.
    fn block(&mut self, depth: usize, result: Ty, may_return: bool) {
        let (scope, written) = (self.scope.len(), self.written.len());
        for _ in 0..=self.below(3) {
            self.stmt(depth - 1, result);
        }
        if may_return && self.chance(20) {
            let value = self.expr(result, 2);
            writeln!(self.out, "return {value};").unwrap();
        }
        self.scope.truncate(scope);
        self.written.truncate(written);
    }

    fn args(&mut self, depth: usize) -> String {
        let types = [Ty::Int, Ty::Float, Ty::Bool, Ty::Str];
        types.map(|ty| self.expr(ty, depth - 1)).join(", ")
    }

    /// Uma chamada a uma auxiliar que devolve `ty`, ou qualquer tipo.
    fn call(&mut self, ty: Option<Ty>, depth: usize) -> Option<String> {
        let pure_only = self.role == Role::PureHelper;
        let callable = self.helpers.iter().filter(|(_, returned, is_pure)| {
            ty.is_none_or(|ty| ty == *returned) && (*is_pure || !pure_only)
        });
        let names: Vec<_> = callable.map(|(name, ..)| name.clone()).collect();
        if names.is_empty() {
            return None;
        }
        let name = names[self.below(names.len())].clone();
        Some(format!("{name}({})", self.args(depth)))
    }

    /// O valor de uma atribuição. Muitos têm uma conta só: é entre operandos
    /// que já são variáveis ou constantes que a CSE reconhece uma repetição.
    fn value(&mut self, ty: Ty) -> String {
        let depth = self.pick(&[1, 1, 2, 3]);
        self.expr(ty, depth)
    }

    fn expr(&mut self, ty: Ty, depth: usize) -> String {
        if self.chance(35) {
            let same = self.written.iter().filter(|(t, _)| *t == ty);
            let texts = same.map(|(_, text)| text.clone()).collect();
            if let Some(text) = self.pick_recent(texts) {
                return text;
            }
        }
        let text = self.new_expr(ty, depth);
        // Num laço, repetir um texto que contém textos o faria crescer sem
        // limite.
        if ty != Ty::Str && !text.contains('"') {
            self.written.push((ty, text.clone()));
        }
        text
    }

    fn new_expr(&mut self, ty: Ty, depth: usize) -> String {
        if depth == 0 || self.chance(20) {
            return self.leaf(ty);
        }
        if self.chance(12)
            && let Some(call) = self.call(Some(ty), depth)
        {
            return call;
        }
        let depth = depth - 1;
        let may_trap = self.role != Role::PureHelper;
        match ty {
            Ty::Int => match self.below(10) {
                0 if may_trap => {
                    let (lhs, rhs) = (self.expr(Ty::Int, depth), self.divisor(depth));
                    format!("idiv({lhs}, {rhs})")
                }
                1 if may_trap => {
                    let (lhs, rhs) = (self.expr(Ty::Int, depth), self.divisor(depth));
                    format!("({lhs} % {rhs})")
                }
                2 if may_trap => {
                    let list = self.expr(Ty::List, depth);
                    let index = match self.chance(90) {
                        true => "0".to_string(),
                        false => self.expr(Ty::Int, depth),
                    };
                    format!("{list}[{index}]")
                }
                3 => format!("(-{})", self.expr(Ty::Int, depth)),
                _ => self.binary(Ty::Int, &["+", "-", "*"], Ty::Int, depth),
            },
            Ty::Float => match self.below(6) {
                0 => format!("(-{})", self.expr(Ty::Float, depth)),
                // `int` onde se espera `float`.
                1 => self.binary(Ty::Int, &["/"], Ty::Float, depth),
                _ => self.binary(Ty::Float, &["+", "-", "*", "/"], Ty::Float, depth),
            },
            Ty::Bool => match self.below(6) {
                0 => format!("(!{})", self.expr(Ty::Bool, depth)),
                1 => self.binary(Ty::Bool, &["&&", "||"], Ty::Bool, depth),
                2 => {
                    let ty = self.pick(&[Ty::Bool, Ty::Str, Ty::Float]);
                    self.binary(ty, &["===", "!=="], ty, depth)
                }
                3 => self.binary(Ty::Float, &["<", "<=", ">", ">="], Ty::Int, depth),
                _ => self.binary(Ty::Int, &["===", "!==", "<", ">="], Ty::Int, depth),
            },
            Ty::Str => {
                let scalar = self.pick(&[Ty::Int, Ty::Float, Ty::Bool]);
                self.binary(Ty::Str, &["+"], scalar, depth)
            }
            Ty::List => {
                let items = [(); 2].map(|()| self.expr(Ty::Int, depth));
                format!("[{}]", items.join(", "))
            }
        }
    }

    fn binary(&mut self, lhs: Ty, ops: &[&str], rhs: Ty, depth: usize) -> String {
        let lhs = self.expr(lhs, depth);
        let rhs = self.expr(rhs, depth);
        format!("({lhs} {} {rhs})", self.pick(ops))
    }

    fn divisor(&mut self, depth: usize) -> String {
        match self.chance(85) {
            true => self.pick(&["2", "3", "(-2)"]).to_string(),
            false => self.expr(Ty::Int, depth),
        }
    }

    fn leaf(&mut self, ty: Ty) -> String {
        // Um texto que se acumula num laço dobraria de tamanho a cada volta.
        let reads_variable = !(ty == Ty::Str && self.loops > 0);
        if reads_variable && self.chance(80) {
            // Os parâmetros são o que a propagação de constantes não resolve.
            // Sem eles, quase tudo viraria constante, e nada chegaria à CSE.
            let param = PARAMS.iter().find(|(_, param)| *param == ty);
            if let Some((name, _)) = param
                && self.chance(40)
            {
                return name.to_string();
            }
            if let Some(name) = self.variable(|var| var.ty == ty) {
                return name;
            }
        }
        let literals: &[&str] = match ty {
            Ty::Int => &["0", "1", "2", "(-1)", "7"],
            Ty::Float => &["0.0", "(-0.0)", "1.5", "2.0", "1", "0"],
            Ty::Bool => &["true", "false"],
            Ty::Str => &["\"\"", "\"1\"", "\"é\"", "\"-0\""],
            Ty::List => &["[1, 2]", "[0]"],
        };
        self.pick(literals).to_string()
    }
}
