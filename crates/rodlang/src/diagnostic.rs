//! Diagnósticos estruturados, independentes da apresentação no terminal.

use crate::syntax::Span;
use serde::{Deserialize, Serialize};

/// Um enum limita a severidade às variantes conhecidas pelo compilador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Hint,
}

/// O diagnóstico possui suas Strings: pode sobreviver ao texto original
/// e ser enviado à CLI, ao LSP ou a outro processo via serialização.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub suggestion: Option<String>,
}

/// Recebe strings emprestadas e retorna uma referência a um candidato.
/// O lifetime 'a garante que o resultado não sobreviva aos candidatos.
/// A distância Damerau-Levenshtein vem de strsim: não reinventamos o algoritmo.
pub fn suggest<'a>(input: &str, candidates: &[&'a str]) -> Option<&'a str> {
    candidates
        .iter()
        .copied()
        .map(|candidate| (strsim::damerau_levenshtein(input, candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min_by(|a, b| a.cmp(b))
        .map(|(_, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_nearby_directives() {
        assert_eq!(suggest("#resouce", &["#state", "#resource"]), Some("#resource"));
        assert_eq!(suggest("unrelated", &["#state"]), None);
    }
}
