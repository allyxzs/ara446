//! ARA 446 — Moinho: perfil de build local a partir de logs.
//!
//! Tempos por etapa, gargalos, cache hits e regressões entre
//! execuções. Só lê logs; nunca executa build alheio. 100% local,
//! Rust sem crates externas.

pub mod exemplo;
pub mod grafico;
pub mod json;
pub mod nucleo;
pub mod web;
