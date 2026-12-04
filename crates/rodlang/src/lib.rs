//! 🎪 Fundação da RodLang, independente do motor de terminal.
//!
//! Cada módulo possui uma responsabilidade pequena. A CLI poderá consumir
//! esta biblioteca sem que ela precise conhecer Clap ou Ratatui.

pub mod builtin;
pub mod diagnostic;
pub mod syntax;
pub mod parser;
pub mod check;
pub mod highlight;
pub mod inspect;
pub mod palette;
pub mod ast;
pub mod expression;
pub mod semantic;
pub mod dependency;
pub mod types;
pub mod eval;
pub mod reactive;

pub mod function;

pub mod codec;

pub mod query;

pub mod collection;

pub mod scalar;

pub mod pattern;

pub mod math;

pub mod resource;

pub mod stream;

pub mod scheduler;

pub mod resource_config;
