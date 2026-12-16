//! Modal conditions: `<|K|> phi` and `<|K; r|> phi`.
//!
//! `K` and `r` are text of a theory. The parser keeps them as written, with
//! their spans, and does not parse them.

use rholang_parser::{
    RholangParser, SourcePos, SourceSpan,
    ast::{AnnProc, BinaryExpOp, Modality, Proc, UnaryExpOp, Var},
};
use validated::Validated;

fn parse_one<'a>(parser: &'a RholangParser<'a>, source: &'a str) -> AnnProc<'a> {
    match parser.parse(source) {
        Validated::Good(procs) => {
            assert_eq!(procs.len(), 1, "one process expected in {source:?}");
            procs[0]
        }
        Validated::Fail(errors) => panic!("{source:?} does not parse: {errors:?}"),
    }
}

fn modality<'a>(proc: AnnProc<'a>) -> &'a Modality<'a> {
    match proc.proc {
        Proc::Modality(modality) => modality,
        other => panic!("expected a modality, found {other:?}"),
    }
}

fn guard<'a>(parser: &'a RholangParser<'a>, source: &'a str) -> AnnProc<'a> {
    match parse_one(parser, source).proc {
        Proc::ForComprehension { receipts, .. } => {
            receipts[0].guard.expect("the receipt has a where clause")
        }
        other => panic!("expected a for comprehension, found {other:?}"),
    }
}

fn is_var(proc: AnnProc<'_>, name: &str) -> bool {
    matches!(proc.proc, Proc::ProcVar(Var::Id(id)) if id.name == name)
}

fn span(line: usize, from: usize, to: usize) -> SourceSpan {
    SourceSpan {
        start: SourcePos { line, col: from },
        end: SourcePos { line, col: to },
    }
}

#[test]
fn the_plain_form_parses_in_a_where_clause() {
    let parser = RholangParser::new();
    let condition = guard(&parser, "for (@x <- a where <|K|> x) { Nil }");
    let modality = modality(condition);
    assert_eq!(modality.kernel, "K");
    assert_eq!(modality.kernel_span, span(1, 22, 23));
    assert_eq!(modality.grade, None);
    assert!(is_var(modality.body, "x"));
    assert_eq!(
        condition.span,
        span(1, 20, 27),
        "the node spans the label and the condition"
    );
}

#[test]
fn the_graded_form_parses_in_a_where_clause() {
    let parser = RholangParser::new();
    let modality = modality(guard(&parser, "for (@x <- a where <|K; r|> x) { Nil }"));
    assert_eq!(modality.kernel, "K");
    assert_eq!(modality.kernel_span, span(1, 22, 23));
    let grade = modality.grade.expect("the graded form has a grade");
    assert_eq!(grade.text, " r");
    assert_eq!(grade.span, span(1, 24, 26));
    assert!(is_var(modality.body, "x"));
}

#[test]
fn both_forms_parse_alone() {
    let parser = RholangParser::new();
    let plain = modality(parse_one(&parser, "<|K|> x"));
    assert_eq!((plain.kernel, plain.grade), ("K", None));
    let graded = modality(parse_one(&parser, "<|K; r|> x"));
    assert_eq!(
        (graded.kernel, graded.grade.map(|grade| grade.text)),
        ("K", Some(" r"))
    );
}

