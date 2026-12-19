# O-5 parser decisions (rholang-rs): conditions in where clauses

Branch `f1r3lang-ca/O-5-parser`, from `f1r3lang-ca/integration` at `37edb06`.
Brief: `docs/f1r3lang-ca/design/O-5-where-surface.md` on the node's
`f1r3lang-ca/O-5` (Session D).

## What it is built on

1. **Session B's modality commit is the first commit of this branch**
   (`ae58d0e` on `f1r3lang-ca/T-4m`, cherry-picked as `338f683`). The
   manager said to branch from integration and that the parser returns from
   Session B; B's work was pushed and not merged. It gives `<|K|> phi` and
   `<|K; r|> phi` as one `modal_label` token and a `Proc::Modality` node with
   `K` and `r` kept as text. This branch keeps that and builds the brief's
   tree over it. `docs/f1r3lang-ca/decisions/T-4m.md` came with it; its
   decision 2 (precedence 15) is replaced by decision 5 below.

## Where the tree is built

2. **The grammar parses a guard as Rholang; `cond.rs` reads it as the
   brief's grammar.** `rholang_parser::cond::where_condition(parser, guard)`
   returns `Matches { subject, condition }` with `Cond`, `Template`, `Piece`
   as in the brief, or a `CondError` with a span. Every node has its span;
   a threshold has its text and span; template text is copied byte for byte.
   The existing AST gains only `BinaryExpOp::Implies` (and B's
   `Proc::Modality`).
3. **Three things are parsed in a second step, with the parser itself**:
   the template between `<|` and `|>`, and the condition in a hole
   `${_ : cond}` (which may hold templates with holes of their own, to any
   depth). Their spans are moved to where the text sits in the program.
   The alternative, making holes and labels grammar rules, would put
   Rholang processes inside a template and change the node type the node's
   sort check already reads (`holes` as text); it was not taken.
4. **`matches` and the connectives.** In Rholang `matches` (6) binds tighter
   than `and` (5), `or` (4) and now `implies` (3), so
   `x matches a and b` parses as `(x matches a) and b`. The brief's grammar
   has one `matches` with the whole condition to its right. `where_condition`
   takes the connectives above the `matches` into its condition:
   `x matches (a and b)`. The result has the brief's precedence and
   association in every case tested, and where both readings are meaningful
   they are equivalent. **The grammar's precedence of `matches` was not
   changed**, because that would change what existing guards mean
   (`x matches 1 and y matches 2`). To be ruled with Session D's precedence
   choices.

## Session D's four choices, each in one place

5. **Precedence.** `PREC_IMPLIES = 3` and `PREC_MODALITY = 10` at the top
   of `grammar.js`. A modality binds as `not` does (the brief), not as `~`
   does (B's 15).
6. **`implies`.** `IMPLIES_WORD` at the top of `grammar.js`, and the word in
   the reserved list. It is a binary operator between any two processes,
   like `and` and `or`. **It is a reserved word now**: a program that used
   `implies` as a name no longer parses. No `.rho` file in this repository
   does.
7. **`<||>`.** No rule of its own: it is the label token with nothing
   between the delimiters, read as `context: None`. Changing the spelling
   is a change to the `modal_label` token.
8. **`${x}` against `${x:Sort}`.** Decided in one function, `cond.rs`
   `hole`: no colon is a value, `name : Sort` is a local, `_` a wildcard,
   `_ : cond` a condition hole, `[]` the context hole. Anything else is
   refused.

## The grammar and the scanner

9. **A hole ends at the brace that balances it**, not at the first `}`
   (`scanner.c`, `scan_hole_rest`): braces nest, a backquoted or fenced
   template inside a hole is passed over with its own holes, and a
   double-quoted string is passed over whole. Depth is limited to 64. A
   hole whose text holds one unbalanced backquote, which parsed before as a
   hole and was then refused by the node, is now a syntax error.
10. **`|>` inside a context's template.** The label token passes over a
    backquoted run whole, so `<|R:P`a |> b ${[]}`|> phi` reads the template
    to its closing backquote. Outside backquotes the label ends at the first
    `|>`. A fenced (three-backquote) or brace template as a context is not
    handled by the token: its text may not hold `|>`.
11. **`<|` and `|>` against the comparison operators** (asked for). `<|`
    is read only where a process may start and `<` only after an operand,
    so no program that parsed before reads differently; `1 <| 2` and
    `1 |> 2` were syntax errors and still are. Tested, with `<`, `<=`, `>`,
    `>=`, `<-`, `<<-`, `<=` as an arrow, `|`, `/\`.
12. **What the spec fixes is checked in `cond.rs`**: one `${[]}` in a
    context and none elsewhere, no wildcard in a context, a threshold only
    after a context. `false` is not a condition.
13. **A threshold** is whatever stands between the `;` and `|>`, trimmed,
    with its span. It is not checked to be a number.

## What was run

Stable 1.97.0, `RUSTFLAGS="-D warnings -C target-feature=+aes,+sse2"`.

- `tree-sitter generate` (0.25.10): no conflict reported.
- `tree-sitter test`: 116 of 116 (110 before; 6 new in
  `test/corpus/where_conditions.txt`).
- `cargo test -p rholang-parser --test where_condition_tests`: 13 passed.
  The six examples of the brief each give the expected tree and the
  expected source text under every node's span.
- `cargo test --workspace`: 1,537 passed, 0 failed, 9 ignored (1,524 before).
- `cargo clippy --workspace --all-targets` and `cargo fmt --all -- --check`:
  clean. `cargo fmt` reformatted Session B's `modality_tests.rs` (layout
  only).

Not run: the WebAssembly build of the grammar; a parse-time comparison.

14. Meredith's ruling of 2026-12-12 applies: agents commit under her
    identity with the `[agent]` prefix on `f1r3lang-ca/*` branches.

## Second round (manager's message of 2026-12-16, 16:53)

15. **The WebAssembly build of the grammar was run before the merge**
    (emscripten 3.1.6, `tree-sitter build --wasm`): it builds, loads in Node
    with web-tree-sitter 0.25.10, and parses the six examples, a nested
    condition hole with `implies`, and a comparison guard without error.
    `738d15a` was then merged into `f1r3lang-ca/integration` (`f6332873`).
16. **Grouping is switchable, and the default is no regrouping** (the
    manager's recommendation, pending Meredith). `cond::GROUPING` is the one
    place: `Grouping::AsWritten` takes exactly the right operand of
    `matches`, so a condition with connectives is written
    `c matches (<||> T and not U)`; `Grouping::Regrouped` is decision 4's
    reading. `where_condition` uses `GROUPING`; `where_condition_grouped`
    takes either. Under `AsWritten` a guard `x matches a and b` is refused
    with "one with connectives is written with parentheses" and the span of
    the whole guard. Example 4 of the brief is tested in its parenthesised
    form. Decision 4 is no longer the default.

## Third round (Meredith's ruling of 2026-12-19: the condition syntax is final)

17. **No regrouping; the switch is removed.** `matches` keeps Rholang's
    precedence, and a condition with connectives is written with
    parentheses. `Grouping`, `GROUPING` and `where_condition_grouped` are
    gone; `where_condition` takes exactly the right operand of `matches`.
    This closes decisions 4 and 16.
18. **`implies` is newly reserved.** It was an ordinary identifier before
    O-5. A program that uses `implies` as a name no longer parses. It has
    the lowest precedence of the connectives and associates to the right.
19. **The syntax is recorded as the language's** in
    `docs/f1r3lang-ca/where-conditions.md`, not as open choices.
