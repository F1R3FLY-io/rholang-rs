//! Foreign-language terms: `<selector>:<Type>` + opener + raw guest body + closer.
//!
//! Syntax only. The parser keeps the body verbatim and records its holes; it
//! does not parse the guest language.

use std::{fs, path::PathBuf};

use rholang_parser::{
    RholangParser, SourcePos,
    ast::{BinaryExpOp, Bind, ForeignTerm, ForeignTermOpener, Name, Proc},
    parser::errors::{AnnParsingError, ParsingError},
};
use rstest::rstest;
use validated::Validated;

/// The foreign term sent in `x!(<term>)`.
fn sent(source: &str) -> ForeignTerm<'static> {
    // The parser and the source must outlive the term handed back.
    let parser: &'static RholangParser<'static> = Box::leak(Box::new(RholangParser::new()));
    let source: &'static str = Box::leak(source.to_owned().into_boxed_str());
    let procs = match parser.parse(source) {
        Validated::Good(procs) => procs,
        Validated::Fail(failures) => panic!("`{source}` failed to parse: {failures:?}"),
    };
    assert_eq!(
        procs.len(),
        1,
        "one top-level process expected in `{source}`"
    );
    match procs[0].proc {
        Proc::Send { inputs, .. } => match inputs[0].proc {
            Proc::ForeignTerm(term) => term.clone(),
            other => panic!("expected a foreign term, got {other:?}"),
        },
        other => panic!("expected a send, got {other:?}"),
    }
}

fn errors(source: &str) -> Vec<AnnParsingError> {
    match RholangParser::new().parse(source) {
        Validated::Good(procs) => panic!("`{source}` should not parse, got {procs:?}"),
        Validated::Fail(failures) => failures
            .iter()
            .flat_map(|failure| failure.errors.iter().cloned())
            .collect(),
    }
}

fn parses(source: &str) -> bool {
    matches!(RholangParser::new().parse(source), Validated::Good(_))
}

fn hole_names<'a>(term: &ForeignTerm<'a>) -> Vec<&'a str> {
    term.holes.iter().map(|hole| hole.name).collect()
}

fn at(line: usize, col: usize) -> SourcePos {
    SourcePos { line, col }
}

// ---- the three opener forms ----

#[test]
fn a_backtick_term_keeps_its_head_and_body() {
    let term = sent("s!(lambda:Term`lam x. x`)");
    assert_eq!(term.selector.name, "lambda");
    assert_eq!(term.ty.path, "Term");
    assert_eq!(term.opener, ForeignTermOpener::Backtick);
    assert_eq!(term.body, "lam x. x");
    assert!(term.holes.is_empty());
}

#[test]
fn a_fenced_term_keeps_its_head_and_body() {
    let term = sent("s!(lambda:Term```lam x. x```)");
    assert_eq!(term.opener, ForeignTermOpener::Fence);
    assert_eq!(term.body, "lam x. x");
}

#[test]
fn a_brace_term_keeps_its_head_and_body() {
    let term = sent("s!(lambda:Term{lam x. x})");
    assert_eq!(term.opener, ForeignTermOpener::Brace);
    assert_eq!(term.body, "lam x. x");
}

#[test]
fn the_type_may_be_a_dotted_path() {
    let term = sent("s!(lambda:SystemF.Term`x`)");
    assert_eq!(term.ty.path, "SystemF.Term");
    assert_eq!(term.ty.segments().collect::<Vec<_>>(), ["SystemF", "Term"]);
}

#[test]
fn an_empty_body_is_allowed_in_every_form() {
    assert_eq!(sent("s!(lambda:Term``)").body, "");
    assert_eq!(sent("s!(lambda:Term{})").body, "");
    // six backticks are a fence and its closer, not a backtick term
    let fenced = sent("s!(lambda:Term``````)");
    assert_eq!((fenced.opener, fenced.body), (ForeignTermOpener::Fence, ""));
}

// ---- positions ----

