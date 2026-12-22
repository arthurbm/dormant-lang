//! Os metadados de cada Workflow, gravados em `<arquivo>.metadata.json`: o
//! Stack map de cada Ponto de suspensão e o Effect set.
//!
//! O arquivo é feito para ficar versionado junto do código e ser comparado com
//! o de outra versão, antes do deploy. Por isso as chaves saem sempre na mesma
//! ordem, e os tipos são gravados com o texto do fonte.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::analysis::{LiveVariables, solve_mfp};
use crate::cfg::BlockId;
use crate::tac::{Function, Local, TacProgram, Terminator};
use crate::typed::{Signature, SuspensionId, TypedProgram, VarId};

const ALWAYS_JSON: &str = "textos, listas e mapas de texto sempre viram JSON";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub workflows: BTreeMap<String, WorkflowMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowMetadata {
    pub effect_set: EffectSet,
    /// Os Pontos de suspensão alcançáveis, na ordem de `suspensionId`. Um
    /// ponto inalcançável deixa um buraco na numeração.
    pub stack_maps: Vec<StackMap>,
}

/// Os Steps que o Workflow pode chamar, sem repetição, na ordem da primeira
/// ocorrência no fonte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectSet {
    /// Todos os que aparecem no corpo.
    pub conservative: Vec<String>,
    /// Só os que algum caminho do TAC alcança.
    pub refined: Vec<String>,
}

/// O que um Checkpoint gravado num Ponto de suspensão contém.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackMap {
    pub suspension_id: u32,
    pub kind: SuspensionKind,
    /// O Step esperado, ou `None` num `sleep`.
    pub step: Option<StepSignature>,
    /// As Variáveis vivas e seus tipos, pelo nome do fonte.
    pub vars: BTreeMap<String, String>,
    /// Um resumo de `kind`, `step` e `vars`. Dois pontos com o mesmo hash
    /// aceitam os mesmos Checkpoints.
    pub stack_map_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SuspensionKind {
    Step,
    Sleep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepSignature {
    pub name: String,
    pub params: Vec<String>,
    pub return_type: String,
}

impl Metadata {
    /// O conteúdo do arquivo, com a quebra de linha no fim.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect(ALWAYS_JSON) + "\n"
    }
}

/// Calcula os metadados de todos os Workflows.
///
/// O Effect set conservador vem do programa verificado. O resto vem do TAC no
/// estado em que ele estiver: depois de otimizado, o Stack map e o Effect set
/// refinado encolhem sem nenhuma mudança aqui.
pub fn metadata(program: &TypedProgram, tac: &TacProgram) -> Metadata {
    let workflows = tac.workflows.iter().map(|function| {
        let name = &function.signature.name;
        let workflow = program
            .workflow(name)
            .expect("todo Workflow do TAC vem do programa verificado");
        let points = suspension_points(program, function);
        let stack_maps: Vec<_> = points.into_iter().map(|point| point.stack_map).collect();
        let effect_set = EffectSet {
            conservative: workflow
                .effect_set()
                .into_iter()
                .map(String::from)
                .collect(),
            refined: called_steps(&stack_maps),
        };
        let metadata = WorkflowMetadata {
            effect_set,
            stack_maps,
        };
        (name.clone(), metadata)
    });
    Metadata {
        workflows: workflows.collect(),
    }
}

/// Um Ponto de suspensão alcançável.
pub(super) struct SuspensionPoint {
    pub stack_map: StackMap,
    /// As variáveis de `stack_map.vars`, na mesma ordem. O Stack map as
    /// conhece pelo nome do fonte, e o código gerado, pelo [`VarId`].
    pub saved: Vec<VarId>,
    /// O lugar que recebe o resultado do Step, na retomada.
    pub dst: Option<Local>,
    /// O bloco em que a execução continua.
    pub next: BlockId,
}

