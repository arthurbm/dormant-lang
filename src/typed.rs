//! A árvore tipada: o que o verificador devolve.
//!
//! O verificador não anota a AST: ele a **elabora** noutra árvore
//! ([`TypedProgram`]), em que tudo o que dependia de contexto já está
//! resolvido (ADR 0006). Quem a percorre não procura nomes, não infere tipos e
//! não encontra construções que as regras da linguagem proíbem:
//!
//! - cada variável é um [`VarId`], único na função, e o nome do fonte fica em
//!   [`Var`];
//! - cada expressão tem o seu [`Ty`], e a promoção de `int` para `float` é um
//!   nó ([`ExprKind::Promote`]);
//! - `await` virou [`WorkflowStmt::StepCall`] ou [`WorkflowStmt::Sleep`], que
//!   só existem no nível superior do corpo de um Workflow;
//! - as strings têm os escapes decodificados e as constantes do prelúdio
//!   (`DIA`…) viraram literais.

use crate::ty::Ty;

/// Um programa verificado. As funções ficam separadas por papel, cada grupo na
/// ordem do fonte.
#[derive(Debug, Clone, PartialEq)]
pub struct TypedProgram {
    pub workflows: Vec<Workflow>,
    pub steps: Vec<Step>,
    pub helpers: Vec<Helper>,
}

impl TypedProgram {
    pub fn workflow(&self, name: &str) -> Option<&Workflow> {
        self.workflows.iter().find(|w| w.signature.name == name)
    }

    pub fn step(&self, name: &str) -> Option<&Step> {
        self.steps.iter().find(|s| s.signature.name == name)
    }

    pub fn helper(&self, name: &str) -> Option<&Helper> {
        self.helpers.iter().find(|h| h.signature.name == name)
    }
}

/// O que quem chama precisa saber de uma função.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub export: bool,
    pub params: Vec<Param>,
    /// O tipo do valor devolvido. Em Workflows e Steps, é o `T` de
    /// `Promise<T>`.
    pub return_type: Ty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: Ty,
}

/// Uma função com `"use workflow"`.
#[derive(Debug, Clone, PartialEq)]
pub struct Workflow {
    pub signature: Signature,
    /// Todas as variáveis da função, indexadas por [`VarId`]. As primeiras são
    /// os parâmetros, na ordem: o parâmetro `i` é `VarId(i)`.
    pub vars: Vec<Var>,
    pub body: Vec<WorkflowStmt>,
}

impl Workflow {
    /// O Effect set conservador: os Steps chamados em qualquer ponto do corpo,
    /// sem repetição, na ordem da primeira ocorrência.
    pub fn effect_set(&self) -> Vec<&str> {
        let mut steps = Vec::new();
        for stmt in &self.body {
            if let WorkflowStmt::StepCall { step, .. } = stmt
                && !steps.contains(&step.as_str())
            {
                steps.push(step);
            }
        }
        steps
    }
}

/// Uma função com `"use step"`.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub signature: Signature,
    pub body: StepBody,
}

/// De onde vem o corpo de um Step.
#[derive(Debug, Clone, PartialEq)]
pub enum StepBody {
    /// Escrito em Dormant, no mesmo arquivo. `vars` segue a convenção de
    /// [`Workflow::vars`].
    Local { vars: Vec<Var>, body: Vec<Stmt> },
    /// Escrito em TypeScript livre, fora do alcance do compilador: só a
    /// assinatura é conhecida (modo `--islands`).
    External,
}

/// Uma função auxiliar, sem diretiva.
#[derive(Debug, Clone, PartialEq)]
pub struct Helper {
    pub signature: Signature,
    pub purity: Purity,
    /// Segue a convenção de [`Workflow::vars`].
    pub vars: Vec<Var>,
    pub body: Vec<Stmt>,
}

