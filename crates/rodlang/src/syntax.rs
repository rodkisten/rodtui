//! Tipos básicos compartilhados entre parser, AST e diagnósticos.

use serde::{Deserialize, Serialize};

/// Intervalo semiaberto de bytes UTF-8: inclui start, mas exclui end.
///
/// Usar offsets em bytes permite interoperar com Tree-sitter e fatiar
/// strings Rust, desde que os limites sejam fronteiras válidas de UTF-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    /// Option representa uma operação que pode falhar sem precisar de
    /// uma mensagem de erro. None indica um intervalo inválido.
    pub fn new(start: usize, end: usize) -> Option<Self> {
        (start <= end).then_some(Self { start, end })
    }

    /// O lifetime 'a vincula a fatia retornada ao texto emprestado.
    /// Nenhuma String nova é alocada; get evita panic em limites inválidos.
    pub fn slice<'a>(&self, source: &'a str) -> Option<&'a str> {
        source.get(self.start..self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_utf8_boundaries() {
        let source = "a🎪b";
        assert_eq!(Span::new(1, 5).unwrap().slice(source), Some("🎪"));
        assert_eq!(Span::new(2, 5).unwrap().slice(source), None);
        assert_eq!(Span::new(5, 1), None);
    }
}
