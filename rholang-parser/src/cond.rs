//! Conditions in where clauses (O-5): the tree the lowering takes.
//!
//! A guard `x matches cond` is parsed by the grammar as ordinary Rholang:
//! `matches`, `and`, `or`, `not`, `implies`, `true`, a modality, a template.
//! [`where_condition`] reads that as the condition grammar of Session D's
//! brief (`docs/f1r3lang-ca/design/O-5-where-surface.md` on the node's
//! `f1r3lang-ca/O-5`) and returns its tree: every node with its span, every
//! piece of template text exactly as written. Nothing of a template's text
//! is parsed here except its holes.
//!
//! A condition is the right operand of `matches`; one with connectives is
//! written with parentheses ([`Grouping`]).
//!
//! Three things the grammar leaves as text are opened here, each with the
//! parser itself: the template between `<|` and `|>`, a threshold after its
//! `;`, and the condition in a hole `${_ : cond}`.

use crate::ast::{AnnProc, BinaryExpOp, ForeignTerm, Proc, UnaryExpOp, Var};
use crate::{RholangParser, SourcePos, SourceSpan};

/// `subject matches condition`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matches {
    /// The variable the receive binds.
    pub subject: String,
    pub subject_span: SourceSpan,
    pub condition: Cond,
    /// The whole guard.
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    pub kind: CondKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CondKind {
    True,
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
    Implies(Box<Cond>, Box<Cond>),
    Template(Template),
    /// `<|context|> body`, `<|context; threshold|> body`, and with no
    /// context `<||> body`: the term's own step.
    Modality {
        context: Option<Template>,
        threshold: Option<Threshold>,
        body: Box<Cond>,
    },
}

/// `Theory:Sort` and the pieces between its quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub theory: String,
    pub sort: String,
    pub pieces: Vec<Piece>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PieceKind {
    /// Text of the theory, exactly as written.
    Text(String),
    /// `${x:Sort}`: a variable local to the template.
    Local { name: String, sort: String },
    /// `${x}`: the value of a variable the receive binds.
    Value { name: String },
    /// `${_}`, or with a condition `${_ : cond}`.
    Wildcard { condition: Option<Box<Cond>> },
    /// `${[]}`: the context hole.
    ContextHole,
}

/// The `r` of `<|K; r|>`, kept as its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Threshold {
    pub text: String,
    pub span: SourceSpan,
}

/// Why a guard is not a condition, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CondError {
    pub problem: String,
    pub span: SourceSpan,
}

impl std::fmt::Display for CondError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (at {})", self.problem, self.span)
    }
}

fn refuse<T>(problem: impl Into<String>, span: SourceSpan) -> Result<T, CondError> {
    Err(CondError {
        problem: problem.into(),
        span,
    })
}

/// How connectives written outside the `matches` are read.
///
/// In Rholang `matches` binds tighter than `and`, `or` and `implies`, so
/// `x matches a and b` parses as `(x matches a) and b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    /// The condition is exactly the right operand of `matches`. One with
    /// connectives is written with parentheses: `x matches (a and b)`.
    AsWritten,
    /// Connectives above the `matches` are taken into its condition, so
    /// `x matches a and b` reads as `x matches (a and b)`.
    Regrouped,
}

/// The reading [`where_condition`] uses. Pending Meredith's ruling; the
/// manager's recommendation is `AsWritten`. This is the one place to change.
pub const GROUPING: Grouping = Grouping::AsWritten;

/// Read a where-clause guard as `x matches cond`, with [`GROUPING`].
pub fn where_condition<'a>(
    parser: &'a RholangParser<'a>,
    guard: &AnnProc<'a>,
) -> Result<Matches, CondError> {
    where_condition_grouped(parser, guard, GROUPING)
}

/// Read a where-clause guard as `x matches cond`.
pub fn where_condition_grouped<'a>(
    parser: &'a RholangParser<'a>,
    guard: &AnnProc<'a>,
    grouping: Grouping,
) -> Result<Matches, CondError> {
    let reader = Reader {
        parser,
        base: None,
        grouping,
    };
    let (subject, subject_span, condition) = reader.guard(guard)?;
    Ok(Matches {
        subject,
        subject_span,
        condition,
        span: guard.span,
    })
}

/// Reads conditions out of one parse. `base` is where that parse's text
/// starts in the program, for text the grammar left unparsed and this module
/// parsed on its own.
struct Reader<'a> {
    parser: &'a RholangParser<'a>,
    base: Option<SourcePos>,
    grouping: Grouping,
}

/// The position reached from `start` after `text`. Columns count bytes.
fn advance(start: SourcePos, text: &str) -> SourcePos {
    let mut pos = start;
    for byte in text.bytes() {
        if byte == b'\n' {
            pos.line += 1;
            pos.col = 1;
        } else {
            pos.col += 1;
        }
    }
    pos
}

