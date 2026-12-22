//! Available Expressions (expressões disponíveis): em cada ponto, as contas
//! que já foram feitas e onde o resultado ainda está guardado.

use std::collections::BTreeSet;

use crate::analysis::{Direction, MonotoneFramework};
use crate::cfg::{Block, BlockId, Cfg};
use crate::tac::{Instr, Local, Operand, Terminator};
use crate::typed::{BinaryOp, Purity, UnaryOp};

/// Uma conta que sempre dá o mesmo resultado com os mesmos operandos e não
/// pode falhar.
///
/// Duas contas são iguais se têm o mesmo operador e os mesmos operandos. Uma
/// constante é comparada pelo tipo e pela identidade do valor, e por isso
/// `x * 0` e `x * -0` são contas diferentes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    Unary {
        op: UnaryOp,
        operand: Operand,
    },
    Binary {
        op: BinaryOp,
        lhs: Operand,
        rhs: Operand,
    },
}

impl Expression {
    /// A conta que a instrução faz, se ela entra na análise. Ficam de fora o
    /// que pode falhar, as chamadas, e as cópias e os literais de lista, que
    /// não calculam nada.
    pub fn of(instr: &Instr) -> Option<Expression> {
        if instr.effect_class() != Purity::Pure {
            return None;
        }
        match instr {
            Instr::Unary { op, operand, .. } => Some(Expression::Unary {
                op: *op,
                operand: operand.clone(),
            }),
            Instr::Binary { op, lhs, rhs, .. } => Some(Expression::Binary {
                op: *op,
                lhs: lhs.clone(),
                rhs: rhs.clone(),
            }),
            _ => None,
        }
    }

    fn reads(&self, local: Local) -> bool {
        let is_local = |operand: &Operand| *operand == Operand::Local(local);
        match self {
            Expression::Unary { operand, .. } => is_local(operand),
            Expression::Binary { lhs, rhs, .. } => is_local(lhs) || is_local(rhs),
        }
    }
}

/// Uma conta e o lugar que recebeu o resultado, o **representante** dela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computation {
    pub expression: Expression,
    pub holder: Local,
}

impl Computation {
    /// `x = x + 1` não entra: depois dela, `x + 1` já é outro valor.
    fn of(instr: &Instr) -> Option<Computation> {
        let computation = Computation {
            expression: Expression::of(instr)?,
            holder: instr.dst()?,
        };
        let holder = computation.holder;
        (!computation.expression.reads(holder)).then_some(computation)
    }

    /// Se escrever em `local` faz o representante deixar de ter o valor.
    fn is_killed_by(&self, local: Local) -> bool {
        self.holder == local || self.expression.reads(local)
    }
}

/// A posição de uma [`Computation`] em [`AvailableExpressions::universe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvailableId(pub usize);

/// A análise é *forward*, porque uma conta só está pronta depois de feita, e
/// junta caminhos com interseção, porque é preciso que ela tenha sido feita em
/// todos. É o quadrante oposto ao de Variáveis vivas. Com interseção, um fato
/// "maior" é um conjunto menor (`⊑` é `⊇`), e o ponto de partida é o universo.
///
/// Nos livros, o fato é só a expressão. Aqui ele é o par expressão e
/// representante, e a mesma interseção responde às duas perguntas da
/// eliminação de subexpressões comuns: se a conta já foi feita, e em que lugar
/// o valor está por todos os caminhos. Se um ramo a guarda em `x` e o outro em
/// `y`, nenhum par sobrevive ao encontro.
///
/// Um Ponto de suspensão mata tudo. Do outro lado dele só existe o que está no
/// Checkpoint, e reaproveitar um valor o obrigaria a crescer.
pub struct AvailableExpressions {
    universe: Vec<Computation>,
}

impl AvailableExpressions {
    pub fn new(cfg: &Cfg) -> Self {
        let mut universe = Vec::new();
        for instr in cfg.blocks.iter().flat_map(|block| &block.instrs) {
            if let Some(computation) = Computation::of(instr)
                && !universe.contains(&computation)
            {
                universe.push(computation);
            }
        }
        AvailableExpressions { universe }
    }

    /// Todas as contas da função com os seus representantes, sem repetição.
    pub fn universe(&self) -> &[Computation] {
        &self.universe
    }

    /// Os lugares que têm o valor de `expression`, dado o que está disponível.
    pub fn holders<'a>(
        &'a self,
        expression: &'a Expression,
        available: &'a BTreeSet<AvailableId>,
    ) -> impl Iterator<Item = Local> + 'a {
        available
            .iter()
            .map(|id| &self.universe[id.0])
            .filter(move |computation| computation.expression == *expression)
            .map(|computation| computation.holder)
    }

    /// Passa do que está disponível antes da instrução para o que está
    /// disponível depois dela.
    pub fn step_forward(&self, instr: &Instr, available: &mut BTreeSet<AvailableId>) {
        if let Some(dst) = instr.dst() {
            available.retain(|id| !self.universe[id.0].is_killed_by(dst));
        }
        if let Some(computation) = Computation::of(instr) {
            let position = self.universe.iter().position(|c| *c == computation);
            available.insert(AvailableId(
                position.expect("o universo tem todas as contas do CFG"),
            ));
        }
    }
}

impl MonotoneFramework for AvailableExpressions {
    type Value = BTreeSet<AvailableId>;

    fn direction(&self) -> Direction {
        Direction::Forward
    }

    fn bottom(&self) -> Self::Value {
        (0..self.universe.len()).map(AvailableId).collect()
    }

    fn extremal_value(&self) -> Self::Value {
        BTreeSet::new()
    }

    fn join(&self, a: &Self::Value, b: &Self::Value) -> Self::Value {
        a & b
    }

    fn is_less_or_eq(&self, a: &Self::Value, b: &Self::Value) -> bool {
        a.is_superset(b)
    }

    fn transfer(&self, _: BlockId, block: &Block, entry: &Self::Value) -> Self::Value {
        if let Terminator::StepCall { .. } | Terminator::Sleep { .. } = block.terminator {
            return BTreeSet::new();
        }
        let mut available = entry.clone();
        for instr in &block.instrs {
            self.step_forward(instr, &mut available);
        }
        available
    }
}
