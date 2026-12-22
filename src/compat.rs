//! A comparação dos metadados de duas versões de um programa: o que impede a
//! versão nova de retomar os Checkpoints da antiga.

use std::collections::BTreeSet;
use std::fmt;

use crate::codegen::{Metadata, StackMap, StepSignature, SuspensionKind};

/// Lê o conteúdo de um `metadata.json`. O `Err` explica por que o texto não é
/// um que o `dormant build` gravaria. Só a formatação e a ordem das chaves
/// podem ser outras.
///
/// O hash de cada ponto não é recalculado. Se ele não corresponde aos campos,
/// quem diz é a comparação, que tem o outro lado para mostrar.
pub fn read_metadata(text: &str) -> Result<Metadata, String> {
    let metadata: Metadata = serde_json::from_str(text).map_err(|err| err.to_string())?;
    for (name, workflow) in &metadata.workflows {
        let mut previous = None;
        for point in &workflow.stack_maps {
            let id = point.suspension_id;
            let at = |problem: &str| format!("Workflow `{name}`, ponto #{id}: {problem}");
            if previous >= Some(id) {
                return Err(at("os pontos deveriam estar em ordem, sem repetição"));
            }
            previous = Some(id);
            check_point(point).map_err(|problem| at(&problem))?;
        }
    }
    // O serde ignora um campo a mais e aceita um campo opcional a menos.
    let json: serde_json::Value = serde_json::from_str(text).map_err(|err| err.to_string())?;
    if serde_json::to_value(&metadata).ok() != Some(json) {
        return Err("há campos a mais ou a menos".to_string());
    }
    Ok(metadata)
}

fn check_point(point: &StackMap) -> Result<(), String> {
    if (point.kind == SuspensionKind::Step) != point.step.is_some() {
        return Err("`kind` e `step` não combinam".to_string());
    }
    let signature = point.step.iter();
    let types = signature.flat_map(|step| step.params.iter().chain([&step.return_type]));
    if let Some(ty) = types.chain(point.vars.values()).find(|ty| !is_type(ty)) {
        return Err(format!("`{ty}` não é um tipo"));
    }
    let digest = point.stack_map_hash.strip_prefix("sha256:");
    if !digest.is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("`stackMapHash` não é um hash".to_string());
    }
    Ok(())
}

/// Se o texto é um dos que [`Ty`](crate::Ty) escreve.
fn is_type(text: &str) -> bool {
    let scalar = text.trim_end_matches("[]");
    matches!(scalar, "int" | "float" | "boolean" | "string" | "void")
}

/// O resultado de [`compare`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report<'a> {
    /// Os lugares da versão antiga cujos Checkpoints a nova recusa.
    pub incompatibilities: Vec<Finding<'a>>,
    /// O que vale a pena conferir, mas não impede nenhuma retomada.
    pub warnings: Vec<Finding<'a>>,
}

/// O que mudou num Workflow inteiro ou num Ponto de suspensão dele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding<'a> {
    pub workflow: &'a str,
    /// O ponto como está na versão antiga (ou na nova, se só existe nela).
    /// `None` se a mudança é do Workflow inteiro.
    pub point: Option<&'a StackMap>,
    /// Tudo o que mudou nele, e não só o primeiro motivo.
    pub changes: Vec<Change<'a>>,
}

/// Uma diferença entre as versões.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<'a> {
    /// O Workflow ou o ponto não existe na versão nova.
    Removed,
    /// O Workflow ou o ponto não existia na versão antiga.
    Added,
    /// Um Step virou `sleep`, ou o contrário. `None` é o `sleep`.
    Kind(Option<&'a StepSignature>, Option<&'a StepSignature>),
    StepName(&'a str, &'a str),
    StepParams(&'a [String], &'a [String]),
    StepReturnType(&'a str, &'a str),
    VarAdded {
        name: &'a str,
        ty: &'a str,
    },
    VarRemoved {
        name: &'a str,
        ty: &'a str,
    },
    VarType {
        name: &'a str,
        old: &'a str,
        new: &'a str,
    },
    /// O hash é outro, e nenhum campo mudou.
    OnlyHash,
    /// Os campos mudaram, e o hash é o mesmo.
    SameHash,
}

