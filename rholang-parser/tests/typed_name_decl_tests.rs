//! Typed channel declarations: `new s : SystemF in { P }`.
//!
//! Syntax only. The parser records the theory reference on the declaration;
//! nothing here checks it.

use std::{fs, path::PathBuf};

use rholang_parser::{
    RholangParser,
    ast::{NameDecl, Proc},
};
use rstest::rstest;
use validated::Validated;

/// `(name, theory path, uri)` for each declaration of the outermost `new`.
fn decls(source: &str) -> Vec<(String, Option<String>, Option<String>)> {
    let parser = RholangParser::new();
    let procs = match parser.parse(source) {
        Validated::Good(procs) => procs,
        Validated::Fail(failures) => panic!("`{source}` failed to parse: {failures:?}"),
    };
    assert_eq!(procs.len(), 1, "one top-level process expected");
    match procs[0].proc {
        Proc::New { decls, .. } => decls
            .iter()
            .map(|decl: &NameDecl| {
                (
                    decl.id.name.to_owned(),
                    decl.theory.map(|theory| theory.path.to_owned()),
                    decl.uri.as_deref().map(str::to_owned),
                )
            })
            .collect(),
        other => panic!("expected `new`, got {other:?}"),
    }
}

fn row(
    name: &str,
    theory: Option<&str>,
    uri: Option<&str>,
) -> (String, Option<String>, Option<String>) {
    (
        name.to_owned(),
        theory.map(str::to_owned),
        uri.map(str::to_owned),
    )
}

fn parses(source: &str) -> bool {
    matches!(RholangParser::new().parse(source), Validated::Good(_))
}

#[test]
fn a_typed_declaration_records_its_theory() {
    assert_eq!(
        decls("new s : SystemF in { Nil }"),
        vec![row("s", Some("SystemF"), None)]
    );
}

#[test]
fn an_untyped_declaration_has_no_theory() {
    assert_eq!(decls("new s in { Nil }"), vec![row("s", None, None)]);
}

#[test]
fn typed_untyped_and_uri_declarations_mix_in_one_list() {
    assert_eq!(
        decls("new a, s : SystemF, out(`rho:io:stdout`) in { Nil }"),
        vec![
            row("a", None, None),
            row("s", Some("SystemF"), None),
            row("out", None, Some("rho:io:stdout")),
        ]
    );
}

#[test]
fn the_theory_comes_between_the_name_and_the_uri() {
    assert_eq!(
        decls("new out : SystemF(`rho:io:stdout`) in { Nil }"),
        vec![row("out", Some("SystemF"), Some("rho:io:stdout"))]
    );
}

#[test]
fn a_theory_reference_may_be_a_dotted_path() {
    let parsed = decls("new s : SystemF.Term, t : A.B.C in { Nil }");
    assert_eq!(
        parsed,
        vec![
            row("s", Some("SystemF.Term"), None),
            row("t", Some("A.B.C"), None)
        ]
    );
}

#[test]
fn a_dotted_path_exposes_its_segments_and_span() {
    let parser = RholangParser::new();
    let Validated::Good(procs) = parser.parse("new s : SystemF.Term in { Nil }") else {
        panic!("parse failed");
    };
    let Proc::New { decls, .. } = procs[0].proc else {
        panic!("expected `new`");
    };
    let theory = decls[0].theory.expect("a theory");
    assert_eq!(theory.segments().collect::<Vec<_>>(), ["SystemF", "Term"]);
    // 1-based columns: `SystemF.Term` occupies columns 9..=20, end exclusive.
    assert_eq!((theory.span.start.line, theory.span.start.col), (1, 9));
    assert_eq!((theory.span.end.line, theory.span.end.col), (1, 21));
}

#[test]
fn spaces_around_the_colon_are_optional() {
    let expected = vec![row("s", Some("SystemF"), None)];
    assert_eq!(decls("new s:SystemF in { Nil }"), expected);
    assert_eq!(decls("new s :SystemF in { Nil }"), expected);
    assert_eq!(decls("new s: SystemF in { Nil }"), expected);
}

#[test]
fn a_dotted_path_does_not_allow_spaces() {
    assert!(!parses("new s : SystemF . Term in { Nil }"));
    assert!(!parses("new s : SystemF. Term in { Nil }"));
}

#[test]
fn a_colon_needs_a_theory_after_it() {
    assert!(!parses("new s : in { Nil }"));
}

/// Before this tranche a stray token inside the declaration list made the
/// parser panic instead of reporting a syntax error (the same tree arises
/// with the old grammar). It must be an ordinary parse failure.
#[test]
fn a_stray_token_in_the_declaration_list_is_a_parse_error_not_a_panic() {
    assert!(!parses("new s : , t in { Nil }"));
    assert!(!parses("new s ; t in { Nil }"));
}

#[test]
fn a_typed_channel_is_used_like_any_other() {
    assert!(parses(
        "new s : SystemF in { s!(1) | for (@x <- s) { Nil } }"
    ));
}

#[test]
fn typed_declarations_do_not_affect_duplicate_detection() {
    assert!(!parses("new s : SystemF, s : SystemF in { Nil }"));
    assert!(!parses("new s : SystemF, s in { Nil }"));
}

#[test]
fn untyped_declarations_print_as_they_did_before() {
    let parser = RholangParser::new();
    let Validated::Good(procs) = parser.parse("new s in { Nil }") else {
        panic!("parse failed");
    };
    let Proc::New { decls, .. } = procs[0].proc else {
        panic!("expected `new`");
    };
    let shown = format!("{:?}", decls[0]);
    assert!(
        !shown.contains("theory"),
        "untyped debug form changed: {shown}"
    );
}

/// No existing corpus program contains a typed declaration, so none of them
/// may gain one. This covers the same files as the golden test. Together with the golden snapshots (which compare each
/// corpus file's whole tree against its recorded form) this shows the new
/// rule does not fire on existing programs.
#[rstest]
fn no_existing_corpus_file_gains_a_theory(
    #[base_dir = "tests/corpus/"]
    #[files("*.rho")]
    path: PathBuf,
) {
    let source = fs::read_to_string(&path).expect("readable corpus file");
    let shown = format!("{:?}", RholangParser::new().parse(&source));
    assert!(
        !shown.contains("TheoryRef"),
        "{} parsed with a theory reference",
        path.display()
    );
}