#[test]
fn spans_locate_the_selector_the_type_the_body_and_each_hole() {
    //          1         2
    // 1234567890123456789012345
    // s!(lambda:Term`a ${r} b`)
    let term = sent("s!(lambda:Term`a ${r} b`)");
    assert_eq!(term.selector.pos, at(1, 4));
    assert_eq!(
        (term.ty.span.start, term.ty.span.end),
        (at(1, 11), at(1, 15))
    );
    assert_eq!(
        (term.body_span.start, term.body_span.end),
        (at(1, 16), at(1, 24))
    );
    assert_eq!(term.body, "a ${r} b");
    assert_eq!(term.holes.len(), 1);
    assert_eq!(
        (term.holes[0].span.start, term.holes[0].span.end),
        (at(1, 18), at(1, 22))
    );
}

#[test]
fn a_body_may_span_lines_and_is_kept_verbatim() {
    let term = sent("s!(lambda:Term```\n  lam x.\n    x\n```)");
    assert_eq!(term.body, "\n  lam x.\n    x\n");
    assert_eq!(
        (term.body_span.start, term.body_span.end),
        (at(1, 18), at(4, 1))
    );
}

#[test]
fn leading_and_trailing_spaces_belong_to_the_body() {
    assert_eq!(sent("s!(lambda:Term`  x  `)").body, "  x  ");
    assert_eq!(sent("s!(lambda:Term{  x  })").body, "  x  ");
}

// ---- what a body may contain ----

#[test]
fn a_brace_body_may_contain_balanced_braces() {
    let term = sent("s!(lambda:Term{ lam x. { x { y } } z })");
    assert_eq!(term.body, " lam x. { x { y } } z ");
}

#[test]
fn a_brace_body_closes_at_its_own_brace_not_a_nested_one() {
    // the send's `)` follows the term's closing brace directly
    assert!(parses("s!(lambda:Term{ {} {{}} }) | Nil"));
    assert!(!parses("s!(lambda:Term{ { })"));
}

#[test]
fn a_fenced_body_may_contain_one_or_two_backticks() {
    let term = sent("s!(lambda:Term```a ` b `` c```)");
    assert_eq!(term.body, "a ` b `` c");
}

#[test]
fn a_backtick_body_may_contain_braces_and_a_brace_body_backticks() {
    assert_eq!(sent("s!(lambda:Term`{ } }{`)").body, "{ } }{");
    assert_eq!(sent("s!(lambda:Term{ ` `` })").body, " ` `` ");
}

#[test]
fn comment_markers_inside_a_body_are_guest_text() {
    let line = sent("s!(lambda:Term`a // b`)");
    assert_eq!(line.body, "a // b");

    let block = sent("s!(lambda:Term`a /* b */ c`)");
    assert_eq!(block.body, "a /* b */ c");

    // a `//` whose line also holds the closer must not swallow the closer,
    // and an unclosed `/*` in one body must not reach into what follows
    let term = sent("s!(lambda:Term{ a // b }, lambda:Term`/* open`, 1)");
    assert_eq!(term.body, " a // b ");

    let fenced = sent("s!(lambda:Term```\n// a guest line\n/* and\n   more */\n```)");
    assert_eq!(fenced.body, "\n// a guest line\n/* and\n   more */\n");
}

