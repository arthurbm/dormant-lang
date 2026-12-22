//! O CFG (grafo de fluxo de controle): os blocos básicos de uma função e os
//! saltos possíveis entre eles.
//!
//! Um **bloco básico** é uma sequência de instruções que sempre executa
//! inteira: só se entra nela pelo começo, e só se sai pelo fim. Cada bloco tem
//! um rótulo ([`BlockId`]), e o terminador dele diz quais são os sucessores.

use crate::tac::{Instr, Terminator};

/// O rótulo de um bloco: a posição dele em [`Cfg::blocks`]. Não é estável
/// entre versões do programa, nem entre passes de otimização. Quem identifica
/// um Ponto de suspensão é o `suspension_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub instrs: Vec<Instr>,
    pub terminator: Terminator,
}

/// Os blocos de uma função. A execução começa no primeiro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cfg {
    pub blocks: Vec<Block>,
}

impl Cfg {
    pub const ENTRY: BlockId = BlockId(0);

    pub fn block(&self, id: BlockId) -> &Block {
        &self.blocks[id.0]
    }

    pub fn ids(&self) -> impl Iterator<Item = BlockId> + use<> {
        (0..self.blocks.len()).map(BlockId)
    }

    /// Os saltos possíveis, como pares (de, para).
    pub fn edges(&self) -> Vec<(BlockId, BlockId)> {
        self.ids()
            .flat_map(|from| {
                let successors = self.block(from).terminator.successors();
                successors.into_iter().map(move |to| (from, to))
            })
            .collect()
    }

    /// Para cada bloco, se algum caminho a partir da entrada chega nele.
    pub fn reachable(&self) -> Vec<bool> {
        let mut reached = vec![false; self.blocks.len()];
        let mut pending = vec![Cfg::ENTRY];
        while let Some(id) = pending.pop() {
            if !std::mem::replace(&mut reached[id.0], true) {
                pending.extend(self.block(id).terminator.successors());
            }
        }
        reached
    }

    /// Remove os blocos inalcançáveis e renumera os que ficam, na mesma ordem.
    pub fn remove_unreachable(&mut self) {
        let reached = self.reachable();
        let mut kept = 0;
        let new_ids: Vec<BlockId> = reached
            .iter()
            .map(|&reached| {
                let id = BlockId(kept);
                kept += usize::from(reached);
                id
            })
            .collect();
        let mut reached = reached.into_iter();
        self.blocks.retain(|_| reached.next() == Some(true));
        for block in &mut self.blocks {
            for successor in block.terminator.successors_mut() {
                // Todo sucessor de um bloco alcançável também é alcançável.
                *successor = new_ids[successor.0];
            }
        }
    }
}
