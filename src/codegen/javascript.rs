//! O módulo JavaScript: cada função do TAC vira uma função que simula os
//! saltos com um `switch`.
//!
//! O JavaScript não tem `goto`. A saída é guardar o número do próximo bloco em
//! `$state` e voltar ao começo de um laço, que escolhe o `case` por ele. O
//! `case N` é o bloco `LN` do arquivo `.tac`.
//!
//! Num Workflow, a função também precisa parar no meio e continuar depois, em
//! outro processo. Em cada Ponto de suspensão ela devolve ao Runtime o que
//! falta fazer e as variáveis vivas. Para continuar, o Runtime a chama de novo
//! com um estado de retomada: um `case` a mais, que põe os valores de volta
//! nas variáveis e segue para o bloco seguinte. Essa ida e volta entre a
//! função e um laço de fora se chama **trampolim**.
//!
//! Todo nome gerado começa com `$`, que não existe em nomes do Dormant. As
//! variáveis levam também o `VarId` (`$total_2`), porque o JavaScript gerado
//! as declara todas no mesmo escopo, e o fonte pode ter duas com o mesmo nome.

use crate::cfg::{BlockId, Cfg};
use crate::codegen::RUNTIME_FILE;
use crate::codegen::metadata::{SuspensionPoint, suspension_points};
use crate::tac::{Function, Instr, Local, Operand, TacProgram, TempId, Terminator};
use crate::typed::{BinaryOp, Signature, StepBody, SuspensionId, TypedProgram, UnaryOp, VarId};
use crate::value::{Value, format_value};

/// Gera o módulo de um programa.
///
/// Ele exporta `$program`, com as máquinas de estados dos Workflows, os Steps
/// e os tipos de que o Runtime precisa para validar o que lê. Rodado como
/// programa principal, entrega esse registro à CLI do Runtime.
///
/// O TAC pode ter passado por otimizações. Só entram no registro os Steps que
/// têm corpo no TAC.
pub fn javascript(program: &TypedProgram, tac: &TacProgram) -> String {
    module(program, tac, None)
}

/// Gera o módulo irmão de um programa com Steps externos (modo `--islands`).
///
/// É como [`javascript`], mas os Steps externos são importados de
/// `user_module`, o arquivo em que o `tsc` os compila, no mesmo diretório.
pub fn sibling_javascript(program: &TypedProgram, tac: &TacProgram, user_module: &str) -> String {
    module(program, tac, Some(user_module))
}

fn module(program: &TypedProgram, tac: &TacProgram, user_module: Option<&str>) -> String {
    let mut out = Writer::default();
    out.line("// Gerado por `dormant build`. Não edite: mude o fonte e compile de novo.");
    out.line(&format!("import * as $rt from \"./{RUNTIME_FILE}\";"));
    if let Some(file) = user_module {
        out.line(&format!("import * as $user from {};", specifier(file)));
    }
    for function in tac.helpers.iter().chain(&tac.steps) {
        out.line("");
        plain_function(&mut out, function);
    }
    let machines: Vec<Machine> = tac
        .workflows
        .iter()
        .map(|function| Machine::new(program, function))
        .collect();
    for machine in &machines {
        out.line("");
        machine.function(&mut out);
    }
    out.line("");
    let external_steps = program
        .steps
        .iter()
        .filter(|step| step.body == StepBody::External)
        .map(|step| &step.signature);
    registry(&mut out, &machines, &tac.steps, external_steps);
    out.line("");
    out.open("if ($rt.isEntryPoint(import.meta.url)) {");
    out.line("await $rt.main($program, import.meta.url);");
    out.close("}");
    out.text
}

/// O texto em construção, com o recuo atual.
#[derive(Default)]
struct Writer {
    text: String,
    depth: usize,
}

impl Writer {
    fn line(&mut self, line: &str) {
        if !line.is_empty() {
            self.text.push_str(&"  ".repeat(self.depth));
            self.text.push_str(line);
        }
        self.text.push('\n');
    }

    fn open(&mut self, line: &str) {
        self.line(line);
        self.depth += 1;
    }

    fn close(&mut self, line: &str) {
        self.depth -= 1;
        self.line(line);
    }

    /// Um `case` termina num salto ou num `return`, sem nada que o feche.
    fn close_case(&mut self) {
        self.depth -= 1;
    }
}