#[test]
fn host_looking_text_inside_a_body_is_guest_text() {
    let term = sent(r#"s!(lambda:Term`new x in { "str" | @y!(1) }`)"#);
    assert_eq!(term.body, r#"new x in { "str" | @y!(1) }"#);
}

#[test]
fn a_body_may_contain_non_ascii_text() {
    let term = sent("s!(lambda:Term`λx. ⟦x⟧ ${r} →`)");
    assert_eq!(term.body, "λx. ⟦x⟧ ${r} →");
    assert_eq!(hole_names(&term), ["r"]);
}

// ---- holes ----

#[test]
fn holes_are_listed_in_order_with_their_names() {
    let term = sent("s!(lambda:Term`${f} (${x}) ${f}`)");
    assert_eq!(hole_names(&term), ["f", "x", "f"]);
    assert_eq!(term.body, "${f} (${x}) ${f}");
}

#[test]
fn holes_work_in_every_form_and_inside_nested_braces() {
    assert_eq!(
        hole_names(&sent("s!(lambda:Term```a ${x} ` ${y}```)")),
        ["x", "y"]
    );
    let braced = sent("s!(lambda:Term{ a { ${x} } { { ${y} } } ${z} })");
    assert_eq!(hole_names(&braced), ["x", "y", "z"]);
    assert_eq!(braced.body, " a { ${x} } { { ${y} } } ${z} ");
}

#[test]
fn a_body_may_be_a_single_hole() {
    let term = sent("s!(lambda:Term`${r}`)");
    assert_eq!((term.body, hole_names(&term)), ("${r}", vec!["r"]));
}

#[test]
fn a_hole_keeps_its_text_exactly_as_written() {
    // the parser does not check that a hole names a variable
    assert_eq!(hole_names(&sent("s!(lambda:Term`${ r }`)")), [" r "]);
    assert_eq!(hole_names(&sent("s!(lambda:Term`${}`)")), [""]);
}

// ---- where a term may appear ----

#[test]
fn a_term_is_a_send_argument() {
    let term = sent("s!(lambda:Term`lam x. x`)");
    assert_eq!(term.body, "lam x. x");
}

#[test]
fn a_term_is_a_receive_pattern_and_a_where_clause_operand() {
    let source =
        "for(@lambda:Term`${r}` <- s where lambda:Term`${r}` == lambda:Term`lam x. x`) { Nil }";
    let parser = RholangParser::new();
    let Validated::Good(procs) = parser.parse(source) else {
        panic!("`{source}` failed to parse");
    };
    let Proc::ForComprehension { receipts, .. } = procs[0].proc else {
        panic!("expected a for-comprehension, got {:?}", procs[0].proc);
    };
    let receipt = &receipts[0];

    // the pattern: `@lambda:Term`${r}``
    let Bind::Linear { lhs, .. } = &receipt.binds[0] else {
        panic!("expected a linear bind, got {:?}", receipt.binds[0]);
    };
    let Name::Quote(quoted) = &lhs.names[0] else {
        panic!("expected a quoted pattern, got {:?}", lhs.names[0]);
    };
    let Proc::ForeignTerm(pattern) = quoted.proc else {
        panic!("expected a foreign term pattern, got {:?}", quoted.proc);
    };
    assert_eq!(hole_names(pattern), ["r"]);

    // the guard: `lambda:Term`${r}` == lambda:Term`lam x. x``
    let guard = receipt.guard.expect("a where clause");
    let Proc::BinaryExp { op, left, right } = guard.proc else {
        panic!("expected a comparison, got {:?}", guard.proc);
    };
    assert_eq!(*op, BinaryExpOp::Eq);
    let (Proc::ForeignTerm(left), Proc::ForeignTerm(right)) = (left.proc, right.proc) else {
        panic!("expected two foreign terms");
    };
    assert_eq!(left.body, "${r}");
    assert_eq!(right.body, "lam x. x");
}

#[test]
fn a_term_is_a_process_anywhere_a_process_is() {
    assert!(parses("lambda:Term`x`"));
    assert!(parses("lambda:Term`x` | Nil"));
    assert!(parses("new s in { s!(lambda:Term`x`, lambda:Term{y}) }"));
    assert!(parses("@lambda:Term`x`!(1)"));
    assert!(parses("match lambda:Term`x` { lambda:Term`${y}` => Nil }"));
    assert!(parses("[lambda:Term`x`, lambda:Term`y`]"));
}

// ---- what must not change ----

#[test]
fn uri_literals_are_unaffected() {
    assert!(parses(
        "new out(`rho:io:stdout`) in { out!(`rho:io:stdout`) }"
    ));
    assert!(parses(
        "new out(`rho:io:stdout`) in { out!(lambda:Term`x`) }"
    ));
    assert!(parses(
        "x!(`rho:io:stdout`, lambda:Term`x`, `rho:io:stderr`)"
    ));
}

#[test]
fn typed_declarations_without_spaces_are_unaffected() {
    use rholang_parser::ast::NameDecl;
    let parser = RholangParser::new();
    for source in [
        "new s:Theory in { Nil }",
        "new s:Theory in{ Nil }",
        "new s:Theory.Sub in { Nil }",
        "new a, s:Theory, out:Theory(`rho:io:stdout`) in { Nil }",
        "new s:Theory in { s!(lambda:Term`x`) }",
    ] {
        let Validated::Good(procs) = parser.parse(source) else {
            panic!("`{source}` failed to parse");
        };
        let Proc::New { decls, .. } = procs[0].proc else {
            panic!("`{source}`: expected `new`");
        };
        let typed: Vec<&NameDecl> = decls.iter().filter(|decl| decl.theory.is_some()).collect();
        assert!(!typed.is_empty(), "`{source}`: no typed declaration found");
    }
}

#[test]
fn a_head_with_spaces_is_not_a_term() {
    assert!(!parses("s!(lambda : Term`x`)"));
    assert!(!parses("s!(lambda: Term`x`)"));
    assert!(!parses("s!(lambda:Term `x`)"));
}

#[test]
fn map_literals_with_variable_keys_are_unaffected() {
    assert!(parses("x!({ k:v })"));
    assert!(parses("x!({k:v, a:b})"));
}

// ---- errors ----

#[test]
fn an_unterminated_body_is_reported_at_the_opener() {
    //          1
    // 1234567890123456
    // s!(lambda:Term`never closed)
    for (source, end_col) in [
        ("s!(lambda:Term`never closed)", 16),
        ("s!(lambda:Term```never closed``)", 18),
        ("s!(lambda:Term{never { closed })", 16),
    ] {
        let found = errors(source);
        let unterminated: Vec<_> = found
            .iter()
            .filter(|error| error.error == ParsingError::UnterminatedForeignTerm)
            .collect();
        assert_eq!(unterminated.len(), 1, "`{source}`: {found:?}");
        let span = unterminated[0].span;
        assert_eq!(
            (span.start, span.end),
            (at(1, 4), at(1, end_col)),
            "`{source}`"
        );
    }
}

#[test]
fn an_unterminated_body_on_a_later_line_is_reported_at_its_own_opener() {
    let found = errors("x!(1) |\ny!(lambda:Term`a\nb\nc");
    let error = found
        .iter()
        .find(|error| error.error == ParsingError::UnterminatedForeignTerm)
        .unwrap_or_else(|| panic!("no unterminated-term error in {found:?}"));
    assert_eq!((error.span.start, error.span.end), (at(2, 4), at(2, 16)));
}

#[test]
fn a_dollar_that_opens_no_hole_is_reported_at_the_dollar() {
    //          1
    // 123456789012345678
    // s!(lambda:Term`a $ b`)
    let found = errors("s!(lambda:Term`a $ b`)");
    let error = found
        .iter()
        .find(|error| error.error == ParsingError::Unexpected('$'))
        .unwrap_or_else(|| panic!("no error at the `$` in {found:?}"));
    assert_eq!(error.span.start, at(1, 18));
}

#[test]
fn an_unterminated_hole_is_a_parse_error() {
    assert!(!parses("s!(lambda:Term`a ${r `)"));
}

// ---- existing programs ----

/// No existing corpus program contains a foreign-language term, so none may
/// gain one. This covers the same files as the golden test, whose snapshots
/// compare each file's whole tree against its recorded form.
#[rstest]
fn no_existing_corpus_file_gains_a_foreign_term(
    #[base_dir = "tests/corpus/"]
    #[files("*.rho")]
    path: PathBuf,
) {
    let source = fs::read_to_string(&path).expect("readable corpus file");
    let shown = format!("{:?}", RholangParser::new().parse(&source));
    assert!(
        !shown.contains("ForeignTerm"),
        "{} parsed with a foreign-language term",
        path.display()
    );
}
