# Conditions in where clauses

This is the syntax of the language, by Meredith's ruling of 2026-12-19.

A receive may carry a guard of the form

    for(@x <- c where x matches COND) { P }

`x` is a variable the receive binds. `COND` is a condition.

## Conditions

    COND ::= true
           | TEMPLATE
           | not COND
           | COND and COND
           | COND or COND
           | COND implies COND
           | <||> COND
           | <|K|> COND
           | <|K; r|> COND
           | ( COND )

Precedence, tightest first: `not` and the modalities; `and`; `or`;
`implies`. `and` and `or` associate to the left. `implies` associates to
the right: `a implies b implies c` is `a implies (b implies c)`.

## `matches` and parentheses

`matches` keeps Rholang's precedence, which is tighter than `and`, `or` and
`implies`. The condition is exactly the right operand of `matches`. Nothing
is regrouped. A condition with connectives is written with parentheses:

    c matches (<||> T and not U)

Without them, `c matches a and b` is Rholang's `(c matches a) and b`. That is
not a condition, and it is refused with the span of the whole guard.

## Modalities

- `<||> phi`: the term itself can take a step to a term that satisfies
  `phi`.
- `<|K|> phi`: placed in the context `K`, the term can take a step to a term
  that satisfies `phi`. `K` is a template with one context hole, `${[]}`.
- `<|K; r|> phi`: as `<|K|> phi`, with the threshold `r`.

There is no box form.

## `implies`

`implies` is a reserved word. It cannot be used as a name.

## Templates

A template is a term of a theory, written as any foreign-language term:
``Theory:Sort`text` ``. Its text is the theory's, kept exactly as written.
Holes in it:

- `${x}` is the value of `x`, a variable the receive binds.
- `${x:Sort}` is a variable local to the template, of the sort `Sort`.
- `${_}` is any term, and `${_ : COND}` is any term that satisfies `COND`.
- `${[]}` is the context hole, in the `K` of a modality only.