/// Uma auxiliar ou um Step: executa sem suspender e devolve o valor.
fn plain_function(out: &mut Writer, function: &Function) {
    let arity = function.signature.params.len();
    let params: Vec<_> = (0..arity)
        .map(|index| local(function, Local::Var(VarId(index))))
        .collect();
    let name = function_name(&function.signature.name);
    out.open(&format!("function {name}({}) {{", params.join(", ")));
    declare_locals(out, function, arity);
    if let [block] = function.cfg.blocks.as_slice() {
        // Sem saltos, não há o que simular.
        for instr in &block.instrs {
            out.line(&instruction(function, instr));
        }
        out.line(&jump_or_return(function, &block.terminator));
    } else {
        out.line(&format!("let $state = {};", Cfg::ENTRY.0));
        open_switch(out);
        for id in function.cfg.ids() {
            open_block(out, function, id);
            out.line(&jump_or_return(
                function,
                &function.cfg.block(id).terminator,
            ));
            out.close_case();
        }
        close_switch(out);
    }
    out.close("}");
}

/// O terminador de uma função que não suspende.
fn jump_or_return(function: &Function, terminator: &Terminator) -> String {
    match terminator {
        Terminator::Return(None) => "return;".to_string(),
        Terminator::Return(Some(value)) => format!("return {};", operand(function, value)),
        _ => jump(function, terminator),
    }
}

/// Um Workflow e os estados da máquina dele: os blocos do CFG, depois o de
/// início e um de retomada por Ponto de suspensão.
struct Machine<'a> {
    function: &'a Function,
    points: Vec<SuspensionPoint>,
}

impl<'a> Machine<'a> {
    fn new(program: &TypedProgram, function: &'a Function) -> Machine<'a> {
        Machine {
            function,
            points: suspension_points(program, function),
        }
    }

    /// O estado que recebe os parâmetros e entra no primeiro bloco.
    fn start_state(&self) -> usize {
        self.function.cfg.blocks.len()
    }

    /// O estado que retoma o ponto de posição `index` em `points`.
    fn resume_state(&self, index: usize) -> usize {
        self.start_state() + 1 + index
    }

    fn function(&self, out: &mut Writer) {
        let function = self.function;
        out.open(&format!(
            "function {}($state, $vars, $resumeVal) {{",
            function_name(&function.signature.name)
        ));
        declare_locals(out, function, 0);
        open_switch(out);
        let reachable = function.cfg.reachable();
        for id in function.cfg.ids().filter(|id| reachable[id.0]) {
            open_block(out, function, id);
            out.line(&self.terminator(&function.cfg.block(id).terminator));
            out.close_case();
        }

        out.open(&format!("case {}: // início", self.start_state()));
        let params = (0..function.signature.params.len()).map(VarId);
        for line in self.restore(params) {
            out.line(&line);
        }
        out.line(&go_to(Cfg::ENTRY));
        out.close_case();
        for (index, point) in self.points.iter().enumerate() {
            let id = point.stack_map.suspension_id;
            out.open(&format!(
                "case {}: // retomada do ponto #{id}",
                self.resume_state(index)
            ));
            for line in self.restore(point.saved.iter().copied()) {
                out.line(&line);
            }
            if let Some(dst) = point.dst {
                out.line(&format!("{} = $resumeVal;", local(function, dst)));
            }
            out.line(&go_to(point.next));
            out.close_case();
        }
        close_switch(out);
        out.close("}");
    }

    /// Os comandos que tiram de `$vars` os valores destas variáveis.
    fn restore(&self, vars: impl Iterator<Item = VarId>) -> impl Iterator<Item = String> {
        vars.map(|var| {
            format!(
                "{} = $vars.{};",
                local(self.function, Local::Var(var)),
                self.function.vars[var.0].name
            )
        })
    }

    fn terminator(&self, terminator: &Terminator) -> String {
        let function = self.function;
        match terminator {
            Terminator::StepCall {
                suspension_id,
                step,
                args,
                ..
            } => format!(
                "return {{ kind: \"step\", suspensionId: {}, vars: {}, name: {}, args: [{}] }};",
                suspension_id.0,
                self.saved_vars(*suspension_id),
                string(step),
                operands(function, args)
            ),
            Terminator::Sleep {
                suspension_id,
                duration,
                ..
            } => format!(
                "return {{ kind: \"sleep\", suspensionId: {}, vars: {}, durationMs: {} }};",
                suspension_id.0,
                self.saved_vars(*suspension_id),
                operand(function, duration)
            ),
            Terminator::Return(value) => {
                let value = value.as_ref();
                let result = value.map_or("void 0".to_string(), |value| operand(function, value));
                format!("return {{ kind: \"done\", result: {result} }};")
            }
            Terminator::Jump { .. } | Terminator::JumpIfFalse { .. } => jump(function, terminator),
        }
    }

    fn saved_vars(&self, id: SuspensionId) -> String {
        let point = self
            .points
            .iter()
            .find(|point| point.stack_map.suspension_id == id.0)
            .expect("todo ponto alcançável tem um Stack map");
        object(point.saved.iter().map(|var| {
            (
                self.function.vars[var.0].name.as_str(),
                local(self.function, Local::Var(*var)),
            )
        }))
    }
}

/// `$program`: tudo o que o Runtime precisa saber do módulo.
fn registry<'a>(
    out: &mut Writer,
    machines: &[Machine],
    steps: &[Function],
    external_steps: impl Iterator<Item = &'a Signature>,
) {
    out.open("export const $program = {");
    out.open("workflows: {");
    for machine in machines {
        let Signature { name, params, .. } = &machine.function.signature;
        out.open(&format!("{}: {{", key(name)));
        out.line(&format!("run: {},", function_name(name)));
        let params = params.iter().map(|param| {
            let (name, ty) = (string(&param.name), string(&param.ty.to_string()));
            format!("{{ name: {name}, type: {ty} }}")
        });
        out.line(&format!("params: [{}],", join(params)));
        out.line(&format!("startState: {},", machine.start_state()));
        out.line("// Cada Ponto de suspensão, pelo `suspensionId`.");
        out.open("points: {");
        for (index, point) in machine.points.iter().enumerate() {
            let map = &point.stack_map;
            out.open(&format!("{}: {{", map.suspension_id));
            out.line(&format!("state: {},", machine.resume_state(index)));
            out.line(&format!("stackMapHash: {},", string(&map.stack_map_hash)));
            let step = map.step.as_ref();
            let step = step.map_or("null".to_string(), |step| string(&step.name));
            out.line(&format!("step: {step},"));
            let vars = map
                .vars
                .iter()
                .map(|(name, ty)| (name.as_str(), string(ty)));
            out.line(&format!("vars: {},", object(vars)));
            out.close("},");
        }
        out.close("},");
        out.close("},");
    }
    out.close("},");
    out.open("steps: {");
    for Function { signature, .. } in steps {
        let run = function_name(&signature.name);
        out.line(&step_entry(signature, &run, ""));
    }
    for signature in external_steps {
        // O Runtime só confere o retorno do que não passou pelo verificador.
        let run = format!("$user.{}", signature.name);
        out.line(&step_entry(signature, &run, ", external: true"));
    }
    out.close("},");
    out.close("};");
}

