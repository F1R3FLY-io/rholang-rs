//! A seal after a signed receive continuation: `for(...) {% P %}[t]`.
//!
//! The normative where form is
//!
//! ```text
//! {% for( ptrn <- chan where {% cond %}[t1] ){% P %}[t2] %}[s]
//! ```
//!
//! `){% P %}[t2]` is the signed term `{% P %}[t2]` standing as the body. It
//! must be the same tree as the block spelling `){ {% P %}[t2] }`.

use rholang_parser::{
    RholangParser,
    ast::{AnnProc, Proc},
};
use rstest::rstest;
use validated::Validated;

fn parse(source: &str) -> Vec<AnnProc<'static>> {
    // The parser and the source must outlive the tree handed back.
    let parser: &'static RholangParser<'static> = Box::leak(Box::new(RholangParser::new()));
    let source: &'static str = Box::leak(source.to_owned().into_boxed_str());
    match parser.parse(source) {
        Validated::Good(procs) => procs.into_iter().collect(),
        Validated::Fail(failures) => panic!("`{source}` failed to parse: {failures:?}"),
    }
}

fn parses(source: &str) -> bool {
    matches!(RholangParser::new().parse(source), Validated::Good(_))
}

fn one(source: &str) -> AnnProc<'static> {
    let procs = parse(source);
    assert_eq!(
        procs.len(),
        1,
        "one top-level process expected in `{source}`"
    );
    procs[0]
}

