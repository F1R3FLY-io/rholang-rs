# T-2b decisions (rholang-rs): foreign-language term (FLT) surface

Branch `f1r3lang-ca/T-2b` from `f1r3lang-ca/T-1` at `9679107`.
Source of truth for the surface: Dylon's lexer, mettail-rust
`snapshot/f1r3lang-dev-20261212` @ `e3c492d`, `languages/src/rholang.rs`
(tokens `FltOpenBacktick`, `FltOpenFence`, `FltOpenBrace` and their raw modes),
and the programs in `demos/flt-assay-desk` and `demos/flt-church-desk`.

## What was built

1. **Grammar.** `flt` is a new ground expression: an opener token, then any
   mix of `flt_text` and `flt_hole`, then `flt_close`. It is accepted wherever
   a process is, so also after `@` as a name.

2. **The head and opener are one token.** `selector:Type` plus the delimiter
   is a single regex token, taken from the source lexer character for
   character: `[a-zA-Z_][a-zA-Z0-9_]*:[a-zA-Z_][a-zA-Z0-9_]*(\.[a-zA-Z_][a-zA-Z0-9_]*)*`
   followed by one backtick, three backticks, or `{`. No space is possible
   inside it. Being one token is what keeps it apart from a URI literal and
   from `new s:Theory`: it is only ever tried where a process may start, and
   there it is longer than the bare identifier it begins with.

3. **External scanner, not regex tokens, for the body.** `src/scanner.c`.
   Regex tokens cannot express the raw modes in tree-sitter for two reasons.
   (a) Whitespace and comments are `extras`, which the generated lexer skips
   between any two tokens; inside a body they are guest text. A comment
   marker could even win the longest-match contest against a body chunk
   (`//` runs to the end of the line, past a closer on that line). The
   external scanner runs before the generated lexer and before extras are
   skipped, so it sees the body untouched. (b) A brace body closes at its own
   brace, which needs a nesting count across holes; the scanner keeps that
   count as its only state.

4. **AST.** `Proc::ForeignTerm(ForeignTerm)` with the selector (`Id`), the
   type path (`TheoryRef`, the type T-1 introduced), the opener kind, the raw
   body text and its span, and the ordered holes with their spans. The body
   text is a slice of the source from the end of the opener to the start of
   the closer, holes included.

5. **Unterminated body.** New `ParsingError::UnterminatedForeignTerm`, whose
   span is the opener (`lambda:Term` plus delimiter). A `$` that opens no
   hole is reported as `Unexpected('$')` at the `$`. Without this the report
   was the s-expression of everything from the failure to the end of input.

6. **`rholang-lib` (semantic analysis) needed an arm for the new variant.**
   A term's holes are treated as uses of process variables in process
   position and as binders in pattern position, the same as a bare variable.
   Its message type is `Unknown`. This compiles and the crate's existing
   tests pass; no new test exercises it.

7. **No C-library dependency in the scanner** beyond tree-sitter's allocator
   header, so it adds nothing to what a WebAssembly build already needs. The
   WebAssembly build itself was not run.

## Where this does not match Dylon's lexer

8. **A fenced body may contain one or two backticks in a row.** Required by
   the tranche. In the source lexer the fenced mode's text token excludes
   every backtick and only three in a row are a token, so a lone or doubled
   backtick inside a fenced body is a lexical error there. Here it is guest
   text; three in a row close the body.

9. **Where an opener is recognised.** The source lexer is modal and
   context-free: in host mode, text shaped like an opener is an opener
   wherever it occurs. tree-sitter's lexer only tries tokens the parser can
   accept at that point, so here the same text is an opener only where a
   process may start. On every program that parses, the two agree. They can
   differ in which error is reported for a program that is already invalid,
   for example `new s:Theory{` (here: a typed declaration followed by a stray
   brace; there: an FLT opener).

10. **Errors, not tokens.** The source lexer fails with a lexical error; this
    parser returns a syntax error with a span. The cases agree (unterminated
    body, unterminated hole, a `$` that opens no hole) but the messages and
    positions are this parser's own.

## Where it matches, checked deliberately

11. **A `$` that does not open a hole is rejected**, in every body form. The
    source lexer has no token for it (text excludes `$`, a hole needs `${`),
    so guest text cannot contain a bare `$`. Kept as is; whether guest
    languages need `$` is a question for the surface's owners.

12. **A hole is `${` up to the first `}`**, whatever is between, including
    nothing, spaces, or a backtick. The parser records the text as written
    and does not check that it names a variable.

13. **Three backticks beat one.** `lambda:Term``` ` opens a fence, never an
    empty backtick body followed by a backtick, by longest match in both.

14. **Head identifiers follow the source lexer, not rholang-rs's `var`.** So
    `_:Term` is a head and `x':Term` is not, although `x'` is a valid Rholang
    variable.

## Open, for Meredith and Dylon

18. **A bare `$` in guest text is rejected** (item 11). This follows the
    source lexer, but it means a guest language cannot use `$` in its own
    syntax at all. **Proposed change, not made:** treat `$` as ordinary guest
    text unless it is immediately followed by `{`, in all three body forms, so
    that only `${` opens a hole. If adopted it has to change in both places,
    this scanner and the source lexer's raw modes, or the two surfaces accept
    different programs. Recorded 2026-12-12 at the manager's direction;
    nothing changes until they decide.

## Evidence

15. All 13 `.rho` programs in the two demo directories parse here without
    error (run with the tree-sitter CLI; not added to this repository).
16. Every `.rho` file in this repository was parsed before and after. All 112
    that parsed without error have identical trees. Among the 75 that already
    contained errors, 36 differ in how error recovery labels the unparseable
    part: the 35 test-format files noted in T-1, plus
    `tests/corpus/old/log_time.rho`, which was already an error before.
17. The golden snapshots are unchanged.