impl<'a> Reader<'a> {
    /// A position of this parse, as a position in the program.
    fn at(&self, pos: SourcePos) -> SourcePos {
        match self.base {
            None => pos,
            Some(base) if pos.line <= 1 => SourcePos {
                line: base.line,
                col: base.col + pos.col.saturating_sub(1),
            },
            Some(base) => SourcePos {
                line: base.line + pos.line - 1,
                col: pos.col,
            },
        }
    }

    fn span(&self, span: SourceSpan) -> SourceSpan {
        SourceSpan {
            start: self.at(span.start),
            end: self.at(span.end),
        }
    }

    fn guard(&self, guard: &AnnProc<'a>) -> Result<(String, SourceSpan, Cond), CondError> {
        match guard.proc {
            Proc::BinaryExp {
                op: BinaryExpOp::Matches,
                left,
                right,
            } => match left.proc {
                Proc::ProcVar(Var::Id(id)) => {
                    Ok((id.name.to_string(), self.span(left.span), self.cond(right)?))
                }
                _ => refuse(
                    "the subject of `matches` in a condition is a variable the receive binds",
                    self.span(left.span),
                ),
            },
            Proc::BinaryExp {
                op: op @ (BinaryExpOp::And | BinaryExpOp::Or | BinaryExpOp::Implies),
                left,
                right,
            } if self.grouping == Grouping::Regrouped => {
                let (subject, subject_span, first) = self.guard(left)?;
                let second = self.cond(right)?;
                let span = SourceSpan {
                    start: first.span.start,
                    end: second.span.end,
                };
                Ok((subject, subject_span, connect(*op, first, second, span)))
            }
            Proc::BinaryExp {
                op: BinaryExpOp::And | BinaryExpOp::Or | BinaryExpOp::Implies,
                ..
            } => refuse(
                "a condition has the form `x matches cond`; one with connectives is written \
                 with parentheses, `x matches (a and b)`",
                self.span(guard.span),
            ),
            _ => refuse(
                "a condition has the form `x matches cond`",
                self.span(guard.span),
            ),
        }
    }

    fn cond(&self, proc: &AnnProc<'a>) -> Result<Cond, CondError> {
        let span = self.span(proc.span);
        let kind = match proc.proc {
            Proc::BoolLiteral(true) => CondKind::True,
            Proc::UnaryExp {
                op: UnaryExpOp::Not,
                arg,
            } => CondKind::Not(Box::new(self.cond(arg)?)),
            Proc::BinaryExp {
                op: op @ (BinaryExpOp::And | BinaryExpOp::Or | BinaryExpOp::Implies),
                left,
                right,
            } => return Ok(connect(*op, self.cond(left)?, self.cond(right)?, span)),
            Proc::ForeignTerm(term) => CondKind::Template(self.template(term, proc.span, false)?),
            Proc::Modality(modality) => {
                let context = if modality.kernel.trim().is_empty() {
                    None
                } else {
                    Some(self.context(modality.kernel, modality.kernel_span)?)
                };
                let threshold = match &modality.grade {
                    None => None,
                    Some(grade) if grade.text.trim().is_empty() => {
                        return refuse("a threshold is missing after `;`", self.span(grade.span));
                    }
                    Some(grade) => {
                        let lead = grade.text.len() - grade.text.trim_start().len();
                        let text = grade.text.trim();
                        let start = advance(self.at(grade.span.start), &grade.text[..lead]);
                        Some(Threshold {
                            text: text.to_string(),
                            span: SourceSpan {
                                start,
                                end: advance(start, text),
                            },
                        })
                    }
                };
                if context.is_none() && threshold.is_some() {
                    return refuse("a threshold needs a context before its `;`", span);
                }
                CondKind::Modality {
                    context,
                    threshold,
                    body: Box::new(self.cond(&modality.body)?),
                }
            }
            _ => {
                return refuse(
                    "not a condition: a condition is `true`, a template, a modality, or these \
                     joined by `not`, `and`, `or` and `implies`",
                    span,
                );
            }
        };
        Ok(Cond { kind, span })
    }

    /// The template between `<|` and `|>`. The grammar keeps it as text.
    fn context(&self, text: &'a str, span: SourceSpan) -> Result<Template, CondError> {
        let whole = self.span(span);
        let inner = Reader {
            parser: self.parser,
            base: Some(whole.start),
            grouping: self.grouping,
        };
        let procs = match self.parser.parse(text) {
            validated::Validated::Good(procs) => procs,
            validated::Validated::Fail(_) => {
                return refuse("the context of a modality is a template", whole);
            }
        };
        match procs.as_slice() {
            [one] => match one.proc {
                Proc::ForeignTerm(term) => inner.template(term, one.span, true),
                _ => refuse("the context of a modality is a template", whole),
            },
            _ => refuse("the context of a modality is one template", whole),
        }
    }

