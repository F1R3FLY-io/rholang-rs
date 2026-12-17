use std::{
    fmt::{Debug, Display, Write},
    ops::Deref,
};

use crate::{SourcePos, SourceSpan, traverse::*};

pub type ProcList<'a> = Vec<AnnProc<'a>>;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Proc<'ast> {
    Nil,
    Unit,
    BoolLiteral(bool),
    LongLiteral(i64),
    SignedIntLiteral {
        value: &'ast str,
        bits: u32,
    },
    UnsignedIntLiteral {
        value: &'ast str,
        bits: u32,
    },
    BigIntLiteral(&'ast str),
    BigRatLiteral(&'ast str),
    FloatLiteral {
        value: &'ast str,
        bits: u16,
    },
    FixedPointLiteral {
        value: &'ast str,
        scale: u32,
    },
    StringLiteral(&'ast str),
    UriLiteral(Uri<'ast>),

    /// A foreign-language term: `lambda:Term`lam x. x``. The body is guest
    /// text and is not parsed here.
    ForeignTerm(ForeignTerm<'ast>),

    /// A modal condition: `<|K|> phi` or `<|K; r|> phi`. `K` and `r` are
    /// text of a theory and are not parsed here.
    Modality(Modality<'ast>),

    SimpleType(SimpleType),
    Collection(Collection<'ast>),

    ProcVar(Var<'ast>),

    Par {
        left: AnnProc<'ast>,
        right: AnnProc<'ast>,
    },

    IfThenElse {
        condition: AnnProc<'ast>,
        if_true: AnnProc<'ast>,
        if_false: Option<AnnProc<'ast>>,
    },

    Send {
        channel: Name<'ast>,
        send_type: SendType,
        inputs: ProcList<'ast>,
    },

    ForComprehension {
        receipts: Receipts<'ast>,
        proc: AnnProc<'ast>,
    },

    Match {
        expression: AnnProc<'ast>,
        cases: Vec<Case<'ast>>,
    },

    Select {
        branches: Vec<Branch<'ast>>,
    },

    Bundle {
        bundle_type: BundleType,
        proc: AnnProc<'ast>,
    },

    Let {
        bindings: LetBindings<'ast>,
        body: AnnProc<'ast>,
        concurrent: bool,
    },

    New {
        decls: Vec<NameDecl<'ast>>,
        proc: AnnProc<'ast>,
    },

    Contract {
        name: Name<'ast>,
        formals: Names<'ast>,
        body: AnnProc<'ast>,
    },

    SendSync {
        channel: Name<'ast>,
        inputs: ProcList<'ast>,
        cont: SyncSendCont<'ast>,
    },

    // expressions
    Eval {
        name: Name<'ast>,
    },
    Method {
        receiver: AnnProc<'ast>,
        name: Id<'ast>,
        args: ProcList<'ast>,
    },

    UnaryExp {
        op: UnaryExpOp,
        arg: AnnProc<'ast>,
    },
    BinaryExp {
        op: BinaryExpOp,
        left: AnnProc<'ast>,
        right: AnnProc<'ast>,
    },

    // VarRef
    VarRef {
        kind: VarRefKind,
        var: Id<'ast>,
    },

    // Cost-accounted Rholang (worktree `Wrap`/`SNil`/`SCons`; paper sugars).
    /// Signed term `{P}_s` (surface `{% P %}[ s ]`): process `proc` owned/funded
    /// by signature `sig`.
    SignedTerm {
        proc: AnnProc<'ast>,
        sig: Signature<'ast>,
        /// The declared per-firing phlo limit `; n`, if any (Decision 127).
        limit: Option<u64>,
    },
    /// Token stack `() | s :: S` (Greg `app:concrete` `Stk`): a bare stack is
    /// directly a signed process — there is no `purse(...)` wrapper. Located /
    /// parallel stacks are ordinary `Par` (`S1 | S2`), and ring-fencing is via
    /// `new`-bound signatures (binding-sensitive `Σ⟦s⟧` in the normalizer). A bare
    /// empty `()` is `Proc::Unit`, so a proc-level stack always has ≥ 1 layer.
    TokenStack {
        stack: TokenStack<'ast>,
    },

    // FixedPoint type pattern. Unlike the nullary `SimpleType` keywords,
    // `FixedPoint(<pat>)` carries a full pattern for the scale. `None`
    // denotes bare `FixedPoint`, which is sugar for `FixedPoint(_)`.
    FixedPointPattern {
        scale: Option<AnnProc<'ast>>,
    },

    // Calculus of Constructions (Phase 1b + 2b): lambda abstraction with
    // optionally-typed parameters. Each param is `(id, Option<type>)`;
    // bare `x` has no annotation, `x: A` has one. Type annotations are
    // threaded through for the Phase 2c typechecker; the normalizer
    // currently discards them.
    Lambda {
        params: Vec<(Id<'ast>, Option<AnnProc<'ast>>)>,
        body: AnnProc<'ast>,
    },
    App {
        fun: AnnProc<'ast>,
        args: ProcList<'ast>,
    },

    // Calculus of Constructions (Phase 2a): dependent function type
    // `(x_0: A_0, …, x_{n-1}: A_{n-1}) -> B`. Each binder gets a name and
    // a parameter type; the codomain `B` is evaluated under `params.len()`
    // De Bruijn levels. Non-dependent sugar `A -> B` is represented with
    // a single anonymous binder (name `_`) whose codomain doesn't
    // reference the binder.
    Pi {
        params: Vec<(Id<'ast>, AnnProc<'ast>)>,
        codomain: AnnProc<'ast>,
    },

    // f1r3lang-with-monads Stage B (single `group`): the `foreach`
    // comprehension.
    //
    // Surface:
    //   `foreach ( b_0 <- m_0 & … & b_{n-1} <- m_{n-1} where c? )
    //    yield ( yield_name ) body`
    //
    // The binds are independent (`&`, §4.4): no source may mention a
    // binder of its own group; the reducer iterates their cartesian
    // product. The optional `where` guard (§4.5) is checked under all
    // binders; a failed guard contributes the aggregator's unit
    // instead of the body's normal form.
    //
    // Deferred (still pending the DDL on
    // `feature/f1r3lang-mettail-only`): `;`-separated dependent groups,
    // `by TheoryInstance` for a non-default aggregator, monad-qualifier
    // `[M]`.
    Foreach {
        binds: Vec<(Id<'ast>, AnnProc<'ast>)>,
        where_cond: Option<AnnProc<'ast>>,
        yield_name: Id<'ast>,
        proc: AnnProc<'ast>,
    },

    Bad, // bad process usually represents a parsing error
}

impl<'a> Proc<'a> {
    pub fn ann(&'a self, span: SourceSpan) -> AnnProc<'a> {
        AnnProc { proc: self, span }
    }

    pub fn is_trivially_ground(&self) -> bool {
        match self {
            Proc::Nil
            | Proc::Unit
            | Proc::BoolLiteral(_)
            | Proc::LongLiteral(_)
            | Proc::SignedIntLiteral { .. }
            | Proc::UnsignedIntLiteral { .. }
            | Proc::BigIntLiteral(_)
            | Proc::BigRatLiteral(_)
            | Proc::FloatLiteral { .. }
            | Proc::FixedPointLiteral { .. }
            | Proc::StringLiteral(_)
            | Proc::UriLiteral(_)
            | Proc::SimpleType(_)
            | Proc::ProcVar(Var::Wildcard)
            | Proc::Bad => true,
            Proc::Collection(col) if col.is_empty() => true,
            Proc::FixedPointPattern { scale: None } => true,
            _ => false,
        }
    }

    pub fn is_ident(&self, expected: &str) -> bool {
        match self {
            Proc::ProcVar(var) => var.is_ident(expected),
            _ => false,
        }
    }

    pub fn as_var(&self) -> Option<Var<'a>> {
        match self {
            Proc::ProcVar(var) => Some(*var),
            _ => None,
        }
    }
}

impl<'a> From<Var<'a>> for Proc<'a> {
    fn from(value: Var<'a>) -> Self {
        Proc::ProcVar(value)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct AnnProc<'ast> {
    pub proc: &'ast Proc<'ast>,
    pub span: SourceSpan,
}

impl<'a> AnnProc<'a> {
    /// Preorder DFS traversal over `AnnProc`.
    ///
    /// ### Note:
    /// - This iterator **only expands process positions**.
    /// - It does **not** descend into names appearing inside processes
    ///   (e.g., name variables, for-comprehension bindings, contract formal arguments).
    /// - It descends into quoted sub-processes appearing in channel names and evals
    /// - Use a higher-level iterator (such as [`NameAwareDfsEventIter`])
    ///   if you need to see [`Name`] occurrences as well.
    pub fn iter_preorder_dfs(&'a self) -> impl Iterator<Item = &'a Self> {
        PreorderDfsIter::<16>::new(self)
    }

    /// Depth-first traversal over the *process structure* of the AST.
    ///
    /// This iterator visits each process position in depth-first order,
    /// emitting `Enter(proc)` before descending into its sub-processes
    /// and `Exit(proc)` after all children have been processed.
    ///
    /// ### Note:
    /// - This iterator **only expands process positions**.
    /// - It does **not** descend into names appearing inside processes
    ///   (e.g., name variables, for-comprehension bindings, contract formal arguments).
    /// - Use a higher-level iterator (such as [`NameAwareDfsEventIter`])
    ///   if you need to see [`Name`] occurrences as well.
    pub fn iter_dfs_event(&'a self) -> impl Iterator<Item = DfsEvent<'a>> {
        DfsEventIter::<32>::new(self)
    }

    /// A decorator over a *process-only* DFS iterator that re-emits the process `Enter`/`Exit` events
    /// and additionally emits [`DfsEventExt::Name`] events for *names that appear directly in the
    /// process node*.
    ///
    /// ### Note:
    /// - It only inspects the *surface* of each process node when that node is entered, and emits
    ///   events for the names found there (for example: channel of a `Send`, a quoted binding in
    ///   for-comprehension, etc.).
    /// - It **does not** recurse into the bodies of quoted processes. If callers want to explore quoted
    ///   processes, they can reconstruct a new [`NameAwareDfsEventIter`] (for example via
    ///   [`Name::iter_into`]). This fits the Rho-calculus intuition that `@P` is not in the current
    ///   world of processes, but in the world of names.
    ///
    /// ### Ordering guarantee:
    /// When a process `p` is entered, this iterator yields `DfsEventExt::Enter(p)` first, and then the
    ///  [`DfsEventExt::Name`] events for the names that appear directly in `p` (the names are emitted in
    /// a deterministic left-to-right order).
    pub fn iter_dfs_event_with_names(&'a self) -> impl Iterator<Item = DfsEventExt<'a>> {
        NameAwareDfsEventIter::<32>::new(self)
    }

    pub fn is_trivially_ground(&self) -> bool {
        self.proc.is_trivially_ground()
    }

    pub fn is_ident(&self, expected: &str) -> bool {
        self.proc.is_ident(expected)
    }

    pub fn as_var(&self) -> Option<Var<'a>> {
        self.proc.as_var()
    }

    pub fn iter_proc_vars(&'a self) -> impl Iterator<Item = Var<'a>> {
        PreorderDfsIter::<4>::new(self).filter_map(|ann_proc| ann_proc.as_var())
    }

    pub fn iter_vars(&'a self) -> impl Iterator<Item = Var<'a>> {
        NameAwareDfsEventIter::<4>::new(self).filter_map(|ev| match ev {
            DfsEventExt::Enter(ann_proc) => ann_proc.as_var(),
            DfsEventExt::Name(name) => name.as_var(),
            DfsEventExt::Exit(_) => None,
        })
    }

    pub fn iter_names_direct(&'a self) -> impl Iterator<Item = &'a Name<'a>> {
        NameAwareDfsEventIter::<4>::new(self)
            .skip(1) // skip Enter(self)
            .take_while(|ev| ev.as_proc().is_none()) // stop before entering any sub-process
            .filter_map(|ev| ev.as_name())
    }
}

// process variables and names

#[derive(Debug, Clone, Copy)]
pub struct Id<'ast> {
    pub name: &'ast str,
    pub pos: SourcePos,
}

impl PartialEq for Id<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for Id<'_> {}

impl Ord for Id<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.name.cmp(other.name)
    }
}

impl PartialOrd for Id<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub enum Var<'ast> {
    Wildcard,
    Id(Id<'ast>),
}

impl<'a> Var<'a> {
    pub fn get_position(self) -> Option<SourcePos> {
        match self {
            Var::Wildcard => None,
            Var::Id(id) => Some(id.pos),
        }
    }

    pub fn is_ident(self, expected: &str) -> bool {
        match self {
            Var::Wildcard => expected == "_",
            Var::Id(id) => id.name == expected,
        }
    }

    pub fn as_ident(self) -> &'a str {
        match self {
            Var::Wildcard => "_",
            Var::Id(id) => id.name,
        }
    }
}

impl<'a> TryFrom<&Proc<'a>> for Var<'a> {
    type Error = String;

    fn try_from(value: &Proc<'a>) -> Result<Self, Self::Error> {
        value
            .as_var()
            .ok_or_else(|| format!("attempt to convert {{ {value:?} }} to a var"))
    }
}

impl<'a> TryFrom<AnnProc<'a>> for Var<'a> {
    type Error = String;

    fn try_from(value: AnnProc<'a>) -> Result<Self, Self::Error> {
        value.proc.try_into()
    }
}

impl<'a> TryFrom<&AnnProc<'a>> for Var<'a> {
    type Error = String;

    fn try_from(value: &AnnProc<'a>) -> Result<Self, Self::Error> {
        value.proc.try_into()
    }
}

impl<'a> TryFrom<Name<'a>> for Var<'a> {
    type Error = String;

    fn try_from(value: Name<'a>) -> Result<Self, Self::Error> {
        value
            .as_var()
            .ok_or_else(|| format!("attempt to convert {{ {value:?} }} to a var"))
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Name<'ast> {
    NameVar(Var<'ast>),
    Quote(AnnProc<'ast>),
}

impl<'a> Name<'a> {
    pub fn is_ident(&self, expected: &str) -> bool {
        match self {
            Name::NameVar(var) => var.is_ident(expected),
            Name::Quote(ann_proc) => ann_proc.is_ident(expected),
        }
    }

    pub fn is_trivially_ground(&self) -> bool {
        match self {
            Name::NameVar(Var::Wildcard) => true,
            Name::Quote(quoted) => quoted.is_trivially_ground(),
            _ => false,
        }
    }

    pub fn as_quote(&'a self) -> Option<&'a AnnProc<'a>> {
        match self {
            Name::Quote(quoted) => Some(quoted),
            _ => None,
        }
    }

    pub fn as_var(&self) -> Option<Var<'a>> {
        match self {
            Name::NameVar(var) => Some(*var),
            Name::Quote(_) => None,
        }
    }

    /// Depth-first traversal over this [`Name`] that does not expand quoted sub-processes.
    pub fn iter_into(&'a self) -> impl Iterator<Item = DfsEventExt<'a>> {
        match self {
            Name::NameVar(_) => NameAwareDfsEventIter::<4>::single(self),
            Name::Quote(quoted) => NameAwareDfsEventIter::<4>::new(quoted),
        }
    }

    /// Depth-first traversal over this [`Name`] and its quoted processes.
    pub fn iter_into_deep(&'a self) -> impl Iterator<Item = DfsEventExt<'a>> {
        DeepDfsIter::<4>::new(self)
    }
}

impl<'a> From<Id<'a>> for Name<'a> {
    fn from(value: Id<'a>) -> Self {
        Name::NameVar(Var::Id(value))
    }
}

/// A cost-accounting signature `s ::= g | #P | s1 * s2 | s1 -o s2`.
///
/// `Ground` is a name (worktree `SGround`; v1 surface = a bare name var);
/// `Hash` is `#P` (worktree `SQuote`); `Compound` is `s1 * s2` (worktree
/// `SCompose`); `Transfer` is the paper's lollipop `s1 -o s2` sugar, desugared
/// in the normalizer. Kept structural (no parse-time desugaring).
#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Signature<'ast> {
    Ground(Name<'ast>),
    Hash(AnnProc<'ast>),
    Compound(Box<Signature<'ast>>, Box<Signature<'ast>>),
    Transfer(Box<Signature<'ast>>, Box<Signature<'ast>>),
}

/// A token stack `() | s :: S` (worktree `SNil`/`SCons`), flattened
/// innermost-first: `purse(a :: b :: ())` ⇒ `layers: [a, b]`; the empty stack
/// `()` ⇒ `layers: []`.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct TokenStack<'ast> {
    pub layers: Vec<Signature<'ast>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Names<'ast> {
    pub names: Vec<Name<'ast>>,
    pub remainder: Option<Var<'ast>>,
}

pub enum NamesKind<'a> {
    Empty,
    SingleName(&'a Name<'a>),
    SingleRemainder(Var<'a>),
    Multiple,
}

impl Clone for Names<'_> {
    fn clone(&self) -> Self {
        let mut dest_names = Vec::with_capacity(self.names.len());
        dest_names.extend_from_slice(&self.names);

        Names {
            names: dest_names,
            remainder: self.remainder,
        }
    }

    fn clone_from(&mut self, source: &Self) {
        // Inspired by `impl Clone for Vec`.
        let source_len = source.names.len();
        // drop anything that will not be overwritten
        self.names.truncate(source_len);
        let len = self.names.len();

        // len <= source_len due to the truncate above, so the
        // slices here are always in-bounds.
        let (init, tail) = source.names.split_at(len);

        // reuse the contained values' allocations/resources.

        self.names.copy_from_slice(init);
        self.names.extend_from_slice(tail);
        self.remainder.clone_from(&source.remainder);
    }
}

impl<'a> Names<'a> {
    pub fn from_iter<I>(iterable: I, with_remainder: bool) -> Result<Names<'a>, String>
    where
        I: IntoIterator<Item = Name<'a>, IntoIter: DoubleEndedIterator>,
    {
        let mut iter = iterable.into_iter();
        let remainder = if with_remainder {
            match iter.next_back() {
                None => return Err("attempt to build 'x, y ...@z' out of zero names".to_string()),
                Some(last) => Some(last.try_into()?),
            }
        } else {
            None
        };

        Ok(Names {
            names: iter.collect(),
            remainder,
        })
    }

    pub fn single(name: Name<'a>) -> Self {
        Names {
            names: vec![name],
            remainder: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.remainder.is_none()
    }

    pub fn only_remainder(&self) -> bool {
        self.names.is_empty() && self.remainder.is_some()
    }

    pub fn is_single_name(&self) -> bool {
        self.names.len() == 1 && self.remainder.is_none()
    }

    pub fn kind(&'a self) -> NamesKind<'a> {
        if self.is_empty() {
            NamesKind::Empty
        } else if self.only_remainder() {
            NamesKind::SingleRemainder(self.remainder.unwrap())
        } else if self.is_single_name() {
            NamesKind::SingleName(&self.names[0])
        } else {
            NamesKind::Multiple
        }
    }
}

// expressions

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UnaryExpOp {
    Not,
    Neg,
    Negation,
}
impl UnaryExpOp {
    pub fn is_connective(self) -> bool {
        self == UnaryExpOp::Negation
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BinaryExpOp {
    /// `a implies b`, in a where-clause condition.
    Implies,
    Or,
    And,
    Matches,
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    Concat,
    Diff,
    Add,
    Sub,
    Interpolation,
    Mult,
    Div,
    Mod,
    Disjunction,
    Conjunction,
}

impl BinaryExpOp {
    pub fn is_connective(self) -> bool {
        matches!(self, BinaryExpOp::Conjunction | BinaryExpOp::Disjunction)
    }
}

// for-comprehensions

pub type Receipts<'a> = Vec<Receipt<'a>>;
pub type ReceiptBinds<'a> = Vec<Bind<'a>>;

/// A single receipt in a `for`-comprehension: an `&`-joined group of binds
/// with an optional `where` guard. `;`-separated receipts in `for(...)` are
/// each represented as one `Receipt`; the comprehension as a whole carries
/// a `Receipts` (= SmallVec of these) which the normalizer desugars into
/// nested `for`s.
///
/// Derefs to `[Bind]` so existing call sites can iterate the binds directly
/// (e.g. `receipt.iter()`, `&receipt[..]`).
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Receipt<'ast> {
    pub binds: ReceiptBinds<'ast>,
    pub guard: Option<AnnProc<'ast>>,
}

impl<'ast> std::ops::Deref for Receipt<'ast> {
    type Target = [Bind<'ast>];

    fn deref(&self) -> &Self::Target {
        &self.binds
    }
}

impl<'ast> std::ops::DerefMut for Receipt<'ast> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.binds
    }
}

impl<'a, 'ast> IntoIterator for &'a Receipt<'ast> {
    type Item = &'a Bind<'ast>;
    type IntoIter = std::slice::Iter<'a, Bind<'ast>>;

    fn into_iter(self) -> Self::IntoIter {
        self.binds.iter()
    }
}

pub fn source_names<'a>(
    receipt: &'a [Bind<'a>],
) -> impl DoubleEndedIterator<Item = &'a Name<'a>> + ExactSizeIterator {
    receipt.iter().map(|bind| bind.source_name())
}

pub fn inputs<'a>(receipt: &'a [Bind<'a>]) -> impl DoubleEndedIterator<Item = &'a AnnProc<'a>> {
    receipt.iter().filter_map(|bind| bind.input()).flatten()
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Bind<'ast> {
    Linear {
        lhs: Names<'ast>,
        rhs: Source<'ast>,
    },
    Repeated {
        lhs: Names<'ast>,
        rhs: Name<'ast>,
    },
    Peek {
        lhs: Names<'ast>,
        rhs: Name<'ast>,
    },
    /// Per-clause signed bind `{% y <- x %}[s]` (Greg `app:concrete` SignedBind;
    /// Axis-C join — the rendezvous on `rhs` is funded independently by `sig`).
    Signed {
        lhs: Names<'ast>,
        rhs: Source<'ast>,
        sig: Signature<'ast>,
    },
}

impl<'a> Bind<'a> {
    pub fn source_name(&self) -> &Name<'a> {
        match self {
            Bind::Linear { rhs, .. } | Bind::Signed { rhs, .. } => match rhs {
                Source::Simple { name }
                | Source::ReceiveSend { name }
                | Source::SendReceive { name, .. } => name,
            },
            Bind::Repeated { lhs: _, rhs } | Bind::Peek { lhs: _, rhs } => rhs,
        }
    }

    pub fn input(&self) -> Option<&[AnnProc<'a>]> {
        match self {
            Bind::Linear { rhs, .. } | Bind::Signed { rhs, .. } => match rhs {
                Source::Simple { .. } | Source::ReceiveSend { .. } => None,
                Source::SendReceive { name: _, inputs } => Some(inputs),
            },
            Bind::Repeated { .. } | Bind::Peek { .. } => None,
        }
    }

    pub fn names(&self) -> &Names<'a> {
        match self {
            Bind::Linear { lhs, rhs: _ }
            | Bind::Repeated { lhs, rhs: _ }
            | Bind::Peek { lhs, rhs: _ }
            | Bind::Signed { lhs, .. } => lhs,
        }
    }

    pub fn names_iter(&self) -> std::slice::Iter<'_, Name<'a>> {
        self.names().names.iter()
    }
}

// source definitions

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Source<'ast> {
    Simple {
        name: Name<'ast>,
    },
    ReceiveSend {
        name: Name<'ast>,
    },
    SendReceive {
        name: Name<'ast>,
        inputs: ProcList<'ast>,
    },
}

// case in match expression

/// One arm of a `match` expression. The optional `guard` is a process that
/// must evaluate to `true` for the arm to fire; if it evaluates to anything
/// else (including non-bool), the matcher falls through to the next case.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Case<'ast> {
    pub pattern: AnnProc<'ast>,
    pub guard: Option<AnnProc<'ast>>,
    pub proc: AnnProc<'ast>,
}

// branch in select expression

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct SelectPattern<'ast> {
    pub lhs: Names<'ast>,
    pub rhs: Source<'ast>,
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Branch<'ast> {
    pub patterns: Vec<SelectPattern<'ast>>,
    pub guard: Option<AnnProc<'ast>>,
    pub proc: AnnProc<'ast>,
}

// ground terms and expressions

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub struct Uri<'a>(&'a str);