/// Compara a versão antiga com a nova.
///
/// Quem decide se um ponto é compatível é o `stackMapHash`, como no Runtime.
/// Os campos servem para explicar a diferença. O `suspensionId` diz qual ponto
/// da versão nova corresponde a cada um da antiga.
pub fn compare<'a>(old: &'a Metadata, new: &'a Metadata) -> Report<'a> {
    let mut report = Report::default();
    for (name, old) in &old.workflows {
        let finding = |point, changes| Finding {
            workflow: name,
            point,
            changes,
        };
        let Some(new) = new.workflows.get(name) else {
            let removed = finding(None, vec![Change::Removed]);
            report.incompatibilities.push(removed);
            continue;
        };
        for point in &old.stack_maps {
            let Some(new) = find(&new.stack_maps, point.suspension_id) else {
                let removed = finding(Some(point), vec![Change::Removed]);
                report.incompatibilities.push(removed);
                continue;
            };
            let mut changes = changes(point, new);
            if point.stack_map_hash != new.stack_map_hash {
                if changes.is_empty() {
                    changes.push(Change::OnlyHash);
                }
                let changed = finding(Some(point), changes);
                report.incompatibilities.push(changed);
            } else if !changes.is_empty() {
                changes.push(Change::SameHash);
                report.warnings.push(finding(Some(point), changes));
            }
        }
        for point in &new.stack_maps {
            if find(&old.stack_maps, point.suspension_id).is_none() {
                let added = finding(Some(point), vec![Change::Added]);
                report.warnings.push(added);
            }
        }
    }
    for name in new.workflows.keys() {
        if !old.workflows.contains_key(name) {
            report.warnings.push(Finding {
                workflow: name,
                point: None,
                changes: vec![Change::Added],
            });
        }
    }
    report
}

fn find(points: &[StackMap], id: u32) -> Option<&StackMap> {
    points.iter().find(|point| point.suspension_id == id)
}

/// As diferenças entre os campos que entram no hash.
fn changes<'a>(old: &'a StackMap, new: &'a StackMap) -> Vec<Change<'a>> {
    let mut changes = Vec::new();
    match (&old.step, &new.step) {
        (Some(old), Some(new)) => {
            if old.name != new.name {
                changes.push(Change::StepName(&old.name, &new.name));
            }
            if old.params != new.params {
                changes.push(Change::StepParams(&old.params, &new.params));
            }
            if old.return_type != new.return_type {
                changes.push(Change::StepReturnType(&old.return_type, &new.return_type));
            }
        }
        (None, None) => {}
        (old, new) => changes.push(Change::Kind(old.as_ref(), new.as_ref())),
    }
    let names: BTreeSet<&String> = old.vars.keys().chain(new.vars.keys()).collect();
    for name in names {
        match (old.vars.get(name), new.vars.get(name)) {
            (Some(old), Some(new)) if old != new => {
                changes.push(Change::VarType { name, old, new });
            }
            (Some(ty), None) => changes.push(Change::VarRemoved { name, ty }),
            (None, Some(ty)) => changes.push(Change::VarAdded { name, ty }),
            _ => {}
        }
    }
    changes
}

/// O lugar na primeira linha e uma linha recuada por mudança, sem quebra no fim.
impl fmt::Display for Finding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Workflow `{}`", self.workflow)?;
        if let Some(point) = self.point {
            let waits_for = point_kind(point.step.as_ref());
            write!(f, ", ponto #{} ({waits_for})", point.suspension_id)?;
        }
        for change in &self.changes {
            write!(f, "\n  - {change}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Change<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Change::Removed => f.write_str("não existe na versão nova"),
            Change::Added => f.write_str("só existe na versão nova"),
            Change::Kind(old, new) => {
                let article = |step: Option<_>| if step.is_some() { "o" } else { "um" };
                write!(
                    f,
                    "a espécie mudou: era {} {}, agora é {} {}",
                    article(old),
                    point_kind(old),
                    article(new),
                    point_kind(new)
                )
            }
            Change::StepName(old, new) => {
                write!(f, "o Step mudou de nome: era `{old}`, agora é `{new}`")
            }
            Change::StepParams(old, new) => write!(
                f,
                "os tipos dos parâmetros do Step mudaram: eram `({})`, agora são `({})`",
                old.join(", "),
                new.join(", ")
            ),
            Change::StepReturnType(old, new) => write!(
                f,
                "o tipo de retorno do Step mudou: era `{old}`, agora é `{new}`"
            ),
            Change::VarAdded { name, ty } => write!(
                f,
                "`{name}: {ty}` passou a ser Variável viva, e o Checkpoint antigo não a guarda"
            ),
            Change::VarRemoved { name, ty } => write!(
                f,
                "`{name}: {ty}` deixou de ser Variável viva, e o Checkpoint antigo ainda a guarda"
            ),
            Change::VarType { name, old, new } => write!(
                f,
                "a Variável viva `{name}` mudou de tipo: era `{old}`, agora é `{new}`"
            ),
            Change::OnlyHash => f.write_str(
                "o `stackMapHash` mudou, mas os campos são os mesmos: um dos arquivos foi editado \
                 ou veio de outra versão do compilador; grave os dois de novo com `dormant build`",
            ),
            Change::SameHash => f.write_str(
                "o `stackMapHash` é o mesmo, apesar das diferenças acima: um dos arquivos foi \
                 editado; grave os dois de novo com `dormant build`",
            ),
        }
    }
}

/// O que um Ponto de suspensão espera: um Step, pelo nome, ou um `sleep`.
fn point_kind(step: Option<&StepSignature>) -> String {
    step.map_or_else(
        || "`sleep`".to_string(),
        |step| format!("Step `{}`", step.name),
    )
}
