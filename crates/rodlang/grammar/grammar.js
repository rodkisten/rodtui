// Genesis grammar seed. This is deliberately a subset of the specification.
// Generate and test the parser before integrating it into the Rust crate.
module.exports = grammar({
  name: 'rodlang',
  extras: $ => [/[ \t\r]/, $.comment],
  word: $ => $.identifier,
  rules: {
    source_file: $ => seq(repeat(choice($._separator, $.declaration)), optional($.entry_point)),
    _separator: _ => choice('\n', ';'),
    declaration: $ => choice($.function_declaration, $.layout_declaration),
    function_declaration: $ => seq(optional('export'), 'fn', field('name', $.identifier), $.parameters, optional(seq('->', $.identifier)), $.function_body),
    layout_declaration: $ => seq(optional('export'), 'layout', field('name', $.identifier), optional($.parameters), $.layout_body),
    parameters: $ => seq('(', optional(seq($.parameter, repeat(seq(',', $.parameter)))), ')'),
    parameter: $ => seq(field('name', $.identifier), ':', field('type', $.identifier)),
    function_body: $ => seq('{', repeat($._separator), optional(seq('return', $._expression)), repeat($._separator), '}'),
    layout_body: $ => seq('{', repeat($._separator), optional(seq($.widget, repeat(seq(repeat1($._separator), $.widget)), repeat($._separator))), '}'),
    widget: $ => seq(field('name', $.identifier), optional(choice($.string, $.reference)), repeat($.property), optional($.layout_body)),
    property: $ => seq(field('name', $.identifier), optional(seq('=', $._expression))),
    entry_point: $ => seq('main', '=', $.identifier, repeat($._separator)),
    _expression: $ => choice($.string, $.number, $.reference, $.identifier, $.binary_expression),
    binary_expression: $ => choice(
      prec.left(1, seq($._expression, choice('+', '-'), $._expression)),
      prec.left(2, seq($._expression, choice('*', '/'), $._expression))
    ),
    reference: $ => seq('$', $.identifier),
    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*/,
    number: _ => /[0-9]+(\.[0-9]+)?/,
    string: _ => token(seq('"', repeat(choice(/[^"\\\n]/, /\\./)), '"')),
    comment: _ => token(seq('//', /[^\n]*/)),
  }
});
