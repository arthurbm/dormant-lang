//! O que o compilador grava em disco a partir do TAC: o módulo JavaScript
//! ([`javascript`]), o Runtime que o executa ([`runtime`]) e os metadados de
//! cada Workflow ([`metadata`]).

mod javascript;
mod metadata;
mod runtime;

pub use javascript::{javascript, sibling_javascript};
pub use metadata::{
    EffectSet, Metadata, StackMap, StepSignature, SuspensionKind, WorkflowMetadata, metadata,
};
pub use runtime::{RUNTIME_FILE, runtime};
