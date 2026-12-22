//! Os escopos: que variável cada nome significa em cada ponto.

use std::collections::{HashMap, HashSet};

use crate::ast;
use crate::checker::{Checked, Checker, Reported, names};
use crate::ty::Ty;
use crate::typed::{Var, VarId};

/// Os nomes de um bloco. Os parâmetros ficam no mesmo escopo que o corpo da
/// função, como em JavaScript.
#[derive(Default)]
pub struct Scope<'a> {
    declared: HashMap<&'a str, Local>,
    /// Os nomes que o bloco ainda vai declarar. Em JavaScript um `let` cobre o
    /// nome desde o começo do bloco, e lê-lo antes da declaração é erro
    /// (*temporal dead zone*), mesmo que haja uma variável de fora com o mesmo
    /// nome. Sem este conjunto, o Dormant leria a de fora.
    pending: HashSet<&'a str>,
}

impl<'a> Scope<'a> {
    pub fn of_block(block: &'a [ast::Stmt]) -> Self {
        let pending = block.iter().filter_map(|stmt| match stmt {
            ast::Stmt::VarDecl { name, .. } => Some(name.as_str()),
            _ => None,
        });
        Scope {
            declared: HashMap::new(),
            pending: pending.collect(),
        }
    }
}

/// Uma variável declarada.
#[derive(Clone, Copy)]
pub struct Local {
    /// `None` se a declaração tinha erro. Usar a variável não gera outro.
    var: Option<VarId>,
    is_const: bool,
}

impl<'a> Checker<'a> {
    /// Procura uma variável, do escopo mais interno ao mais externo. `None` é
    /// "não há variável com esse nome": ele ainda pode ser uma função.
    fn lookup(&mut self, name: &str) -> Checked<Option<Local>> {
        for scope in self.scopes.iter().rev() {
            if let Some(local) = scope.declared.get(name) {
                return Ok(Some(*local));
            }
            if scope.pending.contains(name) {
                return Err(self.error(name, "variável usada antes da declaração"));
            }
        }
        Ok(None)
    }

    /// A variável que `name` significa numa leitura.
    pub fn read(&mut self, name: &str) -> Checked<Option<VarId>> {
        match self.lookup(name)? {
            None => Ok(None),
            Some(local) => local.var.map(Some).ok_or(Reported),
        }
    }

    /// A variável que `name` significa como alvo de uma atribuição.
    pub fn assignable(&mut self, name: &str) -> Checked<VarId> {
        if let Some(reason) = names::why_not_declarable(name) {
            return Err(self.error(name, reason));
        }
        match self.lookup(name)? {
            Some(local) if local.is_const => {
                Err(self.error(name, "variável `const` não pode ser reatribuída"))
            }
            Some(local) => local.var.ok_or(Reported),
            None if self.functions.get(name).is_some() => {
                Err(self.error(name, "é uma função e não pode ser reatribuída"))
            }
            None => Err(self.error(name, "variável não declarada")),
        }
    }

    /// Declara uma variável no escopo atual. Com `ty` ausente (a declaração
    /// tinha erro), o nome fica declarado mesmo assim, para não ser acusado de
    /// novo a cada uso.
    pub fn declare(&mut self, name: &'a str, ty: Option<Ty>, is_const: bool) -> Checked<VarId> {
        let scope = self.scopes.last_mut().expect("há sempre um escopo aberto");
        scope.pending.remove(name);
        if scope.declared.contains_key(name) {
            return Err(self.error(name, "nome já declarado neste escopo"));
        }
        let allowed = match names::why_not_declarable(name) {
            Some(reason) => Err(self.error(name, reason)),
            None => ty.ok_or(Reported),
        };
        let var = allowed.map(|ty| {
            self.vars.push(Var {
                name: name.to_string(),
                ty,
            });
            VarId(self.vars.len() - 1)
        });
        let local = Local {
            var: var.ok(),
            is_const,
        };
        let scope = self.scopes.last_mut().expect("há sempre um escopo aberto");
        scope.declared.insert(name, local);
        var
    }
}
