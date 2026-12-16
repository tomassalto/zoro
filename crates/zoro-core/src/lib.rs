// SPDX-License-Identifier: MPL-2.0
//! Deterministic run lifecycle for Zoro's offline coordinator.
//! The caller owns event routing and performs any external actions.

#![forbid(unsafe_code)]

pub mod context;
pub mod offline;
mod run;

pub use run::*;
