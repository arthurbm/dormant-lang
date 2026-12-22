//! Propagação de constantes: em cada ponto, o que se sabe do valor de cada
//! lugar.

use std::collections::BTreeMap;

use crate::analysis::{Direction, MonotoneFramework};
use crate::cfg::{Block, BlockId};
use crate::operators::{binary, unary};
use crate::tac::{Function, Instr, Local, Operand, Terminator};
use crate::ty::Ty;
use crate::typed::{BinaryOp, VarId};
use crate::value::Value;

/// O maior texto que uma concatenação dobrada pode ter, em bytes. O resultado
/// é copiado para cada lugar que o lê, e `s = s + s` dobra de tamanho a cada
/// linha: sem limite, trinta linhas gerariam gigabytes.
const MAX_FOLDED_TEXT: usize = 1024;

/// O que se sabe do valor de um lugar. As variantes estão na ordem do
/// reticulado, `Undef ⊑ Const ⊑ Overdefined`, e um fato só sobe. Com três
/// níveis, ele muda no máximo duas vezes, e por isso a análise termina.
///
/// O `==` compara a identidade do valor (ver [`Value`]): `NaN` é igual a si
/// mesmo, sem o que o fato pareceria mudar para sempre, e `0` é diferente de
/// `-0`, porque `1 / x` os distingue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Knowledge {
    /// Nenhum caminho visto até agora escreveu aqui.
    Undef,
    /// Todos os caminhos deixam este valor.
    Const(Value),
    /// Não é constante, ou não dá para saber.
    Overdefined,
}

impl Knowledge {
    fn join(self, other: &Knowledge) -> Knowledge {
        match (self, other) {
            (Knowledge::Undef, other) => other.clone(),
            (this, Knowledge::Undef) => this,
            (this, other) if this == *other => this,
            _ => Knowledge::Overdefined,
        }
    }
}

/// O fato da análise: o que se sabe de cada lugar. Um lugar ausente está em
/// [`Knowledge::Undef`].
#[derive(Debug, Clone, Default)]
pub struct Constants(BTreeMap<Local, Knowledge>);

impl Constants {
    pub fn get(&self, local: Local) -> &Knowledge {
        self.0.get(&local).unwrap_or(&Knowledge::Undef)
    }

    fn of_operand(&self, operand: &Operand) -> Knowledge {
        match operand {
            Operand::Const(constant) => Knowledge::Const(constant.value.clone()),
            Operand::Local(local) => self.get(*local).clone(),
        }
    }
}

/// A análise é *forward* e guarda um [`Knowledge`] por lugar. Os parâmetros
/// começam em `Overdefined`, e o resultado de um Step também é `Overdefined`.
pub struct ConstantPropagation<'a> {
    function: &'a Function,
}

impl<'a> ConstantPropagation<'a> {
    pub fn new(function: &'a Function) -> Self {
        ConstantPropagation { function }
    }

    /// Passa do que se sabe antes da instrução para o que se sabe depois dela.
    pub fn step_forward(&self, instr: &Instr, constants: &mut Constants) {
        if let Some(dst) = instr.dst() {
            let result = self.result(instr, constants);
            constants.0.insert(dst, result);
        }
    }

    fn result(&self, instr: &Instr, constants: &Constants) -> Knowledge {
        match instr {
            Instr::Copy { src, .. } => constants.of_operand(src),
            Instr::Unary { op, operand, .. } => match constants.of_operand(operand) {
                Knowledge::Const(value) => Knowledge::Const(unary(*op, &value)),
                unknown => unknown,
            },
            Instr::Binary { op, lhs, rhs, .. } => {
                match (constants.of_operand(lhs), constants.of_operand(rhs)) {
                    (Knowledge::Const(a), Knowledge::Const(b)) if self.can_fold(*op, lhs, rhs) => {
                        fold_binary(*op, &a, &b)
                    }
                    // Um operando ainda sem valor pode vir a ter um: subir já
                    // para `Overdefined` perderia constantes dentro de laços.
                    (Knowledge::Undef, _) | (_, Knowledge::Undef) => Knowledge::Undef,
                    _ => Knowledge::Overdefined,
                }
            }
            Instr::ListLit { .. }
            | Instr::Index { .. }
            | Instr::Call { .. }
            | Instr::Log { .. } => Knowledge::Overdefined,
        }
    }

    /// O texto de um `float` fica por conta de quem executa. O tipo que conta é
    /// o do lugar lido, porque o valor `2` pode ser dos dois tipos.
    fn can_fold(&self, op: BinaryOp, lhs: &Operand, rhs: &Operand) -> bool {
        let is_float = |operand| *self.function.operand_ty(operand) == Ty::Float;
        op != BinaryOp::Concat || !(is_float(lhs) || is_float(rhs))
    }
}

/// Uma conta que falharia não tem valor, e a instrução precisa ficar no
/// programa para falhar em execução.
fn fold_binary(op: BinaryOp, lhs: &Value, rhs: &Value) -> Knowledge {
    match binary(op, lhs, rhs) {
        Ok(Value::Str(text)) if text.len() > MAX_FOLDED_TEXT => Knowledge::Overdefined,
        Ok(value) => Knowledge::Const(value),
        Err(_) => Knowledge::Overdefined,
    }
}

impl MonotoneFramework for ConstantPropagation<'_> {
    type Value = Constants;

    fn direction(&self) -> Direction {
        Direction::Forward
    }

    fn bottom(&self) -> Constants {
        Constants::default()
    }

    fn extremal_value(&self) -> Constants {
        let params = 0..self.function.signature.params.len();
        let unknown = params.map(|index| (Local::Var(VarId(index)), Knowledge::Overdefined));
        Constants(unknown.collect())
    }

    fn join(&self, a: &Constants, b: &Constants) -> Constants {
        let mut joined = a.clone();
        for (local, knowledge) in &b.0 {
            let merged = joined.get(*local).clone().join(knowledge);
            joined.0.insert(*local, merged);
        }
        joined
    }

    fn is_less_or_eq(&self, a: &Constants, b: &Constants) -> bool {
        a.0.iter().all(|(local, knowledge)| {
            let above = b.get(*local);
            knowledge.clone().join(above) == *above
        })
    }

    fn transfer(&self, _: BlockId, block: &Block, entry: &Constants) -> Constants {
        let mut constants = entry.clone();
        for instr in &block.instrs {
            self.step_forward(instr, &mut constants);
        }
        if let Terminator::StepCall { dst: Some(dst), .. } = &block.terminator {
            constants.0.insert(*dst, Knowledge::Overdefined);
        }
        constants
    }
}
