use std::{collections::HashSet, ops::Range, sync::OnceLock};

use nonempty_collections::NEVec;

use crate::{SourcePos, SourceSpan, ast::AnnProc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsingError {
    SyntaxError {
        sexp: String,
    },
    MissingToken(&'static str),
    Unexpected(char),
    UnexpectedVar,
    UnexpectedQuote,
    UnexpectedMatchAfter {
        rule: &'static str,
        offender: &'static str,
    },
    NumberOutOfRange,
    DuplicateNameDecl {
        first: SourcePos,
        second: SourcePos,
    },
    MalformedLetDecl {
        lhs_arity: usize,
        rhs_arity: usize,
    },
    /// Agent block declared more than one constructor, more than one
    /// public default, or more than one private default.
    DuplicateAgentDecl {
        what: &'static str,
        first: SourcePos,
        second: SourcePos,
    },
    /// Agent block is missing a required declaration. Per the agent FIP:
    ///   - Every agent must declare a constructor.
    ///   - Every agent must declare a default.
    ///   - If any `private method` is declared, a `private default` is required.
    MissingAgentDecl {
        what: &'static str,
    },
    /// A foreign-language term's body runs to the end of the input without
    /// its closer. The error's span is the term's head and opener
    /// (`lambda:Term` plus the delimiter), where the term began.
    UnterminatedForeignTerm,
}

impl ParsingError {
    fn from_error_node(node: &tree_sitter::Node, code: &[u8]) -> Self {
        if let Some(child) = node.named_child(0)
            && child.is_error()
        {
            let text = get_text(&child, code);
            let mut chars = text.chars();
            if let Some(unexpected) = chars.next() {
                // it's a single char
                if chars.next().is_none() {
                    return ParsingError::Unexpected(unexpected);
                }
            }
        }
        ParsingError::SyntaxError {
            sexp: node.to_sexp(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnParsingError {
    pub error: ParsingError,
    pub span: SourceSpan,
    pub byte_range: Range<usize>,
}

impl AnnParsingError {
    pub fn new(error: ParsingError, node: &tree_sitter::Node) -> Self {
        AnnParsingError {
            error,
            span: node.range().into(),
            byte_range: node.byte_range(),
        }
    }

    pub(super) fn from_error(node: &tree_sitter::Node, code: &[u8]) -> Self {
        let error = ParsingError::from_error_node(node, code);
        AnnParsingError::new(error, node)
    }

    pub(super) fn from_missing(node: &tree_sitter::Node) -> Self {
        let kind = node.kind();
        AnnParsingError {
            error: ParsingError::MissingToken(kind),
            span: node.range().into(),
            byte_range: node.byte_range(),
        }
    }

    pub(super) fn from_unexpected_match(matched: tree_sitter::Node, after: &'static str) -> Self {
        fn sole_named_child_or<'a>(node: tree_sitter::Node<'a>) -> tree_sitter::Node<'a> {
            if node.named_child_count() == 1 {
                node.named_child(0).unwrap_or(node)
            } else {
                node
            }
        }

        // if matched has a single named child, then we get more precise reporting by descending
        // into it
        let offender = sole_named_child_or(matched);
        AnnParsingError::new(
            ParsingError::UnexpectedMatchAfter {
                rule: after,
                offender: offender.kind(),
            },
            &offender,
        )
    }
}

fn get_text<'a>(of: &tree_sitter::Node, code: &'a [u8]) -> &'a str {
    unsafe {
        // SAFETY: source code is expected to contain valid utf8 and our grammar does not allow to
        // chop any single character. So, byte ranges of all nodes must start and end on valid UTF-8
        // slice
        str::from_utf8_unchecked(&code[of.byte_range()])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsingFailure<'a> {
    pub partial_tree: Option<AnnProc<'a>>,
    pub errors: NEVec<AnnParsingError>,
}

static QUERY: OnceLock<tree_sitter::Query> = OnceLock::new();

// constants for captures
const ERROR_VAR: u32 = 0;
const MISSING_NODE: u32 = 1;
const ERROR_PAR: u32 = 2;
const AFTER_PAR: u32 = 3;
const ERROR_QUOTE: u32 = 4;

pub(super) fn query_errors(of: &tree_sitter::Node, source: &str, into: &mut Vec<AnnParsingError>) {
    use tree_sitter::StreamingIterator;

    let query = QUERY.get_or_init(|| {
        let rholang_language = rholang_tree_sitter::LANGUAGE.into();
        tree_sitter::Query::new(
            &rholang_language,
            "(ERROR . (var) @error-var)
            (MISSING) @missing-node 
            ((ERROR (par (_) (_)) ) @error-par . (_) @after-par)
            (ERROR . (quote)) @error-quote
            (ERROR) @fallback",
        )
        .expect("failed to compile error query")
    });

    let mut cursor = tree_sitter::QueryCursor::new();
    let source_bytes = source.as_bytes();

    // Record parent ranges of specific errors like @error-var
    let mut claimed_error_ranges: HashSet<Range<usize>> = HashSet::new();

    // Temporarily hold general error nodes
    let mut general_errors: Vec<tree_sitter::Node> = Vec::new();

    let mut matches = cursor.matches(query, *of, source_bytes);
    while let Some(m) = matches.next() {
        for capture in m.captures {
            let node = capture.node;

            match capture.index {
                ERROR_VAR => {
                    if let Some(parent) = node.parent() {
                        claimed_error_ranges.insert(parent.byte_range());
                    }
                    into.push(AnnParsingError::new(ParsingError::UnexpectedVar, &node));
                }
                MISSING_NODE => {
                    into.push(AnnParsingError::from_missing(&node));
                }
                ERROR_PAR => {
                    claimed_error_ranges.insert(node.byte_range());
                }
                AFTER_PAR => {
                    into.push(AnnParsingError::from_unexpected_match(node, "par"));
                }
                ERROR_QUOTE => {
                    claimed_error_ranges.insert(node.byte_range());
                    into.push(AnnParsingError::new(ParsingError::UnexpectedQuote, &node));
                }
                _ => {
                    if node.parent().is_some_and(|p| p.is_error()) {
                        continue; // skip UNEXPECTED, we process it somewhere else
                    }
                    general_errors.push(node);
                }
            }
        }
    }

    // Emit only general errors not already claimed by more specific ones
    for node in general_errors {
        let range = node.byte_range();
        if let Some(error) = foreign_term_error(&node, source_bytes) {
            into.push(error);
            continue;
        }
        if claimed_error_ranges.contains(&range) {
            continue; // already handled by more specific pattern
        }

        into.push(AnnParsingError::from_error(&node, source_bytes));
    }
}

/// A syntax error inside the raw body of a foreign-language term.
///
/// The body is guest text, so the generic report (the s-expression of the
/// whole failed region) says little. If the error node holds a term opener
/// that never met its closer, point at something useful instead: the
/// character that cannot appear in a body (a `$` that opens no hole), or,
/// when the body simply ran out, the opener itself.
fn foreign_term_error(error_node: &tree_sitter::Node, code: &[u8]) -> Option<AnnParsingError> {
    let mut cursor = error_node.walk();
    let mut opener = None;
    for child in error_node.children(&mut cursor) {
        match child.kind() {
            "flt_open_backtick" | "flt_open_fence" | "flt_open_brace" => opener = Some(child),
            "flt_close" => opener = None,
            _ if child.is_error() && opener.is_some() => {
                let mut chars = get_text(&child, code).chars();
                let unexpected = chars.next()?;
                return Some(AnnParsingError::new(
                    ParsingError::Unexpected(unexpected),
                    &child,
                ));
            }
            _ => {}
        }
    }
    opener.map(|open| AnnParsingError::new(ParsingError::UnterminatedForeignTerm, &open))
}