impl Deref for Uri<'_> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.0
    }
}

impl<'a> From<&'a str> for Uri<'a> {
    fn from(value: &'a str) -> Self {
        Uri(super::trim_byte(value, b'`'))
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SimpleType {
    Bool,
    Int,
    Int64,
    Int32,
    UInt64,
    UInt32,
    UInt16,
    UInt8,
    Float64,
    Float32,
    BigInt,
    BigRat,
    String,
    Uri,
    ByteArray,
    // CoC Phase 2c: the universe. `Type` is the type of types; base
    // types inhabit it. Treated as a SimpleType so it flows through
    // the existing simple-type connective machinery.
    Type,
}

// collections

pub type KeyValuePair<'ast> = (AnnProc<'ast>, AnnProc<'ast>);

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum Collection<'ast> {
    List {
        elements: Vec<AnnProc<'ast>>,
        remainder: Option<Var<'ast>>,
    },

    Tuple(Vec<AnnProc<'ast>>),

    Set {
        elements: Vec<AnnProc<'ast>>,
        remainder: Option<Var<'ast>>,
    },

    Map {
        elements: Vec<KeyValuePair<'ast>>,
        remainder: Option<Var<'ast>>,
    },

    PathMap {
        elements: Vec<AnnProc<'ast>>,
        remainder: Option<Var<'ast>>,
    },
}

impl<'a> Collection<'a> {
    pub fn remainder(&self) -> Option<Var<'a>> {
        match self {
            Collection::List { remainder, .. }
            | Collection::Set { remainder, .. }
            | Collection::PathMap { remainder, .. }
            | Collection::Map { remainder, .. } => *remainder,
            Collection::Tuple(_) => None,
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Collection::List {
                elements,
                remainder,
            }
            | Collection::Set {
                elements,
                remainder,
            }
            | Collection::PathMap {
                elements,
                remainder,
            } => elements.is_empty() && remainder.is_none(),
            Collection::Map {
                elements,
                remainder,
            } => elements.is_empty() && remainder.is_none(),
            Collection::Tuple(_) => false,
        }
    }
}

