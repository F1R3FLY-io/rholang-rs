# Modality surface (rholang-rs)

Branch `f1r3lang-ca/T-4m`, cut from `f1r3lang-ca/integration` at `37edb06`.
The manager gave this work no tranche name. `T-4m` is this session's label for
the branch and can be renamed.

Task: `<|K|> phi` and `<|K; r|> phi` as a condition inside a where clause, with
`K` kept verbatim and spanned, and an AST node of its own.

## Decisions

1. **One token for the label.** `modal_label` is the text from `<|` through
   `|>`, matched by `/<\|([^|]|\|+[^|>])*\|+>/`. No change to the external
   scanner. The text between the delimiters may hold `|` and `>`. It ends at
   the first `|>`, so `K` cannot hold `|>`, and a modality cannot be written
   inside `K`.
2. **Precedence.** `modality` is a prefix operator at precedence 15, the
   precedence of `~`. So `<|K|> x and y` is `(<|K|> x) and y`.
3. **Where it parses.** The rule is a process form, like `not` and `~`. It
   parses wherever a process does, not only in a where clause. Whether it is
   allowed there is for the checker to say.
4. **Splitting `K` from `r`.** `K` ends at the first `;` that is outside every
   `()`, `[]`, `{}`, string and backtick quote. This is the only look the
   parser takes at the text. `K` and `r` are both kept exactly as written,
   white space included, each with its span.
5. **AST.** `Proc::Modality(Modality { kernel, kernel_span, grade, body })`.
   `grade` is `Option<ModalityGrade { text, span }>`. The name `grade` for `r`
   is this session's guess at what `r` is; the manager's message does not say.
6. **Other crates.** `rholang-lib` resolves and validates the condition and
   does not look at `K` or `r`. No other crate of this workspace matches on the
   node.

## What was run

Stable 1.97.0, with `RUSTFLAGS="-C target-feature=+aes,+sse2"`, which a
dependency of the workspace needs on this machine.

- `tree-sitter generate` (tree-sitter-cli 0.25.10) on the unchanged grammar
  gave the committed `parser.c` byte for byte. On the changed grammar it
  reported no conflict.
- `tree-sitter test`: 110 of 110. The 106 earlier cases are unchanged; 4 are
  new, in `test/corpus/modality.txt`.
- `cargo test -p rholang-parser --test modality_tests`: 9 passed.
- `cargo test --workspace`: 1,524 passed, 0 failed, 9 ignored.

## Not done

- No program of the corpus used `<|` or `|>` before. This was checked only by
  the tests above passing, not by a search of other repositories.
