use typed_arena::Arena;

use crate::ast::{
    AnnProc, BinaryExpOp, Bind, BundleType, Case, Collection, ForeignTerm, Id, KeyValuePair,
    LetBinding, Name, NameDecl, Names, Proc, Receipt, SendType, Signature, SimpleType,
    SyncSendCont, TokenStack, UnaryExpOp, Var, VarRefKind,
};

pub struct ASTBuilder<'ast> {
    arena: Arena<Proc<'ast>>,
    string_arena: Arena<String>,
    // useful quasi-constants
    nil: Proc<'ast>,
    r#true: Proc<'ast>,
    r#false: Proc<'ast>,
    wild: Proc<'ast>,
    unit: Proc<'ast>,
    bad: Proc<'ast>,
    empty_list: Proc<'ast>,
    empty_map: Proc<'ast>,
    zero: Proc<'ast>,
    one: Proc<'ast>,
}

impl<'ast> ASTBuilder<'ast> {
    pub(crate) fn new() -> Self {
        Self::with_capacity(64)
    }

    pub(crate) fn with_capacity(capacity: usize) -> Self {
        ASTBuilder {
            arena: Arena::with_capacity(capacity),
            string_arena: Arena::with_capacity(32),
            nil: Proc::Nil,
            r#true: Proc::BoolLiteral(true),
            r#false: Proc::BoolLiteral(false),
            wild: Proc::ProcVar(Var::Wildcard),
            unit: Proc::Unit,
            empty_list: Proc::Collection(Collection::List {
                elements: Vec::new(),
                remainder: None,
            }),
            empty_map: Proc::Collection(Collection::Map {
                elements: Vec::new(),
                remainder: None,
            }),
            zero: Proc::LongLiteral(0),
            one: Proc::LongLiteral(1),
            bad: Proc::Bad,
        }
    }

