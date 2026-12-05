;; Diretivas e palavras-chave recebem categorias distintas.
["#layout" "#main" "#state" "#derive"] @keyword.directive
["export" "fn" "return"] @keyword
(function_declaration name: (identifier) @function)
(layout_declaration name: (identifier) @type)
(parameter name: (identifier) @variable.parameter)
(parameter type: (identifier) @type)
(widget name: (identifier) @function)
(property name: (identifier) @property)
(reference (identifier) @variable)
(string) @string
(number) @number
(boolean) @constant.builtin
(null_value) @constant.builtin
(comment) @comment
["+" "-" "*" "/" "=" "->"] @operator
