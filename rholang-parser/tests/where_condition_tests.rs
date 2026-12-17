//! Conditions in where clauses (O-5): the six examples of Session D's brief
//! parse to the trees it gives, every node with its span and every piece of
//! template text as written.

use rholang_parser::ast::Proc;
use rholang_parser::cond::{
    Cond, CondError, CondKind, Grouping, Matches, Piece, PieceKind, Template, where_condition,
    where_condition_grouped,
};
use rholang_parser::{RholangParser, SourcePos, SourceSpan};
use validated::Validated;

/// The condition of `for(@x <- c where <guard>) { Nil }`. The guard starts
/// at line 1, column 1 of `guard` as far as the returned spans go: the
/// prefix is taken off.
const PREFIX: &str = "new c in { for(@x <- c where ";

fn read(guard: &str) -> Result<Matches, CondError> {
    read_grouped(guard, None)
}

fn read_grouped(guard: &str, grouping: Option<Grouping>) -> Result<Matches, CondError> {
    let source = format!("{PREFIX}{guard}) {{ Nil }} }}");
    let parser = RholangParser::new();
    let procs = match parser.parse(&source) {
        Validated::Good(procs) => procs,
        Validated::Fail(errors) => panic!("`{guard}` does not parse: {errors:?}"),
    };
    let Proc::New { proc: body, .. } = procs[0].proc else {
        panic!("not a new")
    };
    let Proc::ForComprehension { receipts, .. } = body.proc else {
        panic!("not a receive")
    };
    let guard = receipts[0].guard.expect("a guard");
    match grouping {
        None => where_condition(&parser, &guard),
        Some(grouping) => where_condition_grouped(&parser, &guard, grouping),
    }
}

fn tree(guard: &str) -> Matches {
    read(guard).unwrap_or_else(|error| panic!("`{guard}` is not a condition: {error}"))
}

// ---- a compact rendering of the brief's tree, for the expected values ----

fn show_matches(matches: &Matches) -> String {
    format!(
        "Matches {{ subject: {}, condition: {} }}",
        matches.subject,
        show(&matches.condition)
    )
}

fn show(cond: &Cond) -> String {
    match &cond.kind {
        CondKind::True => "True".to_string(),
        CondKind::Not(inner) => format!("Not({})", show(inner)),
        CondKind::And(left, right) => format!("And({}, {})", show(left), show(right)),
        CondKind::Or(left, right) => format!("Or({}, {})", show(left), show(right)),
        CondKind::Implies(left, right) => format!("Implies({}, {})", show(left), show(right)),
        CondKind::Template(template) => show_template(template),
        CondKind::Modality {
            context,
            threshold,
            body,
        } => format!(
            "Modality {{ context: {}, threshold: {}, body: {} }}",
            context.as_ref().map_or("None".to_string(), show_template),
            threshold
                .as_ref()
                .map_or("None".to_string(), |threshold| format!(
                    "{:?}",
                    threshold.text
                )),
            show(body)
        ),
    }
}

