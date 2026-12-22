//! O texto do TAC, gravado em `<arquivo>.tac`.

use std::fmt;

use crate::cfg::BlockId;
use crate::tac::{Constant, Function, Instr, Local, Operand, TacProgram, TempId, Terminator};
use crate::typed::{BinaryOp, Purity, UnaryOp, VarId};
use crate::value::{Value, format_value};

impl fmt::Display for TacProgram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let groups = [
            ("workflow", &self.workflows),
            ("step", &self.steps),
            ("helper", &self.helpers),
        ];
        let functions = groups
            .iter()
            .flat_map(|(role, functions)| functions.iter().map(move |f| (role, f)));
        for (index, (role, function)) in functions.enumerate() {
            if index > 0 {
                writeln!(f)?;
            }
            write!(f, "{role} {function}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let declare = |local| format!("{}: {}", self.local(local), self.local_ty(local));
        // Os parâmetros são os primeiros, porque `Local` ordena as variáveis
        // pelo `VarId`, antes dos temporários.
        let mut locals = self.used_locals().into_iter().map(declare);
        let Self { signature, cfg, .. } = self;
        let params: Vec<_> = locals.by_ref().take(signature.params.len()).collect();
        writeln!(
            f,
            "{}({}): {}",
            signature.name,
            params.join(", "),
            signature.return_type
        )?;
        for local in locals {
            writeln!(f, "  var {local}")?;
        }
        for id in cfg.ids() {
            writeln!(f, "{id}:")?;
            let block = cfg.block(id);
            for instr in &block.instrs {
                writeln!(f, "  {}", self.instr(instr))?;
            }
            writeln!(f, "  {}", self.terminator(&block.terminator))?;
        }
        Ok(())
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "L{}", self.0)
    }
}

impl Function {
    /// O nome do fonte. Se outra variável da função tem o mesmo nome, o
    /// `VarId` entra junto, para o texto não confundir as duas.
    fn local(&self, local: Local) -> String {
        match local {
            Local::Var(VarId(index)) => {
                let name = &self.vars[index].name;
                if self.vars.iter().filter(|var| var.name == *name).count() > 1 {
                    format!("{name}#{index}")
                } else {
                    name.clone()
                }
            }
            Local::Temp(TempId(index)) => format!("$t{index}"),
        }
    }

    fn operand(&self, operand: &Operand) -> String {
        match operand {
            Operand::Const(constant) => constant.to_string(),
            Operand::Local(local) => self.local(*local),
        }
    }

    fn operands(&self, operands: &[Operand]) -> String {
        let operands: Vec<_> = operands.iter().map(|op| self.operand(op)).collect();
        operands.join(", ")
    }

    /// `dst = `, ou nada se o resultado é descartado.
    fn assign(&self, dst: Option<Local>) -> String {
        dst.map_or(String::new(), |dst| format!("{} = ", self.local(dst)))
    }

    fn instr(&self, instr: &Instr) -> String {
        let value = match instr {
            Instr::Copy { src, .. } => self.operand(src),
            Instr::Unary { op, operand, .. } => {
                let op = match op {
                    UnaryOp::Not => "!",
                    UnaryOp::Neg => "-",
                };
                format!("{op}{}", self.operand(operand))
            }
            Instr::Binary { op, lhs, rhs, .. } => {
                let (lhs, rhs) = (self.operand(lhs), self.operand(rhs));
                format!("{lhs} {} {rhs}", binary_op(*op))
            }
            Instr::ListLit { elements, .. } => format!("[{}]", self.operands(elements)),
            Instr::Index { target, index, .. } => {
                format!("{}[{}]", self.operand(target), self.operand(index))
            }
            Instr::Call {
                helper,
                args,
                effect_class,
                ..
            } => {
                // A classe explica por que uma chamada sem leitor continua no
                // programa. Uma chamada pura é o caso comum, e não leva marca.
                let class = match effect_class {
                    Purity::Pure => "",
                    Purity::MayTrap => " [pode falhar]",
                    Purity::Impure => " [impura]",
                };
                format!("call {helper}({}){class}", self.operands(args))
            }
            Instr::Log { args } => format!("log({})", self.operands(args)),
        };
        self.assign(instr.dst()) + &value
    }

    fn terminator(&self, terminator: &Terminator) -> String {
        match terminator {
            Terminator::StepCall {
                suspension_id,
                dst,
                step,
                args,
                next,
            } => format!(
                "suspend #{} {}step {step}({}) goto {next}",
                suspension_id.0,
                self.assign(*dst),
                self.operands(args),
            ),
            Terminator::Sleep {
                suspension_id,
                duration,
                next,
            } => format!(
                "suspend #{} sleep({}) goto {next}",
                suspension_id.0,
                self.operand(duration)
            ),
            Terminator::Jump { target } => format!("goto {target}"),
            Terminator::JumpIfFalse { cond, target, next } => {
                format!("ifFalse {} goto {target} else {next}", self.operand(cond))
            }
            Terminator::Return(None) => "return".to_string(),
            Terminator::Return(Some(value)) => format!("return {}", self.operand(value)),
        }
    }
}

impl fmt::Display for Constant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.value {
            // Entre aspas, para não se confundir com o nome de uma variável.
            Value::Str(text) => write!(f, "{}", serde_json::Value::from(text.as_str())),
            Value::Void => f.write_str("void"),
            // `console.log` escreve `0`, mas aqui a diferença importa: é ela
            // que impede a CSE de juntar `x * 0` e `x * -0`.
            Value::Num(n) if *n == 0.0 && n.is_sign_negative() => f.write_str("-0"),
            value => f.write_str(&format_value(value)),
        }
    }
}

fn binary_op(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Concat => "++",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Rem => "%",
        BinaryOp::Idiv => "idiv",
        BinaryOp::Eq => "===",
        BinaryOp::Ne => "!==",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
    }
}