/// Um Step no registro. `run` é a expressão da função que o executa.
fn step_entry(signature: &Signature, run: &str, extra: &str) -> String {
    let params = signature
        .params
        .iter()
        .map(|param| string(&param.ty.to_string()));
    format!(
        "{}: {{ run: {run}, params: [{}], returnType: {}{extra} }},",
        key(&signature.name),
        join(params),
        string(&signature.return_type.to_string())
    )
}

/// O texto que importa `file`, do mesmo diretório. O motor o lê como URL, em
/// que `#` e `?` encerram o caminho, `%` abre um escape e os caracteres de
/// controle somem.
fn specifier(file: &str) -> String {
    let mut path = "./".to_string();
    for c in file.chars() {
        match c {
            '#' | '?' | '%' | '\0'..='\x1f' => {
                path.push_str(&format!("%{:02X}", u32::from(c)));
            }
            c => path.push(c),
        }
    }
    string(&path)
}

fn open_switch(out: &mut Writer) {
    out.open("while (true) {");
    out.open("switch ($state) {");
}

fn close_switch(out: &mut Writer) {
    out.close("}");
    out.close("}");
}

/// Abre o `case` de um bloco e escreve as instruções dele, sem o terminador.
fn open_block(out: &mut Writer, function: &Function, id: BlockId) {
    out.open(&format!("case {}:", id.0));
    for instr in &function.cfg.block(id).instrs {
        out.line(&instruction(function, instr));
    }
}

/// Declara os lugares que o corpo usa, menos os `arity` primeiros parâmetros,
/// que a própria função já declara. Uma otimização pode ter deixado variáveis
/// sem uso, e elas não aparecem.
fn declare_locals(out: &mut Writer, function: &Function, arity: usize) {
    let is_param = |local: &Local| matches!(local, Local::Var(VarId(index)) if *index < arity);
    let names: Vec<_> = function
        .used_locals()
        .into_iter()
        .filter(|local| !is_param(local))
        .map(|place| local(function, place))
        .collect();
    if !names.is_empty() {
        out.line(&format!("let {};", names.join(", ")));
    }
}