// sends

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SendType {
    Single,
    Multiple,
}

// bundles

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum BundleType {
    BundleEquiv,
    BundleWrite,
    BundleRead,
    BundleReadWrite,
}

// let declarations

pub type LetBindings<'a> = Vec<LetBinding<'a>>;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct LetBinding<'ast> {
    pub lhs: Names<'ast>,
    pub rhs: ProcList<'ast>,
}

impl<'a> LetBinding<'a> {
    pub fn single(lhs: Name<'a>, rhs: AnnProc<'a>) -> Self {
        Self {
            lhs: Names::single(lhs),
            rhs: vec![rhs],
        }
    }
}

// foreign-language terms

/// `<selector>:<Type>` followed by an opener, a raw guest body and the
/// matching closer.
///
/// Syntax only. The parser keeps the body exactly as written and records
/// where its `${...}` holes are; it does not know the guest language.
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct ForeignTerm<'ast> {
    /// The identifier before the colon: `lambda` in `lambda:Term`...``.
    pub selector: Id<'ast>,
    /// The type after the colon, a dotted path: `Term`, `SystemF.Term`.
    pub ty: TheoryRef<'ast>,
    /// Which delimiters enclose the body.
    pub opener: ForeignTermOpener,
    /// The guest text between opener and closer, verbatim, holes included.
    pub body: &'ast str,
    /// Where `body` sits in the source. Empty for an empty body.
    pub body_span: SourceSpan,
    /// The `${...}` holes of the body, in source order.
    pub holes: Vec<ForeignTermHole<'ast>>,
}