/// The for-comprehension of `source`, looking through an outer signed term.
fn the_for(top: AnnProc<'static>) -> AnnProc<'static> {
    match top.proc {
        Proc::SignedTerm { proc, .. } => *proc,
        _ => top,
    }
}

fn is_signed(proc: &AnnProc) -> bool {
    matches!(proc.proc, Proc::SignedTerm { .. })
}

/// The name a ground signature seals with, for `{% P %}[name]`.
fn seal_name(proc: &AnnProc) -> String {
    match proc.proc {
        Proc::SignedTerm { sig, .. } => format!("{sig:?}"),
        other => panic!("expected a signed term, got {other:?}"),
    }
}

// ---- the normative form ----

#[test]
fn the_full_normative_form_parses_with_all_three_seals_in_place() {
    let top = one("{% for( @x <- chan where {% x == 1 %}[t1] ){% out!(x) %}[t2] %}[s]");

    // [s] seals the whole receive
    assert!(is_signed(&top), "outer seal missing: {:?}", top.proc);
    assert!(seal_name(&top).contains("\"s\""));

    let Proc::ForComprehension {
        receipts,
        proc: body,
    } = the_for(top).proc
    else {
        panic!("expected a for-comprehension inside the outer seal");
    };

    // [t1] seals the guard
    let guard = receipts[0].guard.expect("a where clause");
    assert!(is_signed(&guard), "guard seal missing: {:?}", guard.proc);
    assert!(seal_name(&guard).contains("\"t1\""));
    let Proc::SignedTerm {
        proc: condition, ..
    } = guard.proc
    else {
        unreachable!()
    };
    assert!(matches!(condition.proc, Proc::BinaryExp { .. }));

    // [t2] seals the continuation
    assert!(
        is_signed(body),
        "continuation seal missing: {:?}",
        body.proc
    );
    assert!(seal_name(body).contains("\"t2\""));
    let Proc::SignedTerm {
        proc: continuation, ..
    } = body.proc
    else {
        unreachable!()
    };
    assert!(matches!(continuation.proc, Proc::Send { .. }));
}

// ---- the sealed continuation is the block spelling ----

/// Both spellings, laid out so that `{% P %}[t]` starts at the same column in
/// each: the block's `{ ` and ` }` are replaced by two spaces.
fn both_spellings(head: &str, signed_body: &str, tail: &str) -> (String, String) {
    (
        format!("{head}  {signed_body}  {tail}"),
        format!("{head}{{ {signed_body} }}{tail}"),
    )
}

#[rstest]
#[case::ground_seal("{% out!(x) %}[t]")]
#[case::seal_with_a_limit("{% out!(x) %}[t; 100]")]
#[case::compound_seal("{% out!(x) %}[a (*) b]")]
#[case::hashed_seal("{% out!(x) %}[# x]")]
#[case::transfer_seal("{% out!(x) %}[a -o b]")]
#[case::nested_signed_body("{% {% Nil %}[u] | out!(x) %}[t]")]
fn a_sealed_continuation_is_the_block_spelling(#[case] signed_body: &str) {
    let (sealed, block) = both_spellings("for(@x <- chan)", signed_body, "");
    let (sealed, block) = (one(&sealed), one(&block));

    let Proc::ForComprehension {
        receipts: sealed_receipts,
        proc: sealed_body,
    } = sealed.proc
    else {
        panic!("expected a for-comprehension");
    };
    let Proc::ForComprehension {
        receipts: block_receipts,
        proc: block_body,
    } = block.proc
    else {
        panic!("expected a for-comprehension");
    };

    // The body is the same signed term, node for node and position for
    // position: `AnnProc` equality compares every span inside it.
    assert!(is_signed(sealed_body));
    assert_eq!(sealed_body, block_body);
    assert_eq!(sealed_receipts, block_receipts);

    // The one difference: the for-comprehension itself ends at the seal's `]`
    // in one spelling and at the block's `}` in the other, two columns on.
    assert_eq!(sealed.span.start, block.span.start);
    assert_eq!(sealed.span.end.line, block.span.end.line);
    assert_eq!(sealed.span.end.col + 2, block.span.end.col);
}

#[test]
fn the_limit_of_a_sealed_continuation_is_recorded() {
    let top = one("for(@x <- chan){% Nil %}[t; 100]");
    let Proc::ForComprehension { proc: body, .. } = top.proc else {
        panic!("expected a for-comprehension");
    };
    let Proc::SignedTerm { limit, .. } = body.proc else {
        panic!("expected a signed body, got {:?}", body.proc);
    };
    assert_eq!(*limit, Some(100));
}

#[test]
fn an_unsealed_continuation_is_still_its_bare_body() {
    // `{% P %}` with no seal unwraps to P, as before
    let (unsealed, block) = (
        one("for(@x <- chan){% out!(x) %}"),
        one("for(@x <- chan){  out!(x)  }"),
    );
    let (
        Proc::ForComprehension {
            proc: unsealed_body,
            ..
        },
        Proc::ForComprehension {
            proc: block_body, ..
        },
    ) = (unsealed.proc, block.proc)
    else {
        panic!("expected two for-comprehensions");
    };
    assert!(matches!(unsealed_body.proc, Proc::Send { .. }));
    assert_eq!(unsealed_body, block_body);
}

// ---- each seal present and absent: all eight combinations ----

#[rstest]
fn every_combination_of_the_three_seals_parses_to_the_matching_shape(
    #[values(false, true)] guard_sealed: bool,
    #[values(false, true)] continuation_sealed: bool,
    #[values(false, true)] outer_sealed: bool,
) {
    let guard = if guard_sealed {
        "{% x == 1 %}[t1]"
    } else {
        "x == 1"
    };
    let continuation = if continuation_sealed {
        "{% out!(x) %}[t2]"
    } else {
        "{% out!(x) %}"
    };
    let receive = format!("for( @x <- chan where {guard} ){continuation}");
    let source = if outer_sealed {
        format!("{{% {receive} %}}[s]")
    } else {
        receive
    };

    let top = one(&source);
    assert_eq!(is_signed(&top), outer_sealed, "outer seal in `{source}`");

    let Proc::ForComprehension {
        receipts,
        proc: body,
    } = the_for(top).proc
    else {
        panic!("`{source}`: expected a for-comprehension");
    };
    let guard = receipts[0].guard.expect("a where clause");
    assert_eq!(is_signed(&guard), guard_sealed, "guard seal in `{source}`");
    assert_eq!(
        is_signed(body),
        continuation_sealed,
        "continuation seal in `{source}`"
    );

    // whatever the seals, the condition and the continuation are the same
    let condition = match guard.proc {
        Proc::SignedTerm { proc, .. } => *proc,
        _ => guard,
    };
    assert!(
        matches!(condition.proc, Proc::BinaryExp { .. }),
        "`{source}`"
    );
    let continuation = match body.proc {
        Proc::SignedTerm { proc, .. } => *proc,
        _ => *body,
    };
    assert!(matches!(continuation.proc, Proc::Send { .. }), "`{source}`");
}

#[rstest]
fn every_combination_agrees_with_its_block_spelling(
    #[values(false, true)] guard_sealed: bool,
    #[values(false, true)] outer_sealed: bool,
) {
    let guard = if guard_sealed {
        "{% x == 1 %}[t1]"
    } else {
        "x == 1"
    };
    let head = format!("for( @x <- chan where {guard} )");
    let (open, close) = if outer_sealed {
        ("{% ", " %}[s]")
    } else {
        ("", "")
    };
    let (sealed, block) = both_spellings(&format!("{open}{head}"), "{% out!(x) %}[t2]", close);

    let (
        Proc::ForComprehension {
            receipts: sealed_receipts,
            proc: sealed_body,
        },
        Proc::ForComprehension {
            receipts: block_receipts,
            proc: block_body,
        },
    ) = (the_for(one(&sealed)).proc, the_for(one(&block)).proc)
    else {
        panic!("expected two for-comprehensions");
    };
    assert_eq!(sealed_body, block_body);
    assert_eq!(sealed_receipts, block_receipts);
}

// ---- a `[` after a continuation ----

#[test]
fn a_bracket_right_after_a_continuation_is_its_seal_wherever_the_space_falls() {
    for source in [
        "for(@x <- chan){% Nil %}[t]",
        "for(@x <- chan){% Nil %} [t]",
        "for(@x <- chan){% Nil %}\n  [t]",
    ] {
        let Proc::ForComprehension { proc: body, .. } = one(source).proc else {
            panic!("`{source}`: expected a for-comprehension");
        };
        assert!(
            is_signed(body),
            "`{source}`: the bracket should seal the continuation"
        );
    }
}

#[test]
fn a_list_can_still_follow_a_continuation_through_an_operator() {
    let top = one("for(@x <- chan){% Nil %} | [1, 2]");
    assert!(matches!(top.proc, Proc::Par { .. }));
    assert!(parses("for(@x <- chan){% Nil %}[t] | [1, 2]"));
}

/// Top-level processes may be written one after another with nothing between
/// them. A list written that way straight after a signed continuation used to
/// be a second top-level process; its `[` is now read as the start of a seal.
#[test]
fn a_juxtaposed_list_after_a_signed_continuation_is_now_read_as_a_seal() {
    // a list that is not a signature is a syntax error here
    assert!(!parses("for(@x <- chan){% Nil %} [1, 2]"));
    // one that is, becomes the seal: one process, not two
    assert_eq!(parse("for(@x <- chan){% Nil %} [t]").len(), 1);
    // after the seal, juxtaposition works as before
    assert_eq!(parse("for(@x <- chan){% Nil %}[t] [1, 2]").len(), 2);
    // and a block continuation is untouched: the list is a second process
    assert_eq!(parse("for(@x <- chan){ Nil } [1, 2]").len(), 2);
}

#[test]
fn a_seal_needs_a_signature_and_a_closing_bracket() {
    assert!(!parses("for(@x <- chan){% Nil %}[]"));
    assert!(!parses("for(@x <- chan){% Nil %}[t"));
    assert!(!parses("for(@x <- chan){% Nil %}[t;]"));
}

#[test]
fn a_seal_follows_only_a_signed_continuation_not_a_block() {
    // `){ P }[t]` stays what it was: a receive, then the list `[t]`
    assert_eq!(parse("for(@x <- chan){ Nil }[t]").len(), 2);
}