/// Os Pontos de suspensão alcançáveis, na ordem de `suspensionId`.
pub(super) fn suspension_points(
    program: &TypedProgram,
    function: &Function,
) -> Vec<SuspensionPoint> {
    let cfg = &function.cfg;
    let live = solve_mfp(cfg, &LiveVariables);
    let reachable = cfg.reachable();
    let points = cfg.ids().filter(|id| reachable[id.0]).filter_map(|id| {
        let terminator = &cfg.block(id).terminator;
        let (suspension_id, step, next) = match terminator {
            Terminator::StepCall {
                suspension_id,
                step,
                next,
                ..
            } => {
                let step = program
                    .step(step)
                    .expect("o verificador garante que o Step existe");
                (*suspension_id, Some(&step.signature), *next)
            }
            Terminator::Sleep {
                suspension_id,
                next,
                ..
            } => (*suspension_id, None, *next),
            _ => return None,
        };
        let saved = checkpoint_vars(function, live.exit(id), terminator.dst());
        let vars = saved
            .iter()
            .map(|(name, var)| (name.clone(), function.vars[var.0].ty.to_string()))
            .collect();
        Some(SuspensionPoint {
            stack_map: StackMap::new(suspension_id, step, vars),
            saved: saved.into_values().collect(),
            dst: terminator.dst(),
            next,
        })
    });
    let mut points: Vec<_> = points.collect();
    points.sort_by_key(|point| point.stack_map.suspension_id);
    points
}

/// As variáveis que o Checkpoint guarda, por nome: `LV_exit \ {dst}`. O destino do Step
/// fica fora porque ainda não tem valor quando o Checkpoint é gravado; quem o
/// preenche é o resultado, na retomada.
///
/// # Panics
///
/// Se um temporário atravessar o Ponto de suspensão, ou se duas variáveis
/// vivas tiverem o mesmo nome. As duas coisas são defeitos do compilador, e o
/// Checkpoint sairia errado sem que ninguém notasse. O abaixamento só usa um
/// temporário no comando que o criou, e um Ponto de suspensão só existe no
/// nível superior do Workflow, onde os nomes não se repetem.
fn checkpoint_vars(
    function: &Function,
    live_exit: &BTreeSet<Local>,
    dst: Option<Local>,
) -> BTreeMap<String, VarId> {
    let mut vars = BTreeMap::new();
    for local in live_exit.iter().filter(|local| Some(**local) != dst) {
        let Local::Var(var) = local else {
            panic!("o temporário {local:?} atravessa um Ponto de suspensão");
        };
        let name = &function.vars[var.0].name;
        let previous = vars.insert(name.clone(), *var);
        assert!(
            previous.is_none(),
            "duas variáveis `{name}` vivas no mesmo Ponto de suspensão"
        );
    }
    vars
}

fn called_steps(stack_maps: &[StackMap]) -> Vec<String> {
    let mut steps = Vec::new();
    for step in stack_maps.iter().filter_map(|point| point.step.as_ref()) {
        if !steps.contains(&step.name) {
            steps.push(step.name.clone());
        }
    }
    steps
}

impl StackMap {
    fn new(
        suspension_id: SuspensionId,
        step: Option<&Signature>,
        vars: BTreeMap<String, String>,
    ) -> Self {
        let kind = match step {
            Some(_) => SuspensionKind::Step,
            None => SuspensionKind::Sleep,
        };
        let step = step.map(StepSignature::from);
        let stack_map_hash = stack_map_hash(kind, step.as_ref(), &vars);
        StackMap {
            suspension_id: suspension_id.0,
            kind,
            step,
            vars,
            stack_map_hash,
        }
    }
}

impl From<&Signature> for StepSignature {
    fn from(signature: &Signature) -> Self {
        StepSignature {
            name: signature.name.clone(),
            params: signature.params.iter().map(|p| p.ty.to_string()).collect(),
            return_type: signature.return_type.to_string(),
        }
    }
}

/// `"sha256:"` e o SHA-256 do JSON canônico de `{ kind, step, vars }`: sem
/// espaços, com as chaves nesta ordem e `vars` em ordem alfabética.
///
/// O hash vai em cada Checkpoint. Mudar esta função, ou a ordem dos campos
/// daqui e de [`StepSignature`], faz o Runtime recusar os que já existem.
fn stack_map_hash(
    kind: SuspensionKind,
    step: Option<&StepSignature>,
    vars: &BTreeMap<String, String>,
) -> String {
    #[derive(Serialize)]
    struct Canonical<'a> {
        kind: SuspensionKind,
        step: Option<&'a StepSignature>,
        vars: &'a BTreeMap<String, String>,
    }
    let json = serde_json::to_string(&Canonical { kind, step, vars }).expect(ALWAYS_JSON);
    let digest = Sha256::digest(json);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}
