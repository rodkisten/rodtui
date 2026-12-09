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

/// Sugere funções nativas e funções declaradas pelo usuário.
pub fn suggest_function(name: &str, user: &[&str]) -> Option<String> {
    let mut candidates: Vec<String> = crate::builtin::names().map(str::to_owned).collect();
    candidates.extend(
        crate::codec::NAMES
            .iter()
            .map(|candidate| (*candidate).to_owned()),
    );
    candidates.extend(["jq", "jq_all"].into_iter().map(str::to_owned));
    candidates.extend(user.iter().map(|candidate| (*candidate).to_owned()));
    candidates
        .into_iter()
        .map(|candidate| (strsim::damerau_levenshtein(name, &candidate), candidate))
        .filter(|(distance, _)| *distance <= 2)
        .min_by(|a, b| a.cmp(b))
        .map(|(_, candidate)| candidate)
}

/// Renderiza um diagnóstico em qualquer destino que implemente Write.
/// O parâmetro genérico permite usar stderr, arquivos ou `Vec<u8>` em testes.
/// Ariadne recebe offsets em bytes explicitamente, preservando Unicode.
pub fn render<W: std::io::Write>(
    diagnostic: &Diagnostic,
    filename: &str,
    source: &str,
    writer: W,
    color: bool,
) -> std::io::Result<()> {
    use ariadne::{Color, Config, IndexType, Label, Report, ReportKind, Source};

    // Validamos os limites antes de entregá-los à biblioteca externa.
    if diagnostic.span.slice(source).is_none() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Invalid diagnostic span",
        ));
    }

    let kind = match diagnostic.severity {
        Severity::Error => ReportKind::Error,
        Severity::Warning => ReportKind::Warning,
        Severity::Hint => ReportKind::Advice,
    };
    let span = (filename, diagnostic.span.start..diagnostic.span.end);
    let mut report = Report::build(kind, span.clone())
        .with_config(
            Config::default()
                .with_index_type(IndexType::Byte)
                .with_color(color),
        )
        .with_code(&diagnostic.code)
        .with_message(&diagnostic.message)
        .with_label(
            Label::new(span)
                .with_color(match diagnostic.severity {
                    Severity::Error => Color::Fixed(204),
                    Severity::Warning => Color::Fixed(220),
                    Severity::Hint => Color::Fixed(141),
                })
                .with_message("here"),
        );

    // O pattern matching extrai a sugestão sem mover a String do diagnóstico.
    if let Some(suggestion) = &diagnostic.suggestion {
        report = report.with_help(suggestion);
    }
    report
        .finish()
        .write((filename, Source::from(source)), writer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_builtin_typos() {
        assert_eq!(suggest_function("uppper", &[]).as_deref(), Some("upper"));
        assert_eq!(suggest_function("chunck", &[]).as_deref(), Some("chunk"));
    }

    #[test]
    fn suggests_nearby_directives() {
        assert_eq!(
            suggest("#resouce", &["#state", "#resource"]),
            Some("#resource")
        );
        assert_eq!(suggest("unrelated", &["#state"]), None);
    }
}
