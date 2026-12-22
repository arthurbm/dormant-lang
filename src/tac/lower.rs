//! O abaixamento: da árvore tipada para o TAC.
//!
//! A tradução percorre a árvore uma vez e devolve, para cada expressão, o
//! [`Operand`] onde o valor dela ficou. Duas regras da linguagem a simplificam:
//! só comandos mudam variáveis, e uma auxiliar não enxerga as variáveis de quem
//! a chama. Por isso uma variável usada numa expressão pode ser lida direto,
//! sem cópia: nada muda o valor dela até o fim do comando.

use crate::cfg::{Block, BlockId, Cfg};
use crate::tac::{Constant, Function, Instr, Local, Operand, TacProgram, Terminator};
use crate::ty::Ty;
use crate::typed::{
    Expr, ExprKind, LogicalOp, Signature, StepBody, Stmt, TypedProgram, Var, WorkflowStmt,
};
use crate::value::Value;

/// Traduz todas as funções que têm corpo.
///
/// O CFG de cada função sai só com blocos alcançáveis. O texto depois de um
/// `return` ou de um `while (true)` não vira TAC, então um Ponto de suspensão
/// ali some, e os outros mantêm os identificadores.
pub fn lower(program: &TypedProgram) -> TacProgram {
    let workflows = program.workflows.iter().map(|workflow| {
        lower_function(program, &workflow.signature, &workflow.vars, |lowering| {
            for stmt in &workflow.body {
                lowering.workflow_stmt(stmt);
            }
        })
    });
    let steps = program.steps.iter().filter_map(|step| match &step.body {
        StepBody::Local { vars, body } => {
            Some(lower_function(program, &step.signature, vars, |lowering| {
                lowering.stmts(body)
            }))
        }
        StepBody::External => None,
    });
    let helpers = program.helpers.iter().map(|helper| {
        lower_function(program, &helper.signature, &helper.vars, |lowering| {
            lowering.stmts(&helper.body)
        })
    });
    TacProgram {
        workflows: workflows.collect(),
        steps: steps.collect(),
        helpers: helpers.collect(),
    }
}

fn lower_function<'a>(
    program: &'a TypedProgram,
    signature: &Signature,
    vars: &[Var],
    body: impl FnOnce(&mut Lowering<'a>),
) -> Function {
    let mut lowering = Lowering {
        program,
        function: Function {
            signature: signature.clone(),
            vars: vars.to_vec(),
            temps: Vec::new(),
            cfg: Cfg { blocks: Vec::new() },
        },
        labels: 0,
        sealed: Vec::new(),
        label: BlockId(0),
        instrs: Vec::new(),
    };
    let entry = lowering.new_label();
    lowering.open(entry);
    body(&mut lowering);
    // Numa função `void`, chegar ao fim do corpo é devolver. Nas outras, o
    // verificador garantiu que este bloco é inalcançável, e ele sai abaixo.
    lowering.seal(Terminator::Return(None));
    lowering.finish()
}

/// A função em construção. Há sempre um bloco aberto, que recebe as
/// instruções; [`Lowering::seal`] o fecha e [`Lowering::open`] abre outro.
struct Lowering<'a> {
    program: &'a TypedProgram,
    function: Function,
    /// Quantos rótulos já existem. Um rótulo é criado antes do seu bloco,
    /// porque um salto para a frente precisa citá-lo.
    labels: usize,
    /// Os blocos fechados, na ordem do texto.
    sealed: Vec<(BlockId, Block)>,
    /// O rótulo e as instruções do bloco aberto.
    label: BlockId,
    instrs: Vec<Instr>,
}