/// O que chamar uma função auxiliar pode causar além de devolver um valor. A
/// ordem das variantes é a de gravidade: a classe de uma auxiliar é a maior
/// entre as de tudo o que ela executa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Purity {
    /// Só devolve um valor. Se ninguém o usa, a chamada pode ser removida.
    Pure,
    /// Pode falhar ou não terminar (`while`, recursão, `idiv`, `%`,
    /// indexação). Não tem efeito externo, mas removê-la mudaria o programa.
    MayTrap,
    /// Chega a um `console.log`. Um Workflow não pode chamá-la.
    Impure,
}

/// O identificador de uma variável, único dentro da função. É o índice dela em
/// `vars`. Duas variáveis de mesmo nome em blocos diferentes têm `VarId`s
/// diferentes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VarId(pub usize);

/// Uma variável local ou um parâmetro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Var {
    /// O nome no fonte, usado no Stack map e nos Checkpoints.
    pub name: String,
    pub ty: Ty,
}

/// O identificador de um Ponto de suspensão: a posição dele no Workflow,
/// contada de 0 na ordem do fonte, antes de qualquer otimização.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SuspensionId(pub u32);

/// Um comando do nível superior de um Workflow. É o único lugar da árvore em
/// que cabe um Ponto de suspensão: um [`Stmt`] não consegue representar um.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkflowStmt {
    Stmt(Stmt),
    /// `dst = await step(args);`
    StepCall {
        suspension_id: SuspensionId,
        /// A variável que recebe o resultado, se houver. Ela pode ser `float`
        /// com um Step que devolve `int`: é a única promoção sem nó próprio, e
        /// se deduz comparando o tipo da variável com o do retorno do Step.
        dst: Option<VarId>,
        step: String,
        args: Vec<Expr>,
    },
    /// `await sleep(duration);`, com a duração em milissegundos. Em
    /// `x = await sleep(…);`, a atribuição de `void` a `x` vem como um comando
    /// à parte, logo depois.
    Sleep {
        suspension_id: SuspensionId,
        duration: Expr,
    },
}

/// Um comando que executa sem suspender.
#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// Uma declaração ou uma atribuição. Depois da verificação as duas fazem a
    /// mesma coisa: guardam um valor numa variável. O valor já tem o tipo dela.
    Assign {
        var: VarId,
        value: Expr,
    },
    If {
        cond: Expr,
        then_block: Vec<Stmt>,
        /// Vazio se não houver `else`. Um `else if` é um bloco com um só `If`.
        else_block: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    /// Sem expressão, devolve `void`. A expressão já tem o tipo de retorno.
    Return(Option<Expr>),
    Expr(Expr),
}

/// Uma expressão com o seu tipo.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub ty: Ty,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    /// O texto já com os escapes decodificados.
    Str(String),
    Bool(bool),
    /// O valor de `void` (`undefined` em JavaScript).
    Void,
    Var(VarId),
    List(Vec<Expr>),
    /// Um `int` usado onde se espera `float`. Não muda o número, só o tipo.
    Promote(Box<Expr>),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    /// Avalia os dois lados, da esquerda para a direita.
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Só avalia `rhs` se `lhs` não decidir o resultado (curto-circuito).
    Logical {
        op: LogicalOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// `target[index]`, com `target` lista e `index` `int`.
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    /// Chamada de uma função auxiliar.
    Call {
        helper: String,
        args: Vec<Expr>,
    },
    /// `console.log(args)`, de tipo `void`.
    Log(Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// `!`, sobre `boolean`.
    Not,
    /// `-`, sobre `int` ou `float`.
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalOp {
    And,
    Or,
}

/// Um operador que sempre avalia os dois operandos. Fora em `Concat`, eles têm
/// o mesmo tipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `+` entre dois `int` ou dois `float`.
    Add,
    /// `+` em que um lado é `string` e o outro é `string`, `int`, `float` ou
    /// `boolean`.
    Concat,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`, sempre entre dois `float`.
    Div,
    /// `%`; o resto por zero é erro de execução.
    Rem,
    /// `idiv(a, b)`: divisão entre dois `int`, truncada em direção a zero; por
    /// zero é erro de execução.
    Idiv,
    /// `===`, entre dois escalares do mesmo tipo.
    Eq,
    /// `!==`, nas mesmas condições.
    Ne,
    /// `<`, entre números, como os três seguintes.
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
}