fn show_template(template: &Template) -> String {
    format!(
        "Template {{ {}:{} [{}] }}",
        template.theory,
        template.sort,
        template
            .pieces
            .iter()
            .map(show_piece)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn show_piece(piece: &Piece) -> String {
    match &piece.kind {
        PieceKind::Text(text) => format!("Text({text:?})"),
        PieceKind::Local { name, sort } => format!("Local {{ {name}: {sort} }}"),
        PieceKind::Value { name } => format!("Value {{ {name} }}"),
        PieceKind::Wildcard { condition: None } => "Wildcard".to_string(),
        PieceKind::Wildcard {
            condition: Some(condition),
        } => format!("Wildcard {{ {} }}", show(condition)),
        PieceKind::ContextHole => "ContextHole".to_string(),
    }
}

/// The text a span covers, on the single line `guard`.
fn text_at(guard: &str, span: SourceSpan) -> &str {
    assert_eq!((span.start.line, span.end.line), (1, 1), "a one-line guard");
    let offset = PREFIX.len();
    &guard[span.start.col - 1 - offset..span.end.col - 1 - offset]
}

/// Every node of the tree, with the source text its span covers.
fn spans<'g>(guard: &'g str, matches: &Matches) -> Vec<(&'static str, &'g str)> {
    fn cond<'g>(guard: &'g str, c: &Cond, out: &mut Vec<(&'static str, &'g str)>) {
        let name = match &c.kind {
            CondKind::True => "True",
            CondKind::Not(_) => "Not",
            CondKind::And(..) => "And",
            CondKind::Or(..) => "Or",
            CondKind::Implies(..) => "Implies",
            CondKind::Template(_) => "Template",
            CondKind::Modality { .. } => "Modality",
        };
        out.push((name, text_at(guard, c.span)));
        match &c.kind {
            CondKind::True => {}
            CondKind::Not(inner) => cond(guard, inner, out),
            CondKind::And(left, right)
            | CondKind::Or(left, right)
            | CondKind::Implies(left, right) => {
                cond(guard, left, out);
                cond(guard, right, out);
            }
            CondKind::Template(t) => pieces(guard, t, out),
            CondKind::Modality {
                context,
                threshold,
                body,
            } => {
                if let Some(context) = context {
                    out.push(("Context", text_at(guard, context.span)));
                    pieces(guard, context, out);
                }
                if let Some(threshold) = threshold {
                    out.push(("Threshold", text_at(guard, threshold.span)));
                }
                cond(guard, body, out);
            }
        }
    }
    fn pieces<'g>(guard: &'g str, t: &Template, out: &mut Vec<(&'static str, &'g str)>) {
        for piece in &t.pieces {
            let name = match &piece.kind {
                PieceKind::Text(_) => "Text",
                PieceKind::Local { .. } => "Local",
                PieceKind::Value { .. } => "Value",
                PieceKind::Wildcard { .. } => "Wildcard",
                PieceKind::ContextHole => "ContextHole",
            };
            out.push((name, text_at(guard, piece.span)));
            if let PieceKind::Wildcard {
                condition: Some(condition),
            } = &piece.kind
            {
                cond(guard, condition, out);
            }
        }
    }
    let mut out = vec![
        ("Matches", text_at(guard, matches.span)),
        ("Subject", text_at(guard, matches.subject_span)),
    ];
    cond(guard, &matches.condition, &mut out);
    out
}

// ---- the six examples ----