fn instruction(function: &Function, instr: &Instr) -> String {
    let operand = |value| operand(function, value);
    // As operações que podem falhar passam pelo Runtime, que confere os
    // operandos e cita a função na mensagem.
    let caller = string(&function.signature.name);
    let value = match instr {
        Instr::Copy { src, .. } => operand(src),
        Instr::Unary {
            op, operand: value, ..
        } => match op {
            UnaryOp::Not => format!("!{}", operand(value)),
            UnaryOp::Neg => format!("-{}", operand(value)),
        },
        Instr::Binary { op, lhs, rhs, .. } => {
            let (lhs, rhs) = (operand(lhs), operand(rhs));
            match op {
                BinaryOp::Idiv => format!("$rt.checkedIdiv({lhs}, {rhs}, {caller})"),
                BinaryOp::Rem => format!("$rt.checkedRem({lhs}, {rhs}, {caller})"),
                _ => format!("{lhs} {} {rhs}", binary_op(*op)),
            }
        }
        Instr::ListLit { elements, .. } => format!("[{}]", operands(function, elements)),
        Instr::Index { target, index, .. } => format!(
            "$rt.checkedIndex({}, {}, {caller})",
            operand(target),
            operand(index)
        ),
        Instr::Call { helper, args, .. } => {
            format!("{}({})", function_name(helper), operands(function, args))
        }
        Instr::Log { args } => format!("$rt.log({})", operands(function, args)),
    };
    match instr.dst() {
        Some(dst) => format!("{} = {value};", local(function, dst)),
        None => format!("{value};"),
    }
}

/// Os operadores que o JavaScript já executa como o Dormant define.
///
/// # Panics
///
/// Em `Idiv` e `Rem`, que precisam de uma conferência.
fn binary_op(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add | BinaryOp::Concat => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Eq => "===",
        BinaryOp::Ne => "!==",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::Rem | BinaryOp::Idiv => unreachable!("{op:?} passa pelo Runtime"),
    }
}

/// Um salto dentro da função.
///
/// # Panics
///
/// Se o terminador é um `return` ou um Ponto de suspensão.
fn jump(function: &Function, terminator: &Terminator) -> String {
    match terminator {
        Terminator::Jump { target } => go_to(*target),
        Terminator::JumpIfFalse { cond, target, next } => format!(
            "$state = {} ? {} : {}; continue;",
            operand(function, cond),
            next.0,
            target.0
        ),
        _ => unreachable!("{terminator:?} não é um salto"),
    }
}

fn go_to(target: BlockId) -> String {
    format!("$state = {}; continue;", target.0)
}

fn function_name(name: &str) -> String {
    format!("$${name}")
}

fn local(function: &Function, local: Local) -> String {
    match local {
        Local::Var(VarId(index)) => format!("${}_{index}", function.vars[index].name),
        Local::Temp(TempId(index)) => format!("$t{index}"),
    }
}

fn operand(function: &Function, operand: &Operand) -> String {
    match operand {
        Operand::Local(place) => local(function, *place),
        Operand::Const(constant) => literal(&constant.value),
    }
}

fn operands(function: &Function, values: &[Operand]) -> String {
    join(values.iter().map(|value| operand(function, value)))
}

/// Um valor escrito como expressão de JavaScript.
fn literal(value: &Value) -> String {
    match value {
        // `format_value` escreve `-0` como `0`. Os parênteses evitam que
        // `-(-1)` vire `--1`, que é outro operador.
        Value::Num(n) if n.is_sign_negative() && !n.is_nan() => {
            format!("(-{})", format_value(&Value::Num(-n)))
        }
        Value::Num(_) | Value::Bool(_) => format_value(value),
        Value::Str(text) => string(text),
        Value::List(items) => format!("[{}]", join(items.iter().map(literal))),
        // O nome `undefined` não é reservado em JavaScript; o operador é.
        Value::Void => "void 0".to_string(),
    }
}

/// Um literal de string. Todo texto JSON é também JavaScript válido.
fn string(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Um literal de objeto.
fn object<'a>(entries: impl Iterator<Item = (&'a str, String)>) -> String {
    let entries: Vec<_> = entries
        .map(|(name, value)| format!("{}: {value}", key(name)))
        .collect();
    if entries.is_empty() {
        "{}".to_string()
    } else {
        format!("{{ {} }}", entries.join(", "))
    }
}

/// A chave de um literal de objeto. `{ __proto__: x }` trocaria o protótipo em
/// vez de criar a chave; entre colchetes, ela é uma chave como as outras.
fn key(name: &str) -> String {
    if name == "__proto__" {
        "[\"__proto__\"]".to_string()
    } else {
        name.to_string()
    }
}

fn join(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(", ")
}
