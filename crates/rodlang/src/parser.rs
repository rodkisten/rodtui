//! Ponte entre a gramática Tree-sitter e o código Rust.

use tree_sitter::{InputEdit, Language, Parser, Tree};
use tree_sitter_language::LanguageFn;

// A função é fornecida pelo parser C gerado. A assinatura segue a ABI
// esperada por LanguageFn; o bloco unsafe fica restrito a essa fronteira.
extern "C" {
    fn tree_sitter_rodlang() -> *const ();
}

pub fn language() -> Language {
    // SAFETY: o símbolo é ligado pelo build.rs e gerado pelo Tree-sitter.
    let function = unsafe { LanguageFn::from_raw(tree_sitter_rodlang) };
    function.into()
}

/// Mantém o parser para reutilizar sua configuração entre documentos.
pub struct RodParser {
    parser: Parser,
}

impl RodParser {
    pub fn new() -> Result<Self, tree_sitter::LanguageError> {
        let mut parser = Parser::new();
        // ? propaga o erro de incompatibilidade da ABI ao chamador.
        parser.set_language(&language())?;
        Ok(Self { parser })
    }

    /// A árvore retornada possui seus próprios dados; não empresta source.
    pub fn parse(&mut self, source: &str) -> Option<Tree> {
        self.parser.parse(source, None)
    }

    /// Recebe uma árvore antiga por referência mutável para ajustar seus
    /// offsets antes de reutilizá-la. O chamador fornece o texto atualizado
    /// e uma edição cujos offsets e posições correspondem ao texto antigo.
    pub fn reparse(&mut self, source: &str, previous: &mut Tree, edit: &InputEdit) -> Option<Tree> {
        previous.edit(edit);
        self.parser.parse(source, Some(previous))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tree_sitter::Point;

    #[test]
    fn parses_record_fields_in_layout_properties() {
        for expression in [
            ".",
            ".name",
            ".user.name",
            ".items[0].name",
            "round(sqrt(81))",
            "81 |> sqrt() |> round()",
        ] {
            let source = format!("#layout Demo {{ text value = {expression} }}\n#main Demo");
            let tree = RodParser::new().unwrap().parse(&source).unwrap();
            assert!(
                !tree.root_node().has_error(),
                "{expression}: {}",
                tree.root_node().to_sexp()
            );
        }
    }

    #[test]
    fn parses_layout() {
        let mut parser = RodParser::new().unwrap();
        let tree = parser
            .parse("#layout Demo { text \"Hi\" }\n#main Demo")
            .unwrap();
        assert!(!tree.root_node().has_error());
    }

    #[test]
    fn reparses_changed_number() {
        let mut parser = RodParser::new().unwrap();
        let mut tree = parser.parse("#derive count = 1").unwrap();
        let edit = InputEdit {
            start_byte: 16,
            old_end_byte: 17,
            new_end_byte: 18,
            start_position: Point::new(0, 16),
            old_end_position: Point::new(0, 17),
            new_end_position: Point::new(0, 18),
        };
        let updated = parser
            .reparse("#derive count = 42", &mut tree, &edit)
            .unwrap();
        assert!(!updated.root_node().has_error());
        assert_eq!(updated.root_node().end_byte(), 18);
    }
}
