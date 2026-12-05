// Genesis grammar seed. This is deliberately a subset of the specification.
// Generate and test the parser before integrating it into the Rust crate.
module.exports = grammar({
  name: 'rodlang',
  extras: $ => [/[ \t\r]/, $.comment],
  word: $ => $.identifier,
  rules: {
    source_file: $ => seq(repeat(choice($._separator, $.declaration)), optional($.entry_point)),
    _separator: _ => choice('\n', ';'),
    declaration: $ => choice($.function_declaration, $.layout_declaration, $.state_declaration, $.derive_declaration, $.resource_declaration),
    function_declaration: $ => seq(optional('export'), 'fn', field('name', $.identifier), $.parameters, optional(seq('->', $.identifier)), $.function_body),
    layout_declaration: $ => seq(optional('export'), '#layout', field('name', $.identifier), optional($.parameters), $.layout_body),
    // As diretivas têm tokens explícitos: não são nomes de widgets.
    state_declaration: $ => seq('#state', '{', repeat($._separator), optional(seq($.state_binding, repeat(seq(repeat1($._separator), $.state_binding)), repeat($._separator))), '}'),
    resource_declaration: $ => seq('#resource', field('name', $.identifier), '{', repeat($._separator), optional(seq($.state_binding, repeat(seq(repeat1($._separator), $.state_binding)), repeat($._separator))), '}'),
    state_binding: $ => seq(field('name', $.identifier), '=', $._expression),
    derive_declaration: $ => seq('#derive', field('name', $.identifier), '=', $._expression),
    parameters: $ => seq('(', optional(seq($.parameter, repeat(seq(',', $.parameter)))), ')'),
    parameter: $ => seq(field('name', $.identifier), ':', field('type', $.identifier)),
    function_body: $ => seq('{', repeat($._separator), optional(seq('return', $._expression, repeat($._separator))), '}'),
    layout_body: $ => seq('{', repeat($._separator), optional(seq($.widget, repeat(seq(repeat1($._separator), $.widget)), repeat($._separator))), '}'),
    widget: $ => seq(field('name', $.identifier), optional(choice($.string, $.reference)), repeat($.property), optional($.layout_body)),
    property: $ => seq(field('name', $.identifier), optional(seq('=', $._expression))),
    entry_point: $ => seq('#main', $.identifier, repeat($._separator)),
    _expression: $ => choice($.string, $.number, $.reference, $.identifier, $.binary_expression, $.pipeline_expression, $.call_expression, $.array_expression, $.object_expression, $.index_expression, $.member_expression, $.record_expression, $.boolean, $.null_value),
    array_expression: $ => seq('[', repeat('\n'), optional(seq($._expression, repeat(seq(',', repeat('\n'), $._expression)), optional(','), repeat('\n'))), ']'),
    object_expression: $ => seq('{', repeat('\n'), optional(seq($.object_pair, repeat(seq(',', repeat('\n'), $.object_pair)), optional(','), repeat('\n'))), '}'),
    object_pair: $ => seq(field('key', choice($.identifier, $.string)), ':', field('value', $._expression)),
    index_expression: $ => prec.left(8, seq(field('target', $._expression), '[', field('index', $._expression), ']')),
    record_expression: $ => prec.right(seq('.', optional(field('member', $.identifier)))),
    member_expression: $ => prec.left(8, seq(field('target', $._expression), '.', field('member', $.identifier))),
    // O token inclui a quebra de linha somente quando seguido de |>.
    // Assim, uma nova declaração não vira continuação do pipeline.
    pipeline_expression: $ => prec.left(0, seq(field('input', $._expression), token(/(\n[ \t]*)*\|>/), field('stage', $.call_expression))),
    call_expression: $ => prec(7, seq(field('name', $.identifier), '(', repeat('\n'), optional(seq($._expression, repeat(seq(repeat('\n'), ',', repeat('\n'), $._expression)), optional(seq(repeat('\n'), ',')))), repeat('\n'), ')')),
    binary_expression: $ => choice(
      prec.left(1, seq($._expression, '||', $._expression)),
      prec.left(2, seq($._expression, '&&', $._expression)),
      prec.left(3, seq($._expression, choice('==', '!='), $._expression)),
      prec.left(4, seq($._expression, choice('<', '<=', '>', '>='), $._expression)),
      prec.left(5, seq($._expression, choice('+', '-'), $._expression)),
      prec.left(6, seq($._expression, choice('*', '/'), $._expression))
    ),
    boolean: _ => choice('true', 'false'),
    null_value: _ => 'null',
    reference: $ => seq('$', $.identifier),
    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*/,
    number: _ => /-?[0-9]+(\.[0-9]+)?/,
    string: _ => token(seq('"', repeat(choice(/[^"\\\n]/, /\\./)), '"')),
    comment: _ => token(seq('//', /[^\n]*/)),
  }
});
