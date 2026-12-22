//! O que o compilador grava em disco a partir do TAC: por enquanto, os
//! metadados de cada Workflow ([`metadata`]).

mod metadata;

pub use metadata::{
    EffectSet, Metadata, StackMap, StepSignature, SuspensionKind, WorkflowMetadata, metadata,
};