impl Lowering<'_> {
    fn new_label(&mut self) -> BlockId {
        self.labels += 1;
        BlockId(self.labels - 1)
    }

    fn open(&mut self, label: BlockId) {
        self.label = label;
    }

    fn seal(&mut self, terminator: Terminator) {
        let instrs = std::mem::take(&mut self.instrs);
        self.sealed.push((self.label, Block { instrs, terminator }));
    }

    /// Troca os rótulos, que seguem a ordem de criação, pelas posições dos
    /// blocos no texto.
    fn finish(mut self) -> Function {
        let mut positions = vec![BlockId(usize::MAX); self.labels];
        for (position, (label, _)) in self.sealed.iter().enumerate() {
            positions[label.0] = BlockId(position);
        }
        let cfg = &mut self.function.cfg;
        for (_, mut block) in self.sealed {
            for successor in block.terminator.successors_mut() {
                *successor = positions[successor.0];
            }
            cfg.blocks.push(block);
        }
        cfg.remove_unreachable();
        self.function
    }

    fn workflow_stmt(&mut self, stmt: &WorkflowStmt) {
        match stmt {
            WorkflowStmt::Stmt(stmt) => self.stmt(stmt),
            WorkflowStmt::StepCall {
                suspension_id,
                dst,
                step,
                args,
            } => {
                let args = self.exprs(args);
                let next = self.new_label();
                self.seal(Terminator::StepCall {
                    suspension_id: *suspension_id,
                    dst: dst.map(Local::Var),
                    step: step.clone(),
                    args,
                    next,
                });
                self.open(next);
            }
            WorkflowStmt::Sleep {
                suspension_id,
                duration,
            } => {
                let duration = self.expr(duration);
                let next = self.new_label();
                self.seal(Terminator::Sleep {
                    suspension_id: *suspension_id,
                    duration,
                    next,
                });
                self.open(next);
            }
        }
    }

    fn stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Assign { var, value } => {
                self.expr_into(Some(Local::Var(*var)), value);
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond = self.expr(cond);
                let end = self.new_label();
                let has_else = !else_block.is_empty();
                let otherwise = if has_else { self.new_label() } else { end };
                self.branch(cond, otherwise);
                self.stmts(then_block);
                self.jump(end);
                if has_else {
                    self.open(otherwise);
                    self.stmts(else_block);
                    self.jump(end);
                }
                self.open(end);
            }
            Stmt::While { cond, body } => {
                let start = self.new_label();
                let end = self.new_label();
                self.jump(start);
                self.open(start);
                // O verificador aceita uma função sem `return` depois de um
                // `while (true)`. Sem o teste, o CFG concorda com ele que nada
                // passa daqui.
                if cond.kind != ExprKind::Bool(true) {
                    let cond = self.expr(cond);
                    self.branch(cond, end);
                }
                self.stmts(body);
                self.jump(start);
                self.open(end);
            }
            Stmt::Return(value) => {
                let value = value.as_ref().map(|value| self.expr(value));
                self.seal(Terminator::Return(value));
                // O que vier depois fica num bloco a que nenhum salto leva.
                let unreachable = self.new_label();
                self.open(unreachable);
            }
            Stmt::Expr(expr) => match &expr.kind {
                ExprKind::Call { helper, args } => {
                    let args = self.exprs(args);
                    let call = self.call(None, helper, args);
                    self.instrs.push(call);
                }
                _ => {
                    self.expr(expr);
                }
            },
        }
    }

    fn jump(&mut self, target: BlockId) {
        self.seal(Terminator::Jump { target });
    }

    /// Salta para `target` se `cond` for falso, e continua num bloco novo se
    /// for verdadeiro.
    fn branch(&mut self, cond: Operand, target: BlockId) {
        let next = self.new_label();
        self.seal(Terminator::JumpIfFalse { cond, target, next });
        self.open(next);
    }

    fn exprs(&mut self, exprs: &[Expr]) -> Vec<Operand> {
        exprs.iter().map(|expr| self.expr(expr)).collect()
    }

    /// Calcula a expressão e diz onde o valor está. Literais e variáveis não
    /// geram instrução; o resto vai para um temporário novo.
    fn expr(&mut self, expr: &Expr) -> Operand {
        let value = match &expr.kind {
            ExprKind::Var(var) => return Operand::Local(Local::Var(*var)),
            ExprKind::Int(n) => Value::Num(*n as f64),
            ExprKind::Float(n) => Value::Num(*n),
            ExprKind::Str(text) => Value::Str(text.clone()),
            ExprKind::Bool(b) => Value::Bool(*b),
            ExprKind::Void => Value::Void,
            ExprKind::Promote(inner) => {
                let mut operand = self.expr(inner);
                if let Operand::Const(constant) = &mut operand {
                    constant.ty = expr.ty.clone();
                }
                return operand;
            }
            ExprKind::Log(args) => {
                let args = self.exprs(args);
                self.instrs.push(Instr::Log { args });
                Value::Void
            }
            _ => return Operand::Local(self.expr_into(None, expr)),
        };
        Operand::Const(Constant {
            value,
            ty: expr.ty.clone(),
        })
    }

    /// Calcula a expressão e guarda o valor em `dst`, ou num temporário novo.
    /// Devolve o lugar usado.
    ///
    /// Em cada caminho, `dst` só é escrito depois da última leitura. Sem isso,
    /// `x = a && x` poderia ler o `x` novo.
    fn expr_into(&mut self, dst: Option<Local>, expr: &Expr) -> Local {
        // Os operandos vêm antes de `place` em todos os casos: é essa ordem
        // que numera os temporários na sequência em que são escritos.
        let (dst, instr) = match &expr.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Void
            | ExprKind::Var(_)
            | ExprKind::Promote(_)
            | ExprKind::Log(_) => {
                let src = self.expr(expr);
                let dst = self.place(dst, expr);
                (dst, Instr::Copy { dst, src })
            }
            ExprKind::Unary { op, operand } => {
                let operand = self.expr(operand);
                let dst = self.place(dst, expr);
                let op = *op;
                (dst, Instr::Unary { dst, op, operand })
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let lhs = self.expr(lhs);
                let rhs = self.expr(rhs);
                let dst = self.place(dst, expr);
                let op = *op;
                (dst, Instr::Binary { dst, op, lhs, rhs })
            }
            ExprKind::List(elements) => {
                let elements = self.exprs(elements);
                let dst = self.place(dst, expr);
                (dst, Instr::ListLit { dst, elements })
            }
            ExprKind::Index { target, index } => {
                let target = self.expr(target);
                let index = self.expr(index);
                let dst = self.place(dst, expr);
                (dst, Instr::Index { dst, target, index })
            }
            ExprKind::Call { helper, args } => {
                let args = self.exprs(args);
                let dst = self.place(dst, expr);
                (dst, self.call(Some(dst), helper, args))
            }
            ExprKind::Logical { op, lhs, rhs } => return self.logical(dst, *op, lhs, rhs),
        };
        self.instrs.push(instr);
        dst
    }

    fn place(&mut self, dst: Option<Local>, expr: &Expr) -> Local {
        dst.unwrap_or_else(|| Local::Temp(self.function.new_temp(expr.ty.clone())))
    }

    fn call(&self, dst: Option<Local>, helper: &str, args: Vec<Operand>) -> Instr {
        let effect_class = self
            .program
            .helper(helper)
            .expect("o verificador garante que a auxiliar existe")
            .purity;
        Instr::Call {
            dst,
            helper: helper.to_string(),
            args,
            effect_class,
        }
    }

    /// `&&` e `||` só avaliam `rhs` se `lhs` não decidir o resultado, e por
    /// isso viram saltos. `a && b` é "se `a`, então `b`, senão `false`", e
    /// `a || b` é "se `a`, então `true`, senão `b`".
    fn logical(&mut self, dst: Option<Local>, op: LogicalOp, lhs: &Expr, rhs: &Expr) -> Local {
        let decided = Expr {
            kind: ExprKind::Bool(op == LogicalOp::Or),
            ty: Ty::Bool,
        };
        let (if_true, if_false) = match op {
            LogicalOp::And => (rhs, &decided),
            LogicalOp::Or => (&decided, rhs),
        };
        let cond = self.expr(lhs);
        let dst = self.place(dst, rhs);
        let otherwise = self.new_label();
        let end = self.new_label();
        self.branch(cond, otherwise);
        self.expr_into(Some(dst), if_true);
        self.jump(end);
        self.open(otherwise);
        self.expr_into(Some(dst), if_false);
        self.jump(end);
        self.open(end);
        dst
    }
}
