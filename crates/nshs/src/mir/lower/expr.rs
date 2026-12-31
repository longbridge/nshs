//! Expressions.

use super::{
    casts::intern_cast,
    layout::{elem_kind, mty, prim_kind},
    ops::{concat_operand, may_assign_local},
    place::PlaceRef,
    FnBuilder,
};
use crate::{
    diagnostics::names::method_field,
    hir,
    hir::{ExprKind, Place, Ty},
    mir::*,
};

impl<'a> FnBuilder<'a> {
    pub(super) fn expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let v = self.with_span(e.span, |this| this.expr_inner(e))?;
        // Arrays the runtime or the host made get their type where the
        // program receives them.
        if e.ty.elem().is_some()
            && !e.ty.is_union()
            && matches!(
                e.kind,
                ExprKind::Intrinsic { .. }
                    | ExprKind::CallHost { .. }
                    | ExprKind::CheckedCast(_)
                    | ExprKind::DictGet { .. }
                    | ExprKind::DictKeys { .. }
                    | ExprKind::Await { .. }
            )
        {
            let ty = self.tables.array_type_of(e.ty);
            self.with_span(e.span, |this| this.emit(Inst::ArrayTag { array: v, ty }));
        }
        Some(v)
    }

    fn expr_inner(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::Const(c) => Some(match c {
                hir::Const::F64(v) => self.konst(Const::F64(*v), MTy::F64),
                hir::Const::F32(v) => self.konst(Const::F32(*v), MTy::F32),
                hir::Const::I32(v) => self.konst(Const::I32(*v), MTy::I32),
                hir::Const::U8(v) => self.konst(Const::I32(*v as i32), MTy::I32),
                hir::Const::I64(v) => self.konst(Const::I64(*v), MTy::I64),
                hir::Const::Bool(v) => self.konst(Const::Bool(*v), MTy::Bool),
                hir::Const::Str(s) => {
                    let id = self.tables.intern(s);
                    self.konst(Const::Str(id), MTy::Str)
                }
                hir::Const::Null => self.konst(Const::Null, MTy::Ref),
                // (`undefined` typed as a number or boolean: the missing
                // value in that representation.)
                hir::Const::Undefined => match mty(e.ty) {
                    Some(t @ (MTy::F64 | MTy::Bool)) => self.missing(t),
                    _ => self.konst(Const::Undefined, MTy::Ref),
                },
            }),
            ExprKind::Load(Place::Local(l)) if !self.boxed[l.0 as usize] => {
                Some(self.locals[l.0 as usize])
            }
            // A `never` place (an element of `never[]`, the empty tuple):
            // the code is unreachable.
            ExprKind::Load(_) | ExprKind::Assign { .. } if mty(e.ty).is_none() => {
                if let ExprKind::Assign { value, .. } = &e.kind {
                    self.expr(value);
                }
                self.terminate(Terminator::Unreachable);
                self.after_jump();
                None
            }
            ExprKind::Load(place) => {
                let p = self.place_ref(place, e.ty);
                Some(self.load(&p))
            }
            ExprKind::Binary { .. }
            | ExprKind::Unary { .. }
            | ExprKind::Intrinsic { .. }
            | ExprKind::InstPrim { .. }
            | ExprKind::Math { .. }
            | ExprKind::Compare { .. }
            | ExprKind::Logical { .. }
            | ExprKind::Convert(..)
            | ExprKind::Concat(..)
            | ExprKind::TypeTest { .. }
            | ExprKind::TypeOf(..)
            | ExprKind::ValueEq { .. }
            | ExprKind::NonNull(..)
            | ExprKind::Impossible(..)
            | ExprKind::Deref { .. } => self.operator_expr(e),
            ExprKind::Assign { .. } | ExprKind::CompoundAssign { .. } | ExprKind::Update { .. } => {
                self.assign_expr(e)
            }
            ExprKind::Call { .. }
            | ExprKind::CallHost { .. }
            | ExprKind::New { .. }
            | ExprKind::CallVirtual { .. }
            | ExprKind::CallClosure { .. }
            | ExprKind::CallIface { .. } => self.call_expr(e),
            ExprKind::IfOpen {
                iface,
                open,
                closed,
            } => match self.prog.ifaces[iface.0 as usize].open {
                true => self.expr(open),
                false => self.expr(closed),
            },
            ExprKind::Cond { cond, then, else_ } => {
                let c = self.expr(cond).expect("condition value");
                let dst = ty.map(|t| self.new_var(t));
                let then_bb = self.new_block();
                let else_bb = self.new_block();
                let join = self.new_block();
                self.terminate(Terminator::Branch {
                    cond: c,
                    then: then_bb,
                    else_: else_bb,
                });
                for (bb, branch) in [(then_bb, then), (else_bb, else_)] {
                    self.switch_to(bb);
                    let v = self.expr(branch);
                    if let (Some(dst), Some(v)) = (dst, v) {
                        self.emit(Inst::Copy { dst, src: v });
                    }
                    self.jump(join);
                }
                self.switch_to(join);
                dst
            }
            ExprKind::StrLen(..)
            | ExprKind::StrCodePointStr { .. }
            | ExprKind::StrCharLen { .. }
            | ExprKind::ArrayLit(..)
            | ExprKind::ArrayLen(..)
            | ExprKind::ArrayPush { .. }
            | ExprKind::DictNew(..)
            | ExprKind::DictGet { .. }
            | ExprKind::DictSet { .. }
            | ExprKind::DictDelete { .. }
            | ExprKind::DictHas { .. }
            | ExprKind::DictKeys { .. }
            | ExprKind::ArrayPop(..)
            | ExprKind::StrIndex { .. } => self.collection_expr(e),
            ExprKind::InstanceOf { .. }
            | ExprKind::Closure { .. }
            | ExprKind::BoxOf(..)
            | ExprKind::BoxValue(..)
            | ExprKind::CheckedCast(..)
            | ExprKind::UnboxValue(..)
            | ExprKind::CaptureBoxOf(..)
            | ExprKind::CaptureCellOf(..)
            | ExprKind::CellLet { .. }
            | ExprKind::NewCell(..)
            | ExprKind::ObjectLit { .. } => self.object_expr(e),
            ExprKind::Seq { stmts, value } => {
                self.stmts(stmts);
                self.expr(value)
            }
            ExprKind::Await { .. } | ExprKind::Yield { .. } => {
                unreachable!("`await` / `yield` are rewritten by the checker")
            }
        }
    }

    /// Lowers an operator expression: arithmetic, comparison, logic, conversion
    /// or type test.
    fn operator_expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::Binary { op, lhs, rhs } => {
                let vs = self.operands(&[lhs, rhs]);
                Some(self.binary(*op, e.ty, vs[0], vs[1]))
            }
            ExprKind::Unary { op, expr } => {
                let v = self.expr(expr).expect("operand value");
                Some(self.unary(*op, e.ty, v))
            }
            ExprKind::InstPrim { op, args } => Some(self.inst_prim(*op, args)),
            ExprKind::Intrinsic { op, args } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let args = self.operands(&refs);
                self.check_runtime_args(&refs, &args);
                let dst = ty.map(|t| self.new_var(t));
                self.emit(Inst::Intrinsic { dst, op: *op, args });
                dst
            }
            ExprKind::Math { op, args } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let vs = self.operands(&refs);
                let a = match vs.first() {
                    Some(v) => *v,
                    None => self.konst(Const::F64(0.0), MTy::F64),
                };
                let b = vs.get(1).copied().unwrap_or(a);
                let dst = self.new_var(MTy::F64);
                self.emit(Inst::Math { dst, op: *op, a, b });
                Some(dst)
            }
            ExprKind::Compare { op, lhs, rhs } => {
                let vs = self.operands(&[lhs, rhs]);
                let dst = self.new_var(MTy::Bool);
                let op = match op {
                    hir::CmpOp::Eq => CmpOp::Eq,
                    hir::CmpOp::Ne => CmpOp::Ne,
                    hir::CmpOp::Lt => CmpOp::Lt,
                    hir::CmpOp::Le => CmpOp::Le,
                    hir::CmpOp::Gt => CmpOp::Gt,
                    hir::CmpOp::Ge => CmpOp::Ge,
                };
                self.emit(Inst::Compare {
                    dst,
                    op,
                    ty: mty(lhs.ty).expect("comparable"),
                    lhs: vs[0],
                    rhs: vs[1],
                });
                Some(dst)
            }
            ExprKind::Logical { and, lhs, rhs } => {
                let dst = self.new_var(MTy::Bool);
                let l = self.expr(lhs).expect("operand value");
                self.emit(Inst::Copy { dst, src: l });
                let rhs_bb = self.new_block();
                let join = self.new_block();
                let (then, else_) = if *and { (rhs_bb, join) } else { (join, rhs_bb) };
                self.terminate(Terminator::Branch {
                    cond: l,
                    then,
                    else_,
                });
                self.switch_to(rhs_bb);
                let r = self.expr(rhs).expect("operand value");
                self.emit(Inst::Copy { dst, src: r });
                self.jump(join);
                self.switch_to(join);
                Some(dst)
            }
            ExprKind::Convert(inner) => {
                let v = self.expr(inner).expect("operand value");
                Some(self.convert(inner.ty, e.ty, v))
            }
            ExprKind::Concat(parts) => {
                // Numbers and booleans are formatted by the concatenation
                // itself, without a temporary string each.
                let fuse = parts.len() <= crate::mir::MAX_MIXED_CONCAT;
                let refs: Vec<&hir::Expr> = parts
                    .iter()
                    .map(|p| if fuse { concat_operand(p) } else { p })
                    .collect();
                let parts = self.operands(&refs);
                let dst = self.new_var(MTy::Str);
                self.emit(Inst::Concat { dst, parts });
                Some(dst)
            }
            ExprKind::TypeTest { expr, test } => {
                let src = self.expr(expr).expect("tested value");
                let dst = self.new_var(MTy::Bool);
                let test = match *test {
                    hir::TypeTest::Null => TypeTest::Null,
                    hir::TypeTest::Undefined => TypeTest::Undefined,
                    hir::TypeTest::Nullish => TypeTest::Nullish,
                    hir::TypeTest::Prim(t) => TypeTest::Prim(prim_kind(t)),
                    hir::TypeTest::Number => TypeTest::Number,
                    hir::TypeTest::Str => TypeTest::Str,
                    hir::TypeTest::Array => TypeTest::Array,
                    hir::TypeTest::RefArray => TypeTest::RefArray,
                    hir::TypeTest::PrimArray(t) => TypeTest::PrimArray(prim_kind(t)),
                    hir::TypeTest::Function => TypeTest::Function,
                    hir::TypeTest::TypeOf(t) => TypeTest::TypeOf(t),
                    hir::TypeTest::FnType(t) => TypeTest::FnType(self.tables.fn_type(t)),
                    hir::TypeTest::Class(c) | hir::TypeTest::Instance(c) => TypeTest::Class(c.0),
                    hir::TypeTest::Object => TypeTest::Object,
                    hir::TypeTest::Iface(i) => TypeTest::Iface(i.0),
                };
                self.emit(Inst::TypeTest { dst, src, test });
                Some(dst)
            }
            ExprKind::TypeOf(inner) => {
                let src = self.expr(inner).expect("value");
                let dst = self.new_var(MTy::Str);
                self.emit(Inst::TypeOf { dst, src });
                Some(dst)
            }
            ExprKind::ValueEq { lhs, rhs, equal } => {
                let vs = self.operands(&[lhs, rhs]);
                let dst = self.new_var(MTy::Bool);
                let is_nullish = |e: &hir::Expr| {
                    matches!(
                        e.kind,
                        ExprKind::Const(hir::Const::Null | hir::Const::Undefined)
                    )
                };
                // (Functions all compared as objects.)
                let functions = lhs.ty.signature().is_some()
                    && (self.prog.closures.iter())
                        .all(|(_, c)| c.identity == hir::FnIdentity::Object);
                if is_nullish(lhs) || is_nullish(rhs) || functions {
                    // `null` and `undefined` are each one constant: compare
                    // references.
                    self.emit(Inst::Compare {
                        dst,
                        op: if *equal { CmpOp::Eq } else { CmpOp::Ne },
                        ty: MTy::Ref,
                        lhs: vs[0],
                        rhs: vs[1],
                    });
                    return Some(dst);
                }
                self.emit(Inst::ValueEq {
                    dst,
                    lhs: vs[0],
                    rhs: vs[1],
                    equal: *equal,
                });
                Some(dst)
            }
            // As in TypeScript, `x!` only changes the static type: a later
            // use of the value as an object fails if it is `null`.
            ExprKind::NonNull(inner) | ExprKind::Impossible(inner) => self.expr(inner),
            ExprKind::Deref { expr, access } => {
                // (No value, or not a reference: unreachable code.)
                let src = self.expr(expr)?;
                if !self.vars[src.0 as usize].is_ref() {
                    return Some(src);
                }
                let (op, name) = match access {
                    hir::Access::Read(n) => (NullOp::Read, n),
                    hir::Access::Write(n) => (NullOp::Write, n),
                    hir::Access::Call(n) => (NullOp::Call, n),
                };
                let key = NullKey::Name(self.tables.intern(name));
                self.emit(Inst::CheckNonNull { src, op, key });
                Some(src)
            }
            _ => unreachable!("not an operator expression"),
        }
    }

    /// Lowers an assignment, compound assignment or update to a place of a
    /// value type.
    fn assign_expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::Assign { place, value } => {
                let p = self.place_ref(place, e.ty);
                let Some(v) = self.expr(value) else {
                    // (`x = fail()`: it does not return.)
                    assert_eq!(value.ty, Ty::Never, "assigned value");
                    self.terminate(Terminator::Unreachable);
                    self.after_jump();
                    return None;
                };
                self.note_written(&p);
                self.store(&p, v);
                Some(v)
            }
            ExprKind::CompoundAssign { place, op, value } => {
                let p = self.place_ref(place, e.ty);
                let mut old = self.load(&p);
                if matches!(p, PlaceRef::Local(_)) && may_assign_local(value) {
                    let copy = self.new_var(self.vars[old.0 as usize]);
                    self.emit(Inst::Copy {
                        dst: copy,
                        src: old,
                    });
                    old = copy;
                }
                let value = match op {
                    hir::CompoundOp::Concat => concat_operand(value),
                    _ => value,
                };
                let v = self.expr(value).expect("operand value");
                let new = match op {
                    hir::CompoundOp::Arith(op) => self.binary(*op, e.ty, old, v),
                    hir::CompoundOp::Concat => {
                        let dst = self.new_var(MTy::Str);
                        self.emit(Inst::Concat {
                            dst,
                            parts: vec![old, v],
                        });
                        dst
                    }
                };
                self.store(&p, new);
                Some(new)
            }
            ExprKind::Update {
                place,
                increment,
                prefix,
            } => {
                let m = ty.expect("numeric");
                let p = self.place_ref(place, e.ty);
                let loaded = self.load(&p);
                let old = if matches!(p, PlaceRef::Local(_)) && !*prefix {
                    let copy = self.new_var(m);
                    self.emit(Inst::Copy {
                        dst: copy,
                        src: loaded,
                    });
                    copy
                } else {
                    loaded
                };
                let one = match e.ty.repr() {
                    Ty::F64 => self.konst(Const::F64(1.0), m),
                    Ty::F32 => self.konst(Const::F32(1.0), m),
                    Ty::I64 => self.konst(Const::I64(1), m),
                    _ => self.konst(Const::I32(1), m),
                };
                let op = if *increment {
                    hir::BinOp::Add
                } else {
                    hir::BinOp::Sub
                };
                let new = self.binary(op, e.ty, old, one);
                self.store(&p, new);
                Some(if *prefix { new } else { old })
            }
            _ => unreachable!("not an assignment"),
        }
    }

    /// `array`, or when it is an array of numbers or booleans a copy of it
    /// as an `any[]`.
    fn boxed_array(&mut self, array: Var) -> Var {
        let Some(fns) = self.prog.views else {
            return array;
        };
        let dst = self.new_var(MTy::Ref);
        self.emit(Inst::Copy { dst, src: array });
        let join = self.new_block();
        for kind in [PrimKind::F64, PrimKind::Bool] {
            let cond = self.new_var(MTy::Bool);
            self.emit(Inst::TypeTest {
                dst: cond,
                src: array,
                test: TypeTest::PrimArray(kind),
            });
            let (then, else_) = (self.new_block(), self.new_block());
            self.terminate(Terminator::Branch { cond, then, else_ });
            self.switch_to(then);
            self.call(Some(dst), FuncId(fns.boxed.0), vec![array]);
            self.jump(join);
            self.switch_to(else_);
        }
        self.jump(join);
        self.switch_to(join);
        dst
    }

    /// Calls `func` directly. (A `never` parameter holds an `any` value, see
    /// [`Self::copy_to_local`]: so is what is passed for it.)
    pub(super) fn call(&mut self, dst: Option<Var>, func: FuncId, mut args: Vec<Var>) {
        let callee = &self.prog.funcs[func.0 as usize];
        for (arg, p) in args.iter_mut().zip(&callee.params) {
            let never = mty(callee.locals[p.0 as usize].ty).is_none();
            if never && !self.vars[arg.0 as usize].is_ref() {
                *arg = self.konst(Const::Undefined, MTy::Ref);
            }
        }
        self.emit(Inst::Call { dst, func, args });
    }

    /// Lowers a call: direct, host, virtual, closure, interface or constructor
    /// call.
    fn call_expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::Call { func, args } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let args = self.operands(&refs);
                let dst = ty.map(|t| self.new_var(t));
                self.call(dst, FuncId(func.0), args);
                dst
            }
            // A host function bound to a backend primitive is that
            // primitive (`HostSig::prim`).
            ExprKind::CallHost { host, args }
                if self.prog.hosts[host.0 as usize].prim.is_some() =>
            {
                let kind = match self.prog.hosts[host.0 as usize].prim.expect("guarded") {
                    hir::Prim::Math(op) => ExprKind::Math {
                        op,
                        args: args.clone(),
                    },
                    hir::Prim::Intrinsic(op) => ExprKind::Intrinsic {
                        op,
                        args: args.clone(),
                    },
                    hir::Prim::Inst(op) => return Some(self.inst_prim(op, args)),
                    // Only bound through declared generic functions, whose
                    // bodies the checker replaces with the constant.
                    hir::Prim::TypeOf | hir::Prim::Operator => {
                        unreachable!("type reflection or operator outside a declared function")
                    }
                };
                let prim = hir::Expr {
                    kind,
                    ty: e.ty,
                    span: e.span,
                };
                self.expr(&prim)
            }
            ExprKind::CallHost { host, args } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let mut args = self.operands(&refs);
                for (arg, e) in args.iter_mut().zip(&refs) {
                    if e.ty.members().into_iter().any(|t| self.is_view(t)) {
                        *arg = self.boxed_array(*arg);
                    }
                }
                self.check_runtime_args(&refs, &args);
                let dst = ty.map(|t| self.new_var(t));
                self.emit(Inst::CallHost {
                    dst,
                    host: host.0,
                    args,
                });
                dst
            }
            ExprKind::New { class, ctor, args } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let mut vs = self.operands(&refs);
                let dst = self.new_var(MTy::Ref);
                let fields = &self.prog.classes[class.0 as usize].fields;
                let own = (0..).zip(fields).filter(|(_, f)| !f.declared);
                let own = own.map(|(i, _)| i).collect();
                let own = self.tables.own_list(own, fields.len() as u32);
                self.emit(Inst::NewObject {
                    dst,
                    class: class.0,
                    own,
                });
                vs.insert(0, dst);
                self.call(None, FuncId(ctor.0), vs);
                Some(dst)
            }
            ExprKind::CallVirtual { slot, args } => {
                let target = self.devirtualize(args[0].ty, *slot);
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let args = self.operands(&refs);
                let name = self.method_name(refs[0].ty, *slot);
                self.deref_named(args[0], NullOp::Read, &name);
                let dst = ty.map(|t| self.new_var(t));
                match target {
                    Some(func) => self.call(dst, func, args),
                    None => self.emit(Inst::CallVirtual {
                        dst,
                        slot: *slot,
                        args,
                    }),
                }
                dst
            }
            ExprKind::CallClosure { callee, args } => {
                let mut refs: Vec<&hir::Expr> = vec![callee];
                refs.extend(args.iter());
                let args = self.operands(&refs);
                let dst = ty.map(|t| self.new_var(t));
                self.emit(Inst::CallClosure { dst, args });
                dst
            }
            ExprKind::CallIface {
                iface,
                method,
                args,
            } => {
                let refs: Vec<&hir::Expr> = args.iter().collect();
                let args = self.operands(&refs);
                let name = self.prog.ifaces[iface.0 as usize].methods[*method as usize].clone();
                self.deref_named(args[0], NullOp::Read, &name);
                let dst = ty.map(|t| self.new_var(t));
                self.emit(Inst::CallIface {
                    dst,
                    iface: iface.0,
                    method: *method,
                    args,
                });
                dst
            }
            _ => unreachable!("not a call"),
        }
    }

    /// Lowers a string, array or dictionary operation.
    fn collection_expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::StrLen(s) => Some(self.str_len(s)),
            ExprKind::StrCodePointStr { string, index } => {
                let vs = self.operands(&[string, index]);
                let dst = self.new_var(MTy::Str);
                self.emit(Inst::StrCodePointStr {
                    dst,
                    string: vs[0],
                    index: vs[1],
                });
                Some(dst)
            }
            ExprKind::StrCharLen { string, index } => {
                let vs = self.operands(&[string, index]);
                let dst = self.new_var(MTy::I32);
                self.emit(Inst::StrCharLen {
                    dst,
                    string: vs[0],
                    index: vs[1],
                });
                Some(dst)
            }
            ExprKind::ArrayLit(items) => {
                let refs: Vec<&hir::Expr> = items.iter().collect();
                let items = self.operands(&refs);
                let dst = self.new_var(MTy::Ref);
                let elem = elem_kind(e.ty.elem().expect("array type"));
                let ty = self.tables.array_type_of(e.ty);
                self.emit(Inst::ArrayNew {
                    dst,
                    elem,
                    items,
                    ty,
                });
                Some(dst)
            }
            ExprKind::ArrayLen(a) => {
                let array = self.expr(a).expect("array value");
                self.deref_named(array, NullOp::Read, "length");
                let dst = self.new_var(MTy::I32);
                self.emit(Inst::ArrayLen { dst, array });
                Some(dst)
            }
            ExprKind::ArrayPush { array, values } => {
                let elem = elem_kind(array.ty.elem().expect("array type"));
                let mut refs: Vec<&hir::Expr> = vec![array];
                refs.extend(values.iter());
                let vs = self.operands(&refs);
                self.deref_named(vs[0], NullOp::Read, "push");
                let len = self.new_var(MTy::I32);
                if vs.len() == 1 {
                    self.emit(Inst::ArrayLen {
                        dst: len,
                        array: vs[0],
                    });
                }
                let check = self.store_check(array.ty);
                let ty = self.tables.array_type_of(array.ty);
                let (view, array) = (self.is_view(array.ty), vs[0]);
                for &v in &vs[1..] {
                    let index = self.new_var(MTy::I32);
                    let stored = match check {
                        Some(_) => self.new_var(self.vars[v.0 as usize]),
                        None => v,
                    };
                    let check = check.map(|ty| {
                        let value = v;
                        let len = Inst::ArrayLen { dst: index, array };
                        let check = Inst::ArrayStoreCheck {
                            dst: stored,
                            array,
                            index,
                            value,
                            ty,
                        };
                        [len, check]
                    });
                    let push = Inst::ArrayPush {
                        dst: Some(len),
                        array,
                        value: stored,
                        elem,
                        ty,
                    };
                    self.view(view, array, None, (check, push), |this, fns| {
                        this.call(None, FuncId(fns.push.0), vec![array, v]);
                        this.emit(Inst::ArrayLen { dst: len, array });
                    });
                }
                Some(len)
            }
            ExprKind::DictNew(entries) => {
                let refs: Vec<&hir::Expr> = entries.iter().map(|(_, v)| v).collect();
                let values = self.operands(&refs);
                let list: Vec<StrId> = entries.iter().map(|(k, _)| self.tables.intern(k)).collect();
                self.tables.key_lists.push(list);
                let keys = self.tables.key_lists.len() as u32 - 1;
                let (elem, ty) = self.dict_values(e.ty);
                let dst = self.new_var(MTy::Ref);
                self.emit(Inst::DictNew {
                    dst,
                    elem,
                    ty,
                    keys,
                    values,
                });
                Some(dst)
            }
            ExprKind::DictGet { dict, key, by_name } => {
                let test = self.dict_of(dict.ty);
                let vs = self.operands(&[dict, key]);
                let dst = self.new_var(MTy::Ref);
                let (dict, key) = (vs[0], vs[1]);
                let get = Inst::DictGet { dst, dict, key };
                self.dictionary(dict, test, get, *by_name, Some(dst), vs);
                Some(dst)
            }
            ExprKind::DictSet {
                dict,
                key,
                value,
                by_name,
            } => {
                let test = self.dict_of(dict.ty);
                let vs = self.operands(&[dict, key, value]);
                let (dict, key, value) = (vs[0], vs[1], vs[2]);
                let set = Inst::DictSet { dict, key, value };
                self.dictionary(dict, test, set, *by_name, None, vs);
                Some(value)
            }
            ExprKind::DictDelete { dict, key, by_name } => {
                let vs = self.operands(&[dict, key]);
                let dst = self.new_var(MTy::Bool);
                let (dict, key) = (vs[0], vs[1]);
                let delete = Inst::DictDelete { dst, dict, key };
                self.dictionary(dict, TypeTest::Dict, delete, *by_name, Some(dst), vs);
                Some(dst)
            }
            ExprKind::DictHas { dict, key, by_name } => {
                let vs = self.operands(&[dict, key]);
                let dst = self.new_var(MTy::Bool);
                let (dict, key) = (vs[0], vs[1]);
                let has = Inst::DictHas { dst, dict, key };
                self.dictionary(dict, TypeTest::Dict, has, *by_name, Some(dst), vs);
                Some(dst)
            }
            ExprKind::DictKeys { dict, by_name } => {
                let dict = self.expr(dict).expect("dictionary");
                let dst = self.new_var(MTy::Ref);
                let keys = Inst::DictKeys { dst, dict };
                self.dictionary(dict, TypeTest::Dict, keys, *by_name, Some(dst), vec![dict]);
                Some(dst)
            }
            ExprKind::ArrayPop(a) => {
                let elem = elem_kind(a.ty.elem().expect("array type"));
                let array = self.expr(a).expect("array value");
                self.deref_named(array, NullOp::Read, "pop");
                let dst = self.new_var(ty.expect("element value"));
                let pop = Inst::ArrayPop { dst, array, elem };
                self.view(self.is_view(a.ty), array, None, pop, |this, fns| {
                    this.call(Some(dst), FuncId(fns.pop.0), vec![array]);
                });
                Some(dst)
            }
            ExprKind::StrIndex { string, index } => {
                let vs = self.operands(&[string, index]);
                self.emit(Inst::CheckNonNull {
                    src: vs[0],
                    op: NullOp::Read,
                    key: NullKey::Index(vs[1]),
                });
                let dst = self.new_var(MTy::Str);
                self.emit(Inst::StrIndex {
                    dst,
                    string: vs[0],
                    index: vs[1],
                });
                Some(dst)
            }
            _ => unreachable!("not a string, array or dictionary operation"),
        }
    }

    /// Before the closure of `func` is made, a method of the object in
    /// `captures` used as a value: when that is an object literal of the
    /// class's type, `dst` is the function it was written with, `undefined`
    /// if it lacks it. (One of another type is converted when called: the
    /// closure does that.) The block after both, if there is any such
    /// literal.
    fn literal_function(
        &mut self,
        func: hir::FuncId,
        ty: Ty,
        captures: &[Var],
        dst: Var,
    ) -> Option<BlockId> {
        if self.tables.literal_classes.is_empty() {
            return None;
        }
        let prog = self.prog;
        let (class, name) = prog.bound_methods.get(&func)?;
        let hidden = method_field(name);
        let mut join = None;
        for literal in self.literals_of(*class) {
            let fields = &prog.classes[literal.0 as usize].fields;
            let at = |n: &str| fields.iter().position(|f| f.name == n);
            let Some(at) = at(&hidden).or_else(|| at(name)) else {
                continue;
            };
            let (have, want) = (fields[at].ty.non_null(), ty.non_null());
            let typed = have.signature().is_some()
                && want.signature().is_some()
                && self.tables.fn_type(have) == self.tables.fn_type(want);
            let object = captures[0];
            let is_literal = self.new_var(MTy::Bool);
            self.emit(Inst::InstanceOf {
                dst: is_literal,
                object,
                class: literal.0,
            });
            let (read, other, found) = (self.new_block(), self.new_block(), self.new_block());
            self.terminate(Terminator::Branch {
                cond: is_literal,
                then: read,
                else_: other,
            });
            self.switch_to(read);
            let (offset, elem) = self.classes[literal.0 as usize].fields[at];
            let function = self.new_var(MTy::Ref);
            self.emit(Inst::FieldGet {
                dst: function,
                object,
                offset,
                elem,
                class: literal.0,
            });
            if typed {
                self.jump(found);
            } else {
                let lacks = self.new_var(MTy::Bool);
                self.emit(Inst::TypeTest {
                    dst: lacks,
                    src: function,
                    test: TypeTest::Nullish,
                });
                self.terminate(Terminator::Branch {
                    cond: lacks,
                    then: found,
                    else_: other,
                });
            }
            self.switch_to(found);
            self.emit(Inst::Copy { dst, src: function });
            let join = *join.get_or_insert_with(|| self.new_block());
            self.jump(join);
            self.switch_to(other);
        }
        join
    }

    /// Lowers an object, closure, box or capture-cell expression.
    fn object_expr(&mut self, e: &hir::Expr) -> Option<Var> {
        let ty = mty(e.ty);
        match &e.kind {
            ExprKind::InstanceOf { expr, class } => {
                let object = self.expr(expr).expect("object value");
                let dst = self.new_var(MTy::Bool);
                self.emit(Inst::InstanceOf {
                    dst,
                    object,
                    class: class.0,
                });
                // (Not the object literals of the class's type.)
                for class in self.literals_of(*class) {
                    let (literal, no) = (self.new_var(MTy::Bool), self.new_block());
                    self.emit(Inst::InstanceOf {
                        dst: literal,
                        object,
                        class: class.0,
                    });
                    let join = self.new_block();
                    self.terminate(Terminator::Branch {
                        cond: literal,
                        then: no,
                        else_: join,
                    });
                    self.switch_to(no);
                    let value = Const::Bool(false);
                    self.emit(Inst::Const { dst, value });
                    self.terminate(Terminator::Jump(join));
                    self.switch_to(join);
                }
                Some(dst)
            }
            ExprKind::Closure { func, captures } => {
                if e.ty.non_null().has_rest() {
                    self.tables.rest_funcs.push(func.0);
                }
                let fns = e.ty.flat().members().into_iter();
                for t in fns.filter(|t| t.signature().is_some() && !t.is_structural()) {
                    let t = self.tables.fn_type(t);
                    self.tables.closure_types.push((func.0, t));
                }
                let refs: Vec<&hir::Expr> = captures.iter().collect();
                let captures = self.operands(&refs);
                let dst = self.new_var(MTy::Ref);
                let join = self.literal_function(*func, e.ty, &captures, dst);
                self.emit(Inst::NewClosure {
                    dst,
                    func: FuncId(func.0),
                    captures,
                });
                if let Some(join) = join {
                    self.jump(join);
                    self.switch_to(join);
                }
                Some(dst)
            }
            ExprKind::BoxOf(l) => Some(self.locals[l.0 as usize]),
            ExprKind::BoxValue(inner) => {
                // (A `void` value, `return nothing()` for `void | (() =>
                // void)`: `undefined`.)
                let Some(src) = self.expr(inner) else {
                    return Some(self.konst(Const::Undefined, MTy::Ref));
                };
                let dst = self.new_var(MTy::Ref);
                self.emit(Inst::BoxPrim {
                    dst,
                    kind: prim_kind(inner.ty),
                    src,
                });
                Some(dst)
            }
            ExprKind::CheckedCast(inner) => {
                let src = self.expr(inner).expect("any value");
                let t = self.cast_target(e.ty);
                let target = intern_cast(&mut self.tables.casts, t);
                let dst = self.new_var(mty(e.ty).expect("cast target"));
                self.emit(Inst::CheckedCast { dst, src, target });
                Some(dst)
            }
            ExprKind::UnboxValue(inner) => {
                let src = self.expr(inner).expect("union value");
                let dst = self.new_var(ty.expect("unboxed value"));
                self.emit(Inst::UnboxPrim { dst, src });
                Some(dst)
            }
            ExprKind::CaptureBoxOf(i) => {
                let dst = self.new_var(MTy::Ref);
                self.emit(Inst::CaptureGet {
                    dst,
                    env: Var(0),
                    index: *i,
                });
                Some(dst)
            }
            ExprKind::CaptureCellOf(i) => Some(self.cell_box(*i)),
            ExprKind::CellLet { index, value } => {
                let v = self.expr(value).expect("value");
                let is_ref = self.vars[v.0 as usize].is_ref();
                let fresh = self.new_var(MTy::Ref);
                self.emit(Inst::BoxNew { dst: fresh, is_ref });
                self.emit(Inst::BoxSet {
                    boxed: fresh,
                    value: v,
                });
                let cell = self.new_var(MTy::Ref);
                self.emit(Inst::CaptureGet {
                    dst: cell,
                    env: Var(0),
                    index: *index,
                });
                self.emit(Inst::BoxSet {
                    boxed: cell,
                    value: fresh,
                });
                None
            }
            ExprKind::NewCell(l) => {
                let cell = self.new_var(MTy::Ref);
                self.emit(Inst::BoxNew {
                    dst: cell,
                    is_ref: true,
                });
                self.emit(Inst::BoxSet {
                    boxed: cell,
                    value: self.locals[l.0 as usize],
                });
                Some(cell)
            }
            ExprKind::ObjectLit { class, fields, own } => {
                let refs: Vec<&hir::Expr> = fields.iter().map(|(_, e)| e).collect();
                let vs = self.operands(&refs);
                if let Some(arr) = self.tuple_class_array(class.0) {
                    // A tuple stored as an array: its elements in order.
                    let elem_ty = arr.elem().expect("array type");
                    let vs = (fields.iter().zip(vs)).map(|((_, e), v)| {
                        match elem_ty.is_reference() && !e.ty.is_reference() {
                            true => self.box_prim(prim_kind(e.ty), v),
                            false => v,
                        }
                    });
                    let vs: Vec<Var> = vs.collect();
                    let c = &self.prog.classes[class.0 as usize];
                    let mut items: Vec<(usize, Var)> = fields
                        .iter()
                        .zip(vs)
                        .map(|((field, _), v)| {
                            let name = &c.fields[*field as usize].name;
                            (name.parse().expect("tuple field"), v)
                        })
                        .collect();
                    items.sort_by_key(|(i, _)| *i);
                    let dst = self.new_var(MTy::Ref);
                    let elem = elem_kind(elem_ty);
                    let shape = c.tuple.expect("a tuple's class");
                    let ty = self.tables.array_type_of(shape);
                    self.emit(Inst::ArrayNew {
                        dst,
                        elem,
                        items: items.into_iter().map(|(_, v)| v).collect(),
                        ty,
                    });
                    return Some(dst);
                }
                let dst = self.new_var(MTy::Ref);
                let n_fields = self.classes[class.0 as usize].fields.len() as u32;
                let own = self.tables.own_list(own.clone(), n_fields);
                self.emit(Inst::NewObject {
                    dst,
                    class: class.0,
                    own,
                });
                for ((field, _), v) in fields.iter().zip(vs) {
                    let (offset, elem) = self.classes[class.0 as usize].fields[*field as usize];
                    self.emit(Inst::FieldSet {
                        object: dst,
                        offset,
                        value: v,
                        elem,
                        class: class.0,
                    });
                }
                Some(dst)
            }
            _ => unreachable!("not an object, closure or cell expression"),
        }
    }

    /// Checks the arguments of a runtime or host function whose static
    /// types are references that are not `null` or `undefined`: the
    /// function reads them (a string's units, an array's elements).
    fn check_runtime_args(&mut self, exprs: &[&hir::Expr], args: &[Var]) {
        for (e, &v) in exprs.iter().zip(args) {
            if e.ty.is_reference() && !e.ty.is_nullable() && !e.ty.is_dynamic() {
                self.emit(Inst::CheckNonNull {
                    src: v,
                    op: NullOp::Use,
                    key: NullKey::None,
                });
            }
        }
    }

    /// The function in vtable slot `slot` of every object of static type
    /// `recv`, when they all have the same: no subclass overrides it, or
    /// the class is abstract and has one implementation. (The call is then
    /// direct, and the function may be inlined.)
    fn devirtualize(&self, recv: Ty, slot: u32) -> Option<FuncId> {
        let c = self.index.of_type(recv.non_null().without_ext())?;
        let method = |c: u32| self.classes[c as usize].vtable.get(slot as usize);
        let found = std::cell::Cell::new(None);
        let same = |c: u32| {
            // (No object is of an abstract class.)
            if self.prog.classes[c as usize].is_abstract {
                return true;
            }
            let f = method(c);
            f.is_some() && found.replace(f).is_none_or(|other| Some(other) == f)
        };
        let same = same(c) && self.index.all_subclasses(c, &same);
        same.then(|| found.get().or(method(c)).copied())?
    }

    /// The name of the method in vtable slot `slot` of the class of `recv`.
    fn method_name(&self, recv: Ty, slot: u32) -> String {
        let name = self
            .index
            .of_type(recv.non_null().without_ext())
            .and_then(|c| self.prog.classes[c as usize].vtable.get(slot as usize))
            .map(|f| self.prog.func(*f).name.as_str())
            .unwrap_or("");
        crate::diagnostics::names::own_part(name).to_string()
    }
}
