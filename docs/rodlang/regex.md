# Regex Cabaret

RodLang exposes regular-expression helpers as ordinary pipeline functions. The input string is implicit, matching the rest of the scalar API.

## Functions

| Function | Result |
| --- | --- |
| `test(pattern)` | `bool` |
| `match(pattern)` | first matching `string` or `null` |
| `match_all(pattern)` | array of non-overlapping full matches |
| `capture(pattern)` | object of named captures or `null` |
| `regex_replace(pattern, replacement)` | globally replaced string |
| `regex_split(pattern)` | array of strings |
| `snake_case()` | snake_case string |
| `camel_case()` | lowerCamelCase string |
| `pascal_case()` | PascalCase string |
| `kebab_case()` | kebab-case string |

## Examples

```sh
echo '"rod-42"' | rod 'test("\\d+")'
echo '"rod-42"' | rod 'match("\\d+")'
echo '"a1 b22 c333"' | rod 'match_all("\\d+")'
echo '"2026-12"' | rod 'capture("(?<year>\\d{4})-(?<month>\\d{2})")'
echo '"a1 b22"' | rod 'regex_replace("\\d+", "#")'
echo '"a, b,c"' | rod 'regex_split(",\\s*")'
echo '"XMLHttp request_id"' | rod 'snake_case()'
```

Named replacements use the regex crate replacement syntax:

```sh
echo '"2026-12-02"' |
  rod 'regex_replace("(?<y>\\d{4})-(?<m>\\d{2})-(?<d>\\d{2})", "$m/$d/$y")'
```

## Semantics and limits

- Matching is Unicode-aware by default.
- Searches use Rust's finite-automata regex engine and avoid catastrophic backtracking.
- Look-around and backreferences are not supported.
- Patterns larger than 64 KiB are rejected before compilation.
- `capture` includes only named groups; an optional named group that did not participate becomes `null`.
- `regex_replace` replaces all non-overlapping matches.
- Regex compilation currently happens per function call. Caching is deliberately deferred until repeated-regex workloads justify it.
- Case conversion uses `heck` word-boundary rules, including acronym boundaries such as `XMLHttp` → `xml_http`.

The executable kitchen sink is `examples/rodlang/regex-cabaret.sh`.