    pub fn const_nil(&self) -> &Proc<'ast> {
        &self.nil
    }

    pub fn const_true(&self) -> &Proc<'ast> {
        &self.r#true
    }

    pub fn const_false(&self) -> &Proc<'ast> {
        &self.r#false
    }

    pub fn const_wild(&self) -> &Proc<'ast> {
        &self.wild
    }

    pub(crate) fn const_unit(&self) -> &Proc<'ast> {
        &self.unit
    }

    pub(crate) fn const_empty_list(&self) -> &Proc<'ast> {
        &self.empty_list
    }

    pub(crate) fn const_empty_map(&self) -> &Proc<'ast> {
        &self.empty_map
    }

    pub(crate) fn bad_const(&self) -> &Proc<'ast> {
        &self.bad
    }

    pub fn alloc_string_literal(&self, value: &'ast str) -> &Proc<'ast> {
        self.arena
            .alloc(Proc::StringLiteral(crate::trim_byte(value, b'"')))
    }

    pub fn alloc_long_literal(&self, value: i64) -> &Proc<'ast> {
        match value {
            0 => &self.zero,
            1 => &self.one,
            other => self.arena.alloc(Proc::LongLiteral(other)),
        }
    }

    pub(crate) fn alloc_signed_int_literal(&self, value: &'ast str, bits: u32) -> &Proc<'ast> {
        self.arena.alloc(Proc::SignedIntLiteral { value, bits })
    }

    pub(crate) fn alloc_unsigned_int_literal(&self, value: &'ast str, bits: u32) -> &Proc<'ast> {
        self.arena.alloc(Proc::UnsignedIntLiteral { value, bits })
    }

    pub(crate) fn alloc_bigint_literal(&self, value: &'ast str) -> &Proc<'ast> {
        self.arena.alloc(Proc::BigIntLiteral(value))
    }

    pub(crate) fn alloc_bigrat_literal(&self, value: &'ast str) -> &Proc<'ast> {
        self.arena.alloc(Proc::BigRatLiteral(value))
    }

    pub(crate) fn alloc_float_literal(&self, value: &'ast str, bits: u16) -> &Proc<'ast> {
        self.arena.alloc(Proc::FloatLiteral { value, bits })
    }

    pub(crate) fn alloc_fixed_point_literal(&self, value: &'ast str, scale: u32) -> &Proc<'ast> {
        self.arena.alloc(Proc::FixedPointLiteral { value, scale })
    }

    pub(crate) fn alloc_uri_literal(&self, value: &'ast str) -> &Proc<'ast> {
        self.arena.alloc(Proc::UriLiteral(value.into()))
    }

    pub(crate) fn alloc_foreign_term(&self, term: ForeignTerm<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::ForeignTerm(term))
    }

    pub(crate) fn alloc_modality(&self, modality: crate::ast::Modality<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::Modality(modality))
    }

    pub fn alloc_simple_type(&self, value: SimpleType) -> &Proc<'ast> {
        self.arena.alloc(Proc::SimpleType(value))
    }

    pub fn alloc_fixed_point_pattern(&self, scale: Option<AnnProc<'ast>>) -> &Proc<'ast> {
        self.arena.alloc(Proc::FixedPointPattern { scale })
    }

    pub fn alloc_list(&self, procs: &[AnnProc<'ast>]) -> &Proc<'ast> {
        if procs.is_empty() {
            return self.const_empty_list();
        }
        self.arena.alloc(Proc::Collection(Collection::List {
            elements: procs.to_vec(),
            remainder: None,
        }))
    }

    pub fn alloc_list_with_remainder(
        &self,
        procs: &[AnnProc<'ast>],
        remainder: Var<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::List {
            elements: procs.to_vec(),
            remainder: Some(remainder),
        }))
    }

    pub fn alloc_set(&self, procs: &[AnnProc<'ast>]) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::Set {
            elements: procs.to_vec(),
            remainder: None,
        }))
    }

    pub fn alloc_set_with_remainder(
        &self,
        procs: &[AnnProc<'ast>],
        remainder: Var<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::Set {
            elements: procs.to_vec(),
            remainder: Some(remainder),
        }))
    }

    pub fn alloc_tuple(&self, procs: &[AnnProc<'ast>]) -> &Proc<'ast> {
        self.arena
            .alloc(Proc::Collection(Collection::Tuple(procs.to_vec())))
    }

    fn to_key_value(slice: &[AnnProc<'ast>]) -> Vec<KeyValuePair<'ast>> {
        slice.chunks_exact(2).map(|kv| (kv[0], kv[1])).collect()
    }

    pub fn alloc_map(&self, pairs: &[AnnProc<'ast>]) -> &Proc<'ast> {
        if pairs.is_empty() {
            return self.const_empty_map();
        }
        self.arena.alloc(Proc::Collection(Collection::Map {
            elements: Self::to_key_value(pairs),
            remainder: None,
        }))
    }

    pub fn alloc_map_with_remainder(
        &self,
        pairs: &[AnnProc<'ast>],
        remainder: Var<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::Map {
            elements: Self::to_key_value(pairs),
            remainder: Some(remainder),
        }))
    }

    pub fn alloc_pathmap(&self, procs: &[AnnProc<'ast>]) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::PathMap {
            elements: procs.to_vec(),
            remainder: None,
        }))
    }

    pub fn alloc_pathmap_with_remainder(
        &self,
        procs: &[AnnProc<'ast>],
        remainder: Var<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Collection(Collection::PathMap {
            elements: procs.to_vec(),
            remainder: Some(remainder),
        }))
    }

    pub fn alloc_var(&self, id: Id<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::ProcVar(Var::Id(id)))
    }

    pub fn alloc_par(&self, left: AnnProc<'ast>, right: AnnProc<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::Par { left, right })
    }

    pub fn alloc_if_then(&self, condition: AnnProc<'ast>, if_true: AnnProc<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::IfThenElse {
            condition,
            if_true,
            if_false: None,
        })
    }

    pub fn alloc_if_then_else(
        &self,
        condition: AnnProc<'ast>,
        if_true: AnnProc<'ast>,
        if_false: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::IfThenElse {
            condition,
            if_true,
            if_false: Some(if_false),
        })
    }

    pub fn alloc_if_then_else_opt(
        &self,
        condition: AnnProc<'ast>,
        if_true: AnnProc<'ast>,
        if_false: Option<AnnProc<'ast>>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::IfThenElse {
            condition,
            if_true,
            if_false,
        })
    }

    pub fn alloc_send(
        &self,
        send_type: SendType,
        channel: Name<'ast>,
        inputs: &[AnnProc<'ast>],
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Send {
            channel,
            send_type,
            inputs: inputs.to_vec(),
        })
    }

    /// Allocates a `for`-comprehension with no guards. Each yielded receipt
    /// becomes a `Receipt { binds, guard: None }`. Use
    /// [`Self::alloc_for_with_guards`] when guards are present.
    pub fn alloc_for<Rs, Bs>(&self, receipts: Rs, proc: AnnProc<'ast>) -> &Proc<'ast>
    where
        Rs: IntoIterator<Item = Bs>,
        Bs: IntoIterator<Item = Bind<'ast>>,
    {
        self.arena.alloc(Proc::ForComprehension {
            receipts: receipts
                .into_iter()
                .map(|bs| Receipt {
                    binds: bs.into_iter().collect(),
                    guard: None,
                })
                .collect(),
            proc,
        })
    }

    /// Allocates a `for`-comprehension where each receipt may carry an
    /// optional `where` guard. Yields `(binds, optional_guard)` pairs.
    pub fn alloc_for_with_guards<Rs, Bs>(&self, receipts: Rs, proc: AnnProc<'ast>) -> &Proc<'ast>
    where
        Rs: IntoIterator<Item = (Bs, Option<AnnProc<'ast>>)>,
        Bs: IntoIterator<Item = Bind<'ast>>,
    {
        self.arena.alloc(Proc::ForComprehension {
            receipts: receipts
                .into_iter()
                .map(|(bs, guard)| Receipt {
                    binds: bs.into_iter().collect(),
                    guard,
                })
                .collect(),
            proc,
        })
    }

    pub fn alloc_proc_var(&self, var: Var<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::ProcVar(var))
    }

    /// Allocates a `match` expression with no per-case guards. Cases are
    /// consumed in pattern/proc pairs. Use [`Self::alloc_match_with_guards`]
    /// when per-case `where` guards are present.
    pub fn alloc_match(&self, expression: AnnProc<'ast>, cases: &[AnnProc<'ast>]) -> &Proc<'ast> {
        self.arena.alloc(Proc::Match {
            expression,
            cases: cases
                .chunks_exact(2)
                .map(|pair| Case {
                    pattern: pair[0],
                    guard: None,
                    proc: pair[1],
                })
                .collect(),
        })
    }

    /// Allocates a `match` expression where each case may carry an optional
    /// `where` guard. Cases are yielded as `(pattern, optional_guard, proc)`.
    pub fn alloc_match_with_guards<I>(&self, expression: AnnProc<'ast>, cases: I) -> &Proc<'ast>
    where
        I: IntoIterator<Item = (AnnProc<'ast>, Option<AnnProc<'ast>>, AnnProc<'ast>)>,
    {
        self.arena.alloc(Proc::Match {
            expression,
            cases: cases
                .into_iter()
                .map(|(pattern, guard, proc)| Case {
                    pattern,
                    guard,
                    proc,
                })
                .collect(),
        })
    }

    pub fn alloc_bundle(&self, bundle_type: BundleType, proc: AnnProc<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::Bundle { bundle_type, proc })
    }

    pub fn alloc_let<Ls>(&self, bindings: Ls, body: AnnProc<'ast>, concurrent: bool) -> &Proc<'ast>
    where
        Ls: IntoIterator<Item = LetBinding<'ast>>,
    {
        self.arena.alloc(Proc::Let {
            bindings: bindings.into_iter().collect(),
            body,
            concurrent,
        })
    }

    pub fn alloc_new(&self, proc: AnnProc<'ast>, decls: Vec<NameDecl<'ast>>) -> &Proc<'ast> {
        self.arena.alloc(Proc::New { decls, proc })
    }

    pub fn alloc_contract(
        &self,
        name: Name<'ast>,
        formals: Names<'ast>,
        body: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Contract {
            name,
            formals,
            body,
        })
    }

    pub(crate) fn alloc_send_sync(
        &self,
        channel: Name<'ast>,
        messages: &[AnnProc<'ast>],
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::SendSync {
            channel,
            inputs: messages.to_vec(),
            cont: SyncSendCont::Empty,
        })
    }

    pub(crate) fn alloc_send_sync_with_cont(
        &self,
        channel: Name<'ast>,
        messages: &[AnnProc<'ast>],
        cont: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::SendSync {
            channel,
            inputs: messages.to_vec(),
            cont: SyncSendCont::NonEmpty(cont),
        })
    }

    pub fn alloc_eval(&self, name: Name<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::Eval { name })
    }

    pub fn alloc_signed_term(&self, proc: AnnProc<'ast>, sig: Signature<'ast>) -> &Proc<'ast> {
        self.alloc_signed_term_with_limit(proc, sig, None)
    }

    pub fn alloc_signed_term_with_limit(
        &self,
        proc: AnnProc<'ast>,
        sig: Signature<'ast>,
        limit: Option<u64>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::SignedTerm { proc, sig, limit })
    }

    pub fn alloc_token_stack(&self, stack: TokenStack<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::TokenStack { stack })
    }

    pub fn alloc_method(
        &self,
        name: Id<'ast>,
        receiver: AnnProc<'ast>,
        args: &[AnnProc<'ast>],
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Method {
            receiver,
            name,
            args: args.to_vec(),
        })
    }

    pub fn alloc_binary_exp(
        &self,
        op: BinaryExpOp,
        left: AnnProc<'ast>,
        right: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::BinaryExp { op, left, right })
    }

    pub fn alloc_unary_exp(&self, op: UnaryExpOp, arg: AnnProc<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::UnaryExp { op, arg })
    }

    pub fn alloc_var_ref(&self, kind: VarRefKind, var: Id<'ast>) -> &Proc<'ast> {
        self.arena.alloc(Proc::VarRef { kind, var })
    }

    /// Calculus of Constructions (Phase 1b): allocate a lambda abstraction.
    /// `params` are the surface binder identifiers; the body is normalized
    /// under a scope extended with those names (see
    /// `rholang::compiler::normalizer::processes::p_lambda_normalizer`).
    pub fn alloc_lambda(
        &self,
        params: &[(Id<'ast>, Option<AnnProc<'ast>>)],
        body: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Lambda {
            params: params.to_vec(),
            body,
        })
    }

    /// Calculus of Constructions (Phase 1b): allocate a function application.
    pub fn alloc_app(&self, fun: AnnProc<'ast>, args: &[AnnProc<'ast>]) -> &Proc<'ast> {
        self.arena.alloc(Proc::App {
            fun,
            args: args.to_vec(),
        })
    }

    /// Calculus of Constructions (Phase 2a): allocate a dependent function
    /// type `(x_0: A_0, …, x_{n-1}: A_{n-1}) -> B`. For non-dependent sugar
    /// `A -> B`, pass a single param with a synthetic `_` identifier.
    pub fn alloc_pi(
        &self,
        params: &[(Id<'ast>, AnnProc<'ast>)],
        codomain: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Pi {
            params: params.to_vec(),
            codomain,
        })
    }

    /// f1r3lang-with-monads Stage B: allocate a `foreach` comprehension
    /// `foreach ( b_0 <- m_0 & … & b_{n-1} <- m_{n-1} where c? )
    ///  yield ( yield_name ) body`.
    pub fn alloc_foreach(
        &self,
        binds: &[(Id<'ast>, AnnProc<'ast>)],
        where_cond: Option<AnnProc<'ast>>,
        yield_name: Id<'ast>,
        proc: AnnProc<'ast>,
    ) -> &Proc<'ast> {
        self.arena.alloc(Proc::Foreach {
            binds: binds.to_vec(),
            where_cond,
            yield_name,
            proc,
        })
    }

    pub fn alloc_str(&'ast self, s: &str) -> &'ast str {
        let allocated_string = self.string_arena.alloc(s.to_string());
        allocated_string.as_str()
    }

    #[allow(dead_code)]
    pub(crate) fn chain<G>(
        &'ast self,
        first: &'ast Proc<'ast>,
        mut generator: G,
    ) -> impl Iterator<Item = &'ast Proc<'ast>> + 'ast
    where
        G: FnMut(&'ast Proc<'ast>) -> Option<Proc<'ast>> + 'ast,
    {
        let mut last = first;

        std::iter::from_fn(move || {
            generator(last).map(|next| {
                last = self.arena.alloc(next);
                last
            })
        })
    }
}