/// A modal condition, `<|K|> phi` or `<|K; r|> phi`.
///
/// Syntax only. `K` is kept exactly as written, with its span, because it is
/// parsed later against a theory. So is `r`, when it is there.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Modality<'ast> {
    /// The text between `<|` and the first `;` that is outside every bracket
    /// and string, or `|>` if there is none. Verbatim, white space included.
    pub kernel: &'ast str,
    /// Where `kernel` sits in the source. Empty for an empty kernel.
    pub kernel_span: SourceSpan,
    /// The text after that `;`, up to `|>`, verbatim.
    pub grade: Option<ModalityGrade<'ast>>,
    /// The condition the modality applies to.
    pub body: AnnProc<'ast>,
}

/// The `r` of `<|K; r|> phi`: its text and where it sits in the source.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct ModalityGrade<'ast> {
    pub text: &'ast str,
    pub span: SourceSpan,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum ForeignTermOpener {
    /// One backtick: `lambda:Term`...``.
    Backtick,
    /// Three backticks; the body may contain one or two in a row.
    Fence,
    /// Braces; the body may contain balanced braces.
    Brace,
}

/// A `${...}` hole in a foreign-language term's body.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct ForeignTermHole<'ast> {
    /// The text between `${` and `}`, exactly as written. It is meant to
    /// name a Rholang variable; the parser does not check that it does.
    pub name: &'ast str,
    /// The whole hole, from `$` through `}`.
    pub span: SourceSpan,
}

