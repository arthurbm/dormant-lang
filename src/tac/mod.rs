//! O TAC (código de três endereços): cada instrução faz no máximo uma
//! operação, e todo valor intermediário tem um lugar com nome.
//!
//! [`lower`] traduz a [`TypedProgram`](crate::TypedProgram) para o TAC. O
//! corpo de cada função é um grafo de fluxo de controle ([`Cfg`]). As
//! instruções se dividem em dois tipos: [`Instr`] fica no meio de um bloco
//! básico, e [`Terminator`] o encerra. Assim, um bloco com um salto no meio ou
//! sem saída não pode ser representado.
//!
//! O `Display` de um [`TacProgram`] é o texto do arquivo `.tac`.

mod display;
mod lower;

use std::collections::BTreeSet;

use crate::cfg::{BlockId, Cfg};
use crate::ty::Ty;
use crate::typed::{BinaryOp, Purity, Signature, SuspensionId, UnaryOp, Var, VarId};
use crate::value::Value;

pub use lower::lower;

/// Um programa em TAC, com as funções separadas por papel, na ordem do fonte.
#[derive(Debug, Clone, PartialEq)]
pub struct TacProgram {
    pub workflows: Vec<Function>,
    /// Só os Steps escritos em Dormant. Um Step externo não tem corpo para
    /// baixar, e a assinatura dele continua na `TypedProgram`.
    pub steps: Vec<Function>,
    pub helpers: Vec<Function>,
}

impl TacProgram {
    pub fn workflow(&self, name: &str) -> Option<&Function> {
        self.workflows.iter().find(|f| f.signature.name == name)
    }
}

/// Uma função em TAC.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub signature: Signature,
    /// As variáveis do fonte, indexadas por [`VarId`]. As primeiras são os
    /// parâmetros, na ordem.
    pub vars: Vec<Var>,
    /// Os tipos dos temporários, indexados por [`TempId`].
    pub temps: Vec<Ty>,
    pub cfg: Cfg,
}

impl Function {
    /// O tipo declarado de um lugar.
    pub fn local_ty(&self, local: Local) -> &Ty {
        match local {
            Local::Var(VarId(index)) => &self.vars[index].ty,
            Local::Temp(TempId(index)) => &self.temps[index],
        }
    }

    pub fn operand_ty<'a>(&'a self, operand: &'a Operand) -> &'a Ty {
        match operand {
            Operand::Const(constant) => &constant.ty,
            Operand::Local(local) => self.local_ty(*local),
        }
    }

    /// Os parâmetros e os lugares que alguma instrução lê ou escreve. Uma
    /// otimização pode deixar os outros sem uso.
    pub fn used_locals(&self) -> BTreeSet<Local> {
        let params = 0..self.signature.params.len();
        let mut used: BTreeSet<Local> = params.map(|index| Local::Var(VarId(index))).collect();
        for block in &self.cfg.blocks {
            let operands = block.instrs.iter().flat_map(Instr::operands);
            for operand in operands.chain(block.terminator.operands()) {
                if let Operand::Local(local) = operand {
                    used.insert(*local);
                }
            }
            used.extend(block.instrs.iter().filter_map(Instr::dst));
            used.extend(block.terminator.dst());
        }
        used
    }

    /// Cria um temporário novo.
    pub fn new_temp(&mut self, ty: Ty) -> TempId {
        self.temps.push(ty);
        TempId(self.temps.len() - 1)
    }
}

/// O identificador de um temporário, único na função.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TempId(pub usize);

/// Um lugar que guarda um valor.
///
/// A diferença entre os dois casos importa para o Checkpoint: só uma variável
/// do fonte tem um nome que outra versão do programa reconhece. Um temporário
/// nasce e morre entre dois Pontos de suspensão.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Local {
    Var(VarId),
    Temp(TempId),
}

/// Um valor conhecido em compilação.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Constant {
    pub value: Value,
    /// O valor sozinho não distingue `int` de `float`. Ao trocar a leitura de
    /// um lugar pela constante que ele guarda, o tipo é o do lugar.
    pub ty: Ty,
}

/// O que uma instrução lê.
///
/// Um operando `int` serve onde se espera `float`: a promoção não muda o
/// número, e por isso não tem instrução própria. Vale também para o resultado
/// de um [`Terminator::StepCall`] guardado numa variável `float`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Const(Constant),
    Local(Local),
}

/// Uma instrução que passa a execução à seguinte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instr {
    /// `dst = src`
    Copy { dst: Local, src: Operand },
    /// `dst = op operand`
    Unary {
        dst: Local,
        op: UnaryOp,
        operand: Operand,
    },
    /// `dst = lhs op rhs`. `idiv` e `%` podem falhar.
    Binary {
        dst: Local,
        op: BinaryOp,
        lhs: Operand,
        rhs: Operand,
    },
    /// `dst = [elements]`
    ListLit { dst: Local, elements: Vec<Operand> },
    /// `dst = target[index]`. Falha com o índice fora dos limites.
    Index {
        dst: Local,
        target: Operand,
        index: Operand,
    },
    /// `dst = helper(args)`
    Call {
        /// `None` se ninguém usa o resultado.
        dst: Option<Local>,
        helper: String,
        args: Vec<Operand>,
        /// O que a chamada pode causar além de devolver um valor.
        effect_class: Purity,
    },
    /// `console.log(args)`
    Log { args: Vec<Operand> },
}