#[test]
fn example_1_a_pattern() {
    let guard = "c matches R:Computation`nEval(${q:Pattern}*,${_})`";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: c, condition: Template { R:Computation \
         [Text(\"nEval(\"), Local { q: Pattern }, Text(\"*,\"), Wildcard, Text(\")\")] } }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "c"),
            ("Template", "R:Computation`nEval(${q:Pattern}*,${_})`"),
            ("Text", "nEval("),
            ("Local", "${q:Pattern}"),
            ("Text", "*,"),
            ("Wildcard", "${_}"),
            ("Text", ")"),
        ]
    );
}

#[test]
fn example_2_enabled() {
    let guard = "p matches <|R:Computation`nEval(${[]},nNil)`|> true";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: p, condition: Modality { context: Template { R:Computation \
         [Text(\"nEval(\"), ContextHole, Text(\",nNil)\")] }, threshold: None, body: True } }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "p"),
            ("Modality", "<|R:Computation`nEval(${[]},nNil)`|> true"),
            ("Context", "R:Computation`nEval(${[]},nNil)`"),
            ("Text", "nEval("),
            ("ContextHole", "${[]}"),
            ("Text", ",nNil)"),
            ("True", "true"),
        ]
    );
}

#[test]
fn example_3_modal_with_a_bound_value_in_the_context() {
    let guard = "p matches <|R:Computation`nEval(${[]},${k})`|> R:Computation`nReturn(yes,${k})`";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: p, condition: Modality { context: Template { R:Computation \
         [Text(\"nEval(\"), ContextHole, Text(\",\"), Value { k }, Text(\")\")] }, \
         threshold: None, body: Template { R:Computation \
         [Text(\"nReturn(yes,\"), Value { k }, Text(\")\")] } } }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "p"),
            (
                "Modality",
                "<|R:Computation`nEval(${[]},${k})`|> R:Computation`nReturn(yes,${k})`"
            ),
            ("Context", "R:Computation`nEval(${[]},${k})`"),
            ("Text", "nEval("),
            ("ContextHole", "${[]}"),
            ("Text", ","),
            ("Value", "${k}"),
            ("Text", ")"),
            ("Template", "R:Computation`nReturn(yes,${k})`"),
            ("Text", "nReturn(yes,"),
            ("Value", "${k}"),
            ("Text", ")"),
        ]
    );
}

#[test]
fn example_4_own_step_under_connectives() {
    // as the brief now writes it: the connectives inside parentheses
    let guard = "c matches (<||> R:Computation`nullableCore(nReturn(${b:Bool},nNil))` \
                 and not R:Computation`nDone(${_})`)";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: c, condition: And(Modality { context: None, threshold: None, \
         body: Template { R:Computation [Text(\"nullableCore(nReturn(\"), Local { b: Bool }, \
         Text(\",nNil))\")] } }, Not(Template { R:Computation \
         [Text(\"nDone(\"), Wildcard, Text(\")\")] })) }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "c"),
            (
                "And",
                "<||> R:Computation`nullableCore(nReturn(${b:Bool},nNil))` \
                 and not R:Computation`nDone(${_})`"
            ),
            (
                "Modality",
                "<||> R:Computation`nullableCore(nReturn(${b:Bool},nNil))`"
            ),
            (
                "Template",
                "R:Computation`nullableCore(nReturn(${b:Bool},nNil))`"
            ),
            ("Text", "nullableCore(nReturn("),
            ("Local", "${b:Bool}"),
            ("Text", ",nNil))"),
            ("Not", "not R:Computation`nDone(${_})`"),
            ("Template", "R:Computation`nDone(${_})`"),
            ("Text", "nDone("),
            ("Wildcard", "${_}"),
            ("Text", ")"),
        ]
    );
}

#[test]
fn example_5_a_structural_condition() {
    let guard = "p matches R:Pattern`${_ : <||> true}|${_}`";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: p, condition: Template { R:Pattern [Wildcard { Modality { \
         context: None, threshold: None, body: True } }, Text(\"|\"), Wildcard] } }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "p"),
            ("Template", "R:Pattern`${_ : <||> true}|${_}`"),
            ("Wildcard", "${_ : <||> true}"),
            ("Modality", "<||> true"),
            ("True", "true"),
            ("Text", "|"),
            ("Wildcard", "${_}"),
        ]
    );
}

#[test]
fn example_6_a_threshold() {
    let guard = "p matches <|R:Computation`nEval(${[]},nNil)`; 1/2|> true";
    let matches = tree(guard);
    assert_eq!(
        show_matches(&matches),
        "Matches { subject: p, condition: Modality { context: Template { R:Computation \
         [Text(\"nEval(\"), ContextHole, Text(\",nNil)\")] }, threshold: \"1/2\", body: True } }"
    );
    assert_eq!(
        spans(guard, &matches),
        [
            ("Matches", guard),
            ("Subject", "p"),
            ("Modality", "<|R:Computation`nEval(${[]},nNil)`; 1/2|> true"),
            ("Context", "R:Computation`nEval(${[]},nNil)`"),
            ("Text", "nEval("),
            ("ContextHole", "${[]}"),
            ("Text", ",nNil)"),
            ("Threshold", "1/2"),
            ("True", "true"),
        ]
    );
}

// ---- the rest of the grammar ----

fn shown(guard: &str) -> String {
    show(&tree(guard).condition)
}

/// With the reading in force (`Grouping::AsWritten`) a condition with
/// connectives stands in parentheses after `matches`. Without them the guard
/// is Rholang's `(x matches a) and b`, which is not a condition, and says so.
#[test]
fn a_condition_with_connectives_is_written_with_parentheses() {
    assert_eq!(rholang_parser::cond::GROUPING, Grouping::AsWritten);
    for guard in [
        "x matches T:S`a` and T:S`b`",
        "x matches T:S`a` or true",
        "x matches T:S`a` implies T:S`b`",
        "x matches <||> T:S`a` and not T:S`b`",
    ] {
        let error = read(guard).expect_err(guard);
        assert!(
            error.problem.contains("with parentheses"),
            "{guard}: {}",
            error.problem
        );
        assert_eq!(text_at(guard, error.span), guard);
        // the other reading takes the connectives in
        assert!(
            read_grouped(guard, Some(Grouping::Regrouped)).is_ok(),
            "{guard}"
        );
    }
    // no connective outside: both readings give the same tree
    for guard in [
        "x matches T:S`a`",
        "x matches not T:S`a`",
        "x matches <||> T:S`a`",
        "x matches (T:S`a` and T:S`b` implies true)",
    ] {
        assert_eq!(
            read_grouped(guard, Some(Grouping::AsWritten)),
            read_grouped(guard, Some(Grouping::Regrouped)),
            "{guard}"
        );
    }
}

/// Inside the parentheses the connectives have the brief's precedence and
/// association. The same holds, without parentheses, under
/// `Grouping::Regrouped`.
#[test]
fn connectives_take_the_precedence_and_association_of_the_brief() {
    let a = "T:S`a`";
    let t = |name: &str| format!("Template {{ T:S [Text({name:?})] }}");
    let (ta, tb, tc) = (t("a"), t("b"), t("c"));
    for (guard, expected) in [
        // implies is lowest and associates to the right
        (
            "x matches T:S`a` implies T:S`b` implies T:S`c`".to_string(),
            format!("Implies({ta}, Implies({tb}, {tc}))"),
        ),
        (
            "x matches T:S`a` or T:S`b` implies T:S`c`".to_string(),
            format!("Implies(Or({ta}, {tb}), {tc})"),
        ),
        (
            "x matches T:S`a` implies T:S`b` or T:S`c`".to_string(),
            format!("Implies({ta}, Or({tb}, {tc}))"),
        ),
        // and binds tighter than or
        (
            "x matches T:S`a` or T:S`b` and T:S`c`".to_string(),
            format!("Or({ta}, And({tb}, {tc}))"),
        ),
        (
            "x matches T:S`a` and T:S`b` or T:S`c`".to_string(),
            format!("Or(And({ta}, {tb}), {tc})"),
        ),
        // not and a modality bind tighter than and
        (
            "x matches not T:S`a` and T:S`b`".to_string(),
            format!("And(Not({ta}), {tb})"),
        ),
        (
            "x matches <||> T:S`a` and T:S`b`".to_string(),
            format!("And(Modality {{ context: None, threshold: None, body: {ta} }}, {tb})"),
        ),
        (
            "x matches not <||> not T:S`a`".to_string(),
            format!("Not(Modality {{ context: None, threshold: None, body: Not({ta}) }})"),
        ),
        // parentheses
        (
            "x matches (T:S`a` or T:S`b`) and T:S`c`".to_string(),
            format!("And(Or({ta}, {tb}), {tc})"),
        ),
        (
            "x matches <||> (T:S`a` and T:S`b`)".to_string(),
            format!("Modality {{ context: None, threshold: None, body: And({ta}, {tb}) }}"),
        ),
        ("x matches true".to_string(), "True".to_string()),
        (format!("x matches {a}"), ta.clone()),
    ] {
        let rest = guard.strip_prefix("x matches ").unwrap();
        assert_eq!(shown(&format!("x matches ({rest})")), expected, "{guard}");
        let regrouped = read_grouped(&guard, Some(Grouping::Regrouped)).unwrap();
        assert_eq!(show(&regrouped.condition), expected, "{guard}, regrouped");
    }
}

#[test]
fn template_text_is_kept_exactly_as_written() {
    // white space, the theory's own `|`, `|>` and `<|`, braces, and a `$`
    // that opens no hole cannot be written; everything else is text
    let guard = "x matches <|R:P`  a |> b <| ${[]}  |c`|> R:P` (x|y)*\t{z} ${v} `";
    let matches = tree(guard);
    assert_eq!(
        show(&matches.condition),
        "Modality { context: Template { R:P [Text(\"  a |> b <| \"), ContextHole, \
         Text(\"  |c\")] }, threshold: None, body: Template { R:P \
         [Text(\" (x|y)*\\t{z} \"), Value { v }, Text(\" \")] } }"
    );
    // a dotted sort, and the three openers
    assert_eq!(
        shown("x matches Th:A.B`t`"),
        "Template { Th:A.B [Text(\"t\")] }"
    );
    assert_eq!(
        shown("x matches Th:A```a ` b```"),
        "Template { Th:A [Text(\"a ` b\")] }"
    );
    assert_eq!(
        shown("x matches Th:A{ f { g } ${_} }"),
        "Template { Th:A [Text(\" f { g } \"), Wildcard, Text(\" \")] }"
    );
}

#[test]
fn a_condition_hole_may_hold_any_condition() {
    assert_eq!(
        shown("x matches R:P`f(${_ : R:Q`g(${y:S})` and not <|R:C`h(${[]})`|> true}, ${_:true})`"),
        "Template { R:P [Text(\"f(\"), Wildcard { And(Template { R:Q [Text(\"g(\"), \
         Local { y: S }, Text(\")\")] }, Not(Modality { context: Template { R:C \
         [Text(\"h(\"), ContextHole, Text(\")\")] }, threshold: None, body: True })) }, \
         Text(\", \"), Wildcard { True }, Text(\")\")] }"
    );
    // nested twice, with spans checked on the innermost
    let guard = "x matches R:P`a ${_ : R:Q`b ${_ : <||> true} c`} d`";
    let matches = tree(guard);
    let all = spans(guard, &matches);
    assert!(
        all.contains(&("Wildcard", "${_ : R:Q`b ${_ : <||> true} c`}")),
        "{all:?}"
    );
    assert!(
        all.contains(&("Template", "R:Q`b ${_ : <||> true} c`")),
        "{all:?}"
    );
    assert!(all.contains(&("Wildcard", "${_ : <||> true}")), "{all:?}");
    assert!(all.contains(&("Modality", "<||> true")), "{all:?}");
}

#[test]
fn spans_follow_a_guard_laid_out_over_several_lines() {
    let source = "new c in {\n  for(@x <- c where\n      p matches\n        <|R:C`f(\n            ${[]})`;\n          3/4|>\n        R:C`g(${_ :\n              true})`\n  ) { Nil }\n}";
    let parser = RholangParser::new();
    let Validated::Good(procs) = parser.parse(source) else {
        panic!("does not parse")
    };
    let Proc::New { proc: body, .. } = procs[0].proc else {
        panic!()
    };
    let Proc::ForComprehension { receipts, .. } = body.proc else {
        panic!()
    };
    let matches = where_condition(&parser, &receipts[0].guard.unwrap()).unwrap();
    let at = |line, col| SourcePos { line, col };
    assert_eq!(matches.subject_span.start, at(3, 7));
    let CondKind::Modality {
        context: Some(context),
        threshold: Some(threshold),
        body,
    } = &matches.condition.kind
    else {
        panic!("not a modality with a threshold")
    };
    assert_eq!(matches.condition.span.start, at(4, 9));
    assert_eq!(context.span.start, at(4, 11));
    // the context hole is on the next line of the context's own text
    assert_eq!(context.pieces[1].kind, PieceKind::ContextHole);
    assert_eq!(context.pieces[1].span.start, at(5, 13));
    assert_eq!(context.pieces[1].span.end, at(5, 18));
    assert_eq!(threshold.text, "3/4");
    assert_eq!(threshold.span.start, at(6, 11));
    assert_eq!(body.span.start, at(7, 9));
    let CondKind::Template(template) = &body.kind else {
        panic!()
    };
    let PieceKind::Wildcard {
        condition: Some(inner),
    } = &template.pieces[1].kind
    else {
        panic!("not a condition hole")
    };
    assert_eq!(template.pieces[1].span.start, at(7, 15));
    // `true` sits on the line after the hole opens
    assert_eq!(inner.span.start, at(8, 15));
    assert_eq!(inner.span.end, at(8, 19));
}

// ---- what is not a condition, each with its span ----

#[test]
fn what_is_not_a_condition_is_refused_with_its_span() {
    for (guard, problem, at) in [
        ("x > 1", "`x matches cond`", "x > 1"),
        ("x matches 1", "not a condition", "1"),
        ("x matches false", "not a condition", "false"),
        ("x matches (T:S`a` and y > 1)", "not a condition", "y > 1"),
        (
            "x matches T:S`a` and y > 1",
            "with parentheses",
            "x matches T:S`a` and y > 1",
        ),
        ("x matches [T:S`a`]", "not a condition", "[T:S`a`]"),
        ("*x matches T:S`a`", "a variable the receive binds", "*x"),
        ("x matches T:S`a ${[]}`", "only in the context", "${[]}"),
        ("x matches <|T:S`a`|> true", "exactly one `${[]}`", "T:S`a`"),
        (
            "x matches <|T:S`${[]} ${[]}`|> true",
            "exactly one `${[]}`",
            "T:S`${[]} ${[]}`",
        ),
        ("x matches <|T:S`${[]} ${_}`|> true", "no wildcard", "${_}"),
        ("x matches <|f(1)|> true", "is a template", "f(1)"),
        ("x matches <|T:S`${[]}`;|> true", "threshold is missing", ""),
        ("x matches T:S`a ${f x}`", "a hole is", "${f x}"),
        ("x matches T:S`a ${1:S}`", "a hole is", "${1:S}"),
        (
            "x matches T:S`a ${_ : 1 +}`",
            "does not parse",
            "${_ : 1 +}",
        ),
        ("x matches T:S`a ${_ : 7}`", "not a condition", "7"),
    ] {
        let error = read(guard).expect_err(guard);
        assert!(
            error.problem.contains(problem),
            "{guard}: {}",
            error.problem
        );
        assert_eq!(text_at(guard, error.span), at, "{guard}: {}", error.problem);
    }
}

// ---- `<|` and `|>` against the operators that were there before ----

#[test]
fn the_comparison_operators_and_arrows_parse_as_before() {
    let parser = RholangParser::new();
    for source in [
        "new c in { for(@x <- c where x < 1) { Nil } }",
        "new c in { for(@x <- c where x <= 1 and 2 > x or x >= 0) { Nil } }",
        "new c in { for(@x <<- c) { Nil } | for(@y <= c) { Nil } | c!(1) | c!!(2) }",
        "new a, b in { a!(1) | b!(2) | for(_ <- a & _ <- b) { Nil } }",
        "new c in { c!(1 < 2, 3 > 4, [1] ++ [2], 1 | 2) }",
        "new c in { for(@x <- c where x<1 and x>0) { Nil } }",
        "new c in { for(@x <- c where (x)<(1)) { Nil } | Nil|Nil }",
        "new c in { for(@{x /\\ Int} <- c where x matches {y /\\ Int}) { Nil } }",
    ] {
        assert!(
            matches!(parser.parse(source), Validated::Good(_)),
            "`{source}`"
        );
    }
    // `<|` after an operand is not less-than followed by something: it was
    // a syntax error before and still is
    for source in [
        "new c in { c!(1 <| 2) }",
        "new c in { c!(1 |> 2) }",
        "new c in { for(@x <- c where x <|T:S`${[]}`|> true) { Nil } }",
    ] {
        assert!(
            matches!(parser.parse(source), Validated::Fail(_)),
            "`{source}`"
        );
    }
}

#[test]
fn implies_is_a_word_of_the_language_now() {
    let parser = RholangParser::new();
    // as a connective between any two processes, like `and` and `or`
    assert!(matches!(
        parser.parse("new c in { c!(true implies false) }"),
        Validated::Good(_)
    ));
    // and so no longer a name
    assert!(matches!(
        parser.parse("new implies in { Nil }"),
        Validated::Fail(_)
    ));
}