// new name declaration

#[derive(Clone, Copy)]
pub struct NameDecl<'ast> {
    pub id: Id<'ast>,
    /// The theory the channel is declared at: `new s : SystemF in ...`.
    /// Syntax only; nothing in this crate checks it.
    pub theory: Option<TheoryRef<'ast>>,
    pub uri: Option<Uri<'ast>>,
}

// `theory` is shown only when present, so the debug form of an untyped
// declaration is exactly what it was before typed declarations existed.
impl Debug for NameDecl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut out = f.debug_struct("NameDecl");
        out.field("id", &self.id);
        if let Some(theory) = &self.theory {
            out.field("theory", theory);
        }
        out.field("uri", &self.uri);
        out.finish()
    }
}

/// A reference to a theory by dotted path, written without spaces:
/// `SystemF`, `SystemF.Term`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TheoryRef<'ast> {
    /// The path as written, dots included.
    pub path: &'ast str,
    pub span: SourceSpan,
}

impl<'ast> TheoryRef<'ast> {
    /// The identifiers of the path, in order.
    pub fn segments(&self) -> impl Iterator<Item = &'ast str> {
        self.path.split('.')
    }
}

impl PartialEq for NameDecl<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for NameDecl<'_> {}

impl Ord for NameDecl<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.id.cmp(&other.id)
    }
}

impl PartialOrd for NameDecl<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// synchronous send continuations

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum SyncSendCont<'ast> {
    Empty,
    NonEmpty(AnnProc<'ast>),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum VarRefKind {
    Proc,
    Name,
}

// display implementations

impl Display for Var<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Var::Id(id) => Display::fmt(id, f),
            Var::Wildcard => f.write_char('_'),
        }
    }
}

impl Display for Id<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_char('\'')?;
        f.write_str(self.name)?;
        f.write_char('\'')?;
        f.write_char(':')?;
        Display::fmt(&self.pos, f)
    }
}

impl Display for Uri<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_char('`')?;
        f.write_str(self.0)?;
        f.write_char('`')
    }
}

impl Display for SimpleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

impl Display for NameDecl<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_char('\'')?;
        f.write_str(self.id.name)?;
        f.write_char('\'')?;
        if let Some(theory) = &self.theory {
            f.write_str(" : ")?;
            f.write_str(theory.path)?;
        }
        if let Some(uri) = &self.uri {
            f.write_char('(')?;
            Display::fmt(uri, f)?;
            f.write_char(')')?;
        }

        f.write_char(':')?;
        Display::fmt(&self.id.pos, f)
    }
}