/// A instrução que encerra um bloco básico e diz para onde a execução vai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminator {
    /// `dst = await step(args)`: suspende e continua em `next`.
    StepCall {
        suspension_id: SuspensionId,
        dst: Option<Local>,
        step: String,
        args: Vec<Operand>,
        next: BlockId,
    },
    /// `await sleep(duration)`: suspende e continua em `next`.
    Sleep {
        suspension_id: SuspensionId,
        duration: Operand,
        next: BlockId,
    },
    Jump {
        target: BlockId,
    },
    /// Vai para `target` se `cond` for falso, e para `next` se for verdadeiro.
    JumpIfFalse {
        cond: Operand,
        target: BlockId,
        next: BlockId,
    },
    /// Sem operando, devolve `void`.
    Return(Option<Operand>),
}

impl Instr {
    /// O lugar que a instrução escreve.
    pub fn dst(&self) -> Option<Local> {
        match self {
            Instr::Copy { dst, .. }
            | Instr::Unary { dst, .. }
            | Instr::Binary { dst, .. }
            | Instr::ListLit { dst, .. }
            | Instr::Index { dst, .. } => Some(*dst),
            Instr::Call { dst, .. } => *dst,
            Instr::Log { .. } => None,
        }
    }

    /// O que executar a instrução pode causar além de escrever em `dst`. Só
    /// uma instrução [`Purity::Pure`] pode ser removida ou reaproveitada.
    pub fn effect_class(&self) -> Purity {
        match self {
            Instr::Binary {
                op: BinaryOp::Idiv | BinaryOp::Rem,
                ..
            }
            | Instr::Index { .. } => Purity::MayTrap,
            Instr::Copy { .. }
            | Instr::Unary { .. }
            | Instr::Binary { .. }
            | Instr::ListLit { .. } => Purity::Pure,
            Instr::Call { effect_class, .. } => *effect_class,
            Instr::Log { .. } => Purity::Impure,
        }
    }

    /// O que a instrução lê, na ordem em que aparece no texto.
    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Instr::Copy { src, .. } => vec![src],
            Instr::Unary { operand, .. } => vec![operand],
            Instr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
            Instr::ListLit { elements, .. } => elements.iter().collect(),
            Instr::Index { target, index, .. } => vec![target, index],
            Instr::Call { args, .. } | Instr::Log { args } => args.iter().collect(),
        }
    }

    /// Os mesmos de [`Instr::operands`], para trocar.
    pub fn operands_mut(&mut self) -> Vec<&mut Operand> {
        match self {
            Instr::Copy { src, .. } => vec![src],
            Instr::Unary { operand, .. } => vec![operand],
            Instr::Binary { lhs, rhs, .. } => vec![lhs, rhs],
            Instr::ListLit { elements, .. } => elements.iter_mut().collect(),
            Instr::Index { target, index, .. } => vec![target, index],
            Instr::Call { args, .. } | Instr::Log { args } => args.iter_mut().collect(),
        }
    }
}

impl Terminator {
    /// O lugar que recebe o resultado do Step, se houver.
    pub fn dst(&self) -> Option<Local> {
        match self {
            Terminator::StepCall { dst, .. } => *dst,
            _ => None,
        }
    }

    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Terminator::StepCall { args, .. } => args.iter().collect(),
            Terminator::Sleep { duration, .. } => vec![duration],
            Terminator::Jump { .. } => Vec::new(),
            Terminator::JumpIfFalse { cond, .. } => vec![cond],
            Terminator::Return(value) => value.iter().collect(),
        }
    }

    /// Os mesmos de [`Terminator::operands`], para trocar.
    pub fn operands_mut(&mut self) -> Vec<&mut Operand> {
        match self {
            Terminator::StepCall { args, .. } => args.iter_mut().collect(),
            Terminator::Sleep { duration, .. } => vec![duration],
            Terminator::Jump { .. } => Vec::new(),
            Terminator::JumpIfFalse { cond, .. } => vec![cond],
            Terminator::Return(value) => value.iter_mut().collect(),
        }
    }

    /// Os blocos para onde a execução pode ir.
    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Terminator::StepCall { next, .. } | Terminator::Sleep { next, .. } => vec![*next],
            Terminator::Jump { target } => vec![*target],
            Terminator::JumpIfFalse { target, next, .. } => vec![*target, *next],
            Terminator::Return(_) => Vec::new(),
        }
    }

    /// Os mesmos blocos de [`Terminator::successors`], para renumerar.
    pub fn successors_mut(&mut self) -> Vec<&mut BlockId> {
        match self {
            Terminator::StepCall { next, .. } | Terminator::Sleep { next, .. } => vec![next],
            Terminator::Jump { target } => vec![target],
            Terminator::JumpIfFalse { target, next, .. } => vec![target, next],
            Terminator::Return(_) => Vec::new(),
        }
    }
}