    fn template(
        &self,
        term: &ForeignTerm<'a>,
        span: SourceSpan,
        is_context: bool,
    ) -> Result<Template, CondError> {
        let span = self.span(span);
        let mut pieces = Vec::new();
        let mut rest = term.body;
        let mut here = self.at(term.body_span.start);
        let mut context_holes = 0;
        for hole in &term.holes {
            let written_len = hole.name.len() + 3; // `${`, the text, `}`
            let Some(at) = rest
                .find("${")
                .filter(|at| rest[*at + 2..].starts_with(hole.name))
            else {
                return refuse("a hole is not where the parser recorded it", span);
            };
            if at > 0 {
                let end = advance(here, &rest[..at]);
                pieces.push(Piece {
                    kind: PieceKind::Text(rest[..at].to_string()),
                    span: SourceSpan { start: here, end },
                });
                here = end;
            }
            let end = advance(here, &rest[at..at + written_len]);
            let hole_span = SourceSpan { start: here, end };
            let kind = self.hole(hole.name, here, hole_span)?;
            match (&kind, is_context) {
                (PieceKind::ContextHole, true) => context_holes += 1,
                (PieceKind::ContextHole, false) => {
                    return refuse(
                        "`${[]}` stands only in the context of a modality",
                        hole_span,
                    );
                }
                (PieceKind::Wildcard { .. }, true) => {
                    return refuse("a context has no wildcard", hole_span);
                }
                _ => {}
            }
            pieces.push(Piece {
                kind,
                span: hole_span,
            });
            here = end;
            rest = &rest[at + written_len..];
        }
        if !rest.is_empty() {
            let end = advance(here, rest);
            pieces.push(Piece {
                kind: PieceKind::Text(rest.to_string()),
                span: SourceSpan { start: here, end },
            });
        }
        if is_context && context_holes != 1 {
            return refuse("a context has exactly one `${[]}`", span);
        }
        Ok(Template {
            theory: term.selector.name.to_string(),
            sort: term.ty.path.to_string(),
            pieces,
            span,
        })
    }

    /// What stands between `${` and `}`. `start` is where the `$` is.
    fn hole(
        &self,
        text: &'a str,
        start: SourcePos,
        span: SourceSpan,
    ) -> Result<PieceKind, CondError> {
        let trimmed = text.trim();
        if trimmed == "[]" {
            return Ok(PieceKind::ContextHole);
        }
        if trimmed == "_" {
            return Ok(PieceKind::Wildcard { condition: None });
        }
        let Some(colon) = text.find(':') else {
            return if is_identifier(trimmed) {
                Ok(PieceKind::Value {
                    name: trimmed.to_string(),
                })
            } else {
                refuse(
                    "a hole is `${x}`, `${x:Sort}`, `${_}`, `${_ : cond}` or `${[]}`",
                    span,
                )
            };
        };
        let name = text[..colon].trim();
        let after = &text[colon + 1..];
        if name == "_" {
            // `${_ : cond}`: the rest is a condition, parsed on its own.
            let from = advance(start, "${");
            let from = advance(from, &text[..colon + 1]);
            let inner = Reader {
                parser: self.parser,
                base: Some(from),
                grouping: self.grouping,
            };
            let procs = match self.parser.parse(after) {
                validated::Validated::Good(procs) => procs,
                validated::Validated::Fail(_) => {
                    return refuse("the condition of a hole does not parse", span);
                }
            };
            return match procs.as_slice() {
                [one] => Ok(PieceKind::Wildcard {
                    condition: Some(Box::new(inner.cond(one)?)),
                }),
                _ => refuse("a hole holds one condition", span),
            };
        }
        let sort = after.trim();
        if is_identifier(name) && is_sort(sort) {
            Ok(PieceKind::Local {
                name: name.to_string(),
                sort: sort.to_string(),
            })
        } else {
            refuse(
                "a hole is `${x}`, `${x:Sort}`, `${_}`, `${_ : cond}` or `${[]}`",
                span,
            )
        }
    }
}

fn connect(op: BinaryExpOp, left: Cond, right: Cond, span: SourceSpan) -> Cond {
    let (left, right) = (Box::new(left), Box::new(right));
    Cond {
        kind: match op {
            BinaryExpOp::And => CondKind::And(left, right),
            BinaryExpOp::Or => CondKind::Or(left, right),
            _ => CondKind::Implies(left, right),
        },
        span,
    }
}

/// A Rholang variable: a letter then identifier characters, or an underscore
/// followed by at least one.
fn is_identifier(text: &str) -> bool {
    let rest_ok = |rest: &str| {
        rest.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'')
    };
    match text.chars().next() {
        Some(first) if first.is_ascii_alphabetic() => rest_ok(&text[1..]),
        Some('_') => text.len() > 1 && rest_ok(&text[1..]),
        _ => false,
    }
}

/// A sort: identifiers joined by dots.
fn is_sort(text: &str) -> bool {
    !text.is_empty() && text.split('.').all(is_identifier)
}