#[test]
fn the_kernel_is_kept_verbatim_and_may_hold_bars_and_brackets() {
    let parser = RholangParser::new();
    let source = "<| a | b |> x";
    let plain = modality(parse_one(&parser, source));
    assert_eq!(
        plain.kernel, " a | b ",
        "white space and `|` are kept as written"
    );
    assert_eq!(plain.kernel_span, span(1, 3, 10));

    let nested = modality(parse_one(&parser, "<|f(a; b) | [c; d] > e || g; 0.5|> x"));
    assert_eq!(nested.kernel, "f(a; b) | [c; d] > e || g");
    assert_eq!(nested.grade.map(|grade| grade.text), Some(" 0.5"));

    let quoted = modality(parse_one(&parser, r#"<|say("a;b"); r|> x"#));
    assert_eq!(
        quoted.kernel, r#"say("a;b")"#,
        "a `;` in a string does not end the kernel"
    );

    let trailing_bar = modality(parse_one(&parser, "<|a ||> x"));
    assert_eq!(
        trailing_bar.kernel, "a |",
        "the label ends at the first `|>`"
    );
}

#[test]
fn a_kernel_on_several_lines_has_a_span_on_several_lines() {
    let parser = RholangParser::new();
    let modality = modality(parse_one(&parser, "<|first\n  second;\n r|> x"));
    assert_eq!(modality.kernel, "first\n  second");
    assert_eq!(
        modality.kernel_span,
        SourceSpan {
            start: SourcePos { line: 1, col: 3 },
            end: SourcePos { line: 2, col: 9 },
        }
    );
    let grade = modality.grade.expect("graded");
    assert_eq!(grade.text, "\n r");
    assert_eq!(grade.span.end, SourcePos { line: 3, col: 3 });
}

fn check_under_not(source: &str) {
    let parser = RholangParser::new();
    match guard(&parser, source).proc {
        Proc::UnaryExp {
            op: UnaryExpOp::Not,
            arg,
        } => assert!(is_var(modality(*arg).body, "x")),
        other => panic!("expected `not`, found {other:?}"),
    }
}

fn check_under_binary(source: &str, op: BinaryExpOp) {
    let parser = RholangParser::new();
    match guard(&parser, source).proc {
        Proc::BinaryExp {
            op: found,
            left,
            right,
        } => {
            assert_eq!(*found, op);
            assert!(is_var(modality(*left).body, "x"));
            assert!(is_var(modality(*right).body, "y"));
        }
        other => panic!("expected {op:?}, found {other:?}"),
    }
}

#[test]
fn both_forms_parse_under_not_and_or() {
    for label in ["<|K|>", "<|K; r|>"] {
        check_under_not(&format!("for (@x <- a where not {label} x) {{ Nil }}"));
        for (word, op) in [("and", BinaryExpOp::And), ("or", BinaryExpOp::Or)] {
            check_under_binary(
                &format!("for (@x <- a where {label} x {word} {label} y) {{ Nil }}"),
                op,
            );
        }
    }
}

#[test]
fn a_modality_binds_like_negation() {
    let parser = RholangParser::new();
    match parse_one(&parser, "<|K|> x and y").proc {
        Proc::BinaryExp {
            op: BinaryExpOp::And,
            left,
            right,
        } => {
            assert!(
                is_var(modality(*left).body, "x"),
                "the modality takes `x`, not `x and y`"
            );
            assert!(is_var(*right, "y"));
        }
        other => panic!("expected `and`, found {other:?}"),
    }
    let under_modality = modality(parse_one(&parser, "<|K|> ~x"));
    assert!(matches!(
        under_modality.body.proc,
        Proc::UnaryExp {
            op: UnaryExpOp::Negation,
            ..
        }
    ));
    match parse_one(&parser, "~ <|K|> x").proc {
        Proc::UnaryExp {
            op: UnaryExpOp::Negation,
            arg,
        } => assert!(is_var(modality(*arg).body, "x")),
        other => panic!("expected `~`, found {other:?}"),
    }
    let twice = modality(parse_one(&parser, "<|K|> <|L; r|> x"));
    assert_eq!(modality(twice.body).kernel, "L");
    let grouped = modality(parse_one(&parser, "<|K|> { x and y }"));
    assert!(matches!(
        grouped.body.proc,
        Proc::BinaryExp {
            op: BinaryExpOp::And,
            ..
        }
    ));
}

#[test]
fn programs_near_the_new_tokens_parse_as_before() {
    let parser = RholangParser::new();
    for source in [
        "for (@x <- a where x < 3) { Nil }",
        "x!({| 1, 2 |})",
        "for (@{| a, b |} <- c) { Nil }",
        "a!(1) | b!(2)",
        "match x { y where y > 1 => Nil _ => Nil }",
        "for (@x <- a where x <= 3 or x > 5) { Nil }",
    ] {
        assert!(
            matches!(parser.parse(source), Validated::Good(_)),
            "{source}"
        );
    }
}

#[test]
fn an_unclosed_label_is_a_parse_error() {
    let parser = RholangParser::new();
    assert!(matches!(parser.parse("<|K x"), Validated::Fail(_)));
    assert!(
        matches!(parser.parse("<|K|>"), Validated::Fail(_)),
        "a modality needs a condition"
    );
}
