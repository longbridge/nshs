//! The static members of a class declared in a function or block: each run of
//! that has its own, so they are the members of an object, a variable next to
//! the class (see `locals` for how what refers to them finds it).
//!
//! A class that extends another inherits its static members as in
//! JavaScript: a method is called with `this` the class it is called on (it
//! is copied), and a field is that of the class extended until it is set
//! ([`own_when_set`], also used for the classes of a module).

use std::collections::HashSet;

use super::{
    class::{name_this, named, run},
    Lowerer,
};
use crate::{
    diagnostics::{
        names::{getter, own_version, setter, MemberName},
        Span,
    },
    syntax::{
        ast::*,
        visit::{walk_expr, VisitMut},
    },
};

/// The class of the object in one of its members, until the member is given
/// to a class ([`OfClass`]).
pub(super) const CLASS: &str = "#static class";

/// Method `name` of the class with object `owner` in the object of a class
/// that extends it and has one of its own, for `super.name`.
pub(super) fn inherited(owner: &str, name: &str) -> String {
    format!("{owner} {name}")
}

/// The static members of a class, for the classes that extend it.
pub(super) struct StaticSet {
    fields: Vec<Field>,
    /// Those it has, also inherited.
    methods: Vec<MethodDecl>,
}

struct Field {
    name: String,
    readonly: bool,
}

/// Gives static members to class `.0`.
struct OfClass<'a>(&'a str);

impl VisitMut for OfClass<'_> {
    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Ident(name)
        | ExprKind::New { class: name, .. }
        | ExprKind::InstanceOf { class: name, .. } = &mut e.kind
        {
            if name.name == CLASS {
                name.name = self.0.to_string();
            }
        }
        walk_expr(self, e);
    }
}

/// The names of the members `this.name`.
struct MembersOfThis(Vec<String>);

impl VisitMut for MembersOfThis {
    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Member {
            object, property, ..
        } = &e.kind
        {
            if matches!(object.kind, ExprKind::This) {
                self.0.push(property.name.clone());
            }
        }
        walk_expr(self, e);
    }
}

/// The property that member `name` is, or is an accessor of.
fn property(name: &str) -> &str {
    name.accessor_of().unwrap_or(name)
}

/// Static field `name` of a class that inherits it: what `inherited` gives
/// until it is set, then its own. As members of `object`, which has them.
/// (Their types are inferred.)
pub fn own_when_set(
    name: &str,
    readonly: bool,
    inherited: Expr,
    object: &ExprKind,
    is_static: bool,
) -> (Vec<FieldDecl>, Vec<MethodDecl>) {
    let span = inherited.span;
    let expr = |kind| Expr { kind, span };
    let ident = |name: &str| Ident {
        name: name.to_string(),
        span,
    };
    let member = |name: &str| {
        expr(ExprKind::Member {
            object: Box::new(expr(object.clone())),
            property: ident(name),
            optional: false,
        })
    };
    let (own, is_set) = (own_version(name), format!("#set {name}"));
    let method = |name: String, params, stmts: Vec<StmtKind>| MethodDecl {
        name: ident(&name),
        type_params: Vec::new(),
        params,
        ret: None,
        overloads: Vec::new(),
        body: Some(Block {
            stmts: stmts
                .into_iter()
                .map(|kind| Stmt { kind, span })
                .collect::<Vec<_>>()
                .into(),
            span,
        }),
        is_static,
        access: Access::Public,
        generator: false,
        is_async: false,
        static_this: false,
        decorators: Vec::new(),
        span,
    };
    if readonly {
        // (Of its literal type.)
        let value = expr(ExprKind::ConstAssert(Box::new(inherited)));
        let body = vec![StmtKind::Return(Some(value))];
        return (Vec::new(), vec![method(getter(name), Vec::new(), body)]);
    }
    let value = ExprKind::Cond {
        cond: Box::new(member(&is_set)),
        then: Box::new(member(&own)),
        else_: Box::new(inherited.clone()),
    };
    let get = vec![StmtKind::Return(Some(expr(value)))];
    let assign = |to: &str, value: ExprKind| {
        StmtKind::Expr(expr(ExprKind::Assign {
            op: None,
            target: Box::new(member(to)),
            value: Box::new(expr(value)),
        }))
    };
    let set = vec![
        assign(&own, ExprKind::Ident(ident("value"))),
        assign(&is_set, ExprKind::Bool(true)),
    ];
    let param = Param {
        name: ident("value"),
        ty: None,
        optional: false,
        default: None,
        rest: false,
        pattern: None,
        span,
    };
    let field = |name: &str, init: Expr| FieldDecl {
        declared: false,
        name: ident(name),
        ty: None,
        definite: false,
        init: Some(init),
        is_static,
        readonly: false,
        optional: false,
        access: Access::Public,
        span,
    };
    let fields = vec![
        field(&own, inherited),
        field(&is_set, expr(ExprKind::Bool(false))),
    ];
    let methods = vec![
        method(getter(name), Vec::new(), get),
        method(setter(name), vec![param], set),
    ];
    (fields, methods)
}

impl Lowerer {
    /// Moves the static members of `decl`, a class in a function, to the
    /// object `object` of a class of its own, whose constructor runs their
    /// initializers and the static blocks: the variable, that class, and the
    /// statement making the object once `decl` is declared.
    pub(super) fn statics_object(
        &mut self,
        decl: &mut ClassDecl,
        name: &Ident,
        start: u32,
        object: String,
    ) -> [StmtKind; 3] {
        let span = name.span;
        let expr = |kind| Expr { kind, span };
        let ident = |name: String| Ident { name, span };
        let reference = ident(format!("{}{STATICS_CLASS}", name.name));
        let qualified = format!("{}{STATICS_CLASS}", decl.name.name);
        // (The variable is set first: what the initializers call may read
        // the members made before.)
        let set = ExprKind::Assign {
            op: None,
            target: Box::new(expr(ExprKind::Ident(ident(object.clone())))),
            value: Box::new(expr(ExprKind::This)),
        };
        let mut hidden = Vec::new();
        let mut fields = vec![once("#own".into(), expr(set))];
        let mut blocks = std::mem::take(&mut decl.static_blocks)
            .into_iter()
            .peekable();
        let mut own = Vec::new();
        let mut own_fields = Vec::new();
        let all = std::mem::take(&mut decl.fields);
        let count = all.len();
        for (i, f) in all.into_iter().map(Some).chain([None]).enumerate() {
            while let Some((_, block)) = blocks.next_if(|b| b.0 <= i || i == count) {
                let undefined = Some(super::class::named("undefined", block.span));
                fields.push(once(
                    format!("#block{}", fields.len()),
                    run(block, undefined),
                ));
            }
            match f {
                Some(f) if f.is_static => {
                    if f.access != Access::Public || f.name.name.starts_with('#') {
                        hidden.push(f.name.name.clone());
                    }
                    own_fields.push(Field {
                        name: f.name.name.clone(),
                        readonly: f.readonly,
                    });
                    fields.push(FieldDecl {
                        definite: f.init.is_none(),
                        is_static: false,
                        access: Access::Public,
                        ..f
                    });
                }
                Some(f) => own.push(f),
                None => {}
            }
        }
        decl.fields = own;
        let (statics, own) = std::mem::take(&mut decl.methods)
            .into_iter()
            .partition(|m| m.is_static);
        decl.methods = own;
        let mut statics: Vec<MethodDecl> = statics;
        for m in &mut statics {
            if m.access != Access::Public || property(&m.name.name).starts_with('#') {
                hidden.push(m.name.name.clone());
            }
            m.is_static = false;
            m.static_this = false;
            m.access = Access::Public;
        }
        let mut set = StaticSet {
            fields: own_fields,
            methods: statics,
        };
        let forwarded = self.inherit_statics(start, span, &mut set);
        let mut methods = set.methods.clone();
        fields.splice(1..1, forwarded.0);
        methods.extend(forwarded.1);
        self.add_super_statics(&mut fields, &mut methods);
        let mut of_class = OfClass(&name.name);
        for f in &mut fields {
            f.init.iter_mut().for_each(|e| of_class.visit_expr(e));
        }
        for m in &mut methods {
            of_class.visit_method(m);
            name_this(m);
        }
        self.static_sets.insert(object.clone(), set);
        decl.statics = Some(Statics {
            object: object.clone(),
            class: reference.clone(),
            hidden,
        });
        let implicit = decl.type_params.iter().filter(|p| p.implicit);
        self.hoisted.push(Item::Class(ClassDecl {
            name: ident(qualified.clone()),
            type_params: implicit.cloned().collect(),
            extends: None,
            implements: Vec::new(),
            is_abstract: false,
            fields,
            methods,
            index: None,
            ctor: None,
            static_blocks: Vec::new(),
            exported: false,
            captures: decl.captures.clone(),
            reassigned: decl.reassigned.clone(),
            statics: None,
            span,
        }));
        let declared = StmtKind::Let {
            kind: LetKind::Let,
            name: ident(object.clone()),
            ty: Some(TypeExpr::Named(reference.clone())),
            init: None,
        };
        let holder = StmtKind::LocalClass {
            name: reference.clone(),
            qualified,
            uses: decl.captures.clone(),
            extends: None,
            assigns: vec![object.clone()],
        };
        let new = ExprKind::New {
            class: reference,
            type_args: Vec::new(),
            args: Vec::new(),
        };
        let made = StmtKind::Expr(expr(ExprKind::Assign {
            op: None,
            target: Box::new(expr(ExprKind::Ident(ident(object.clone())))),
            value: Box::new(expr(new)),
        }));
        [declared, holder, made]
    }

    /// Adds to `set`, of the class at `start`, what it inherits from the
    /// class it extends. The members for the fields among that.
    fn inherit_statics(
        &self,
        start: u32,
        span: Span,
        set: &mut StaticSet,
    ) -> (Vec<FieldDecl>, Vec<MethodDecl>) {
        let (mut fields, mut methods) = (Vec::new(), Vec::new());
        let base = self.locals.static_base_of(start);
        let Some((object, base)) = base.and_then(|b| self.static_sets.get_key_value(b)) else {
            return (fields, methods);
        };
        let own: HashSet<String> = (set.fields.iter().map(|f| f.name.clone()))
            .chain(
                set.methods
                    .iter()
                    .map(|m| property(&m.name.name).to_string()),
            )
            .collect();
        let inherits = |name: &str| !own.contains(name) && !name.starts_with('#');
        for f in base.fields.iter().filter(|f| inherits(&f.name)) {
            let ident = |name: &str| Ident {
                name: name.to_string(),
                span,
            };
            let object = ExprKind::Ident(ident(object));
            let inherited = ExprKind::Member {
                object: Box::new(Expr { kind: object, span }),
                property: ident(&f.name),
                optional: false,
            };
            let kind = inherited;
            let inherited = Expr { kind, span };
            let made = own_when_set(&f.name, f.readonly, inherited, &ExprKind::This, false);
            fields.extend(made.0);
            methods.extend(made.1);
            set.fields.push(Field {
                name: f.name.clone(),
                readonly: f.readonly,
            });
        }
        let inherited = base.methods.iter();
        let inherited = inherited.filter(|m| inherits(property(&m.name.name)));
        set.methods.extend(inherited.cloned());
        (fields, methods)
    }

    /// Adds the methods and accessors of the classes extended that `fields`
    /// and `methods` name with `super`.
    fn add_super_statics(&self, fields: &mut [FieldDecl], methods: &mut Vec<MethodDecl>) {
        let mut names = MembersOfThis(Vec::new());
        for f in fields.iter_mut() {
            f.init.iter_mut().for_each(|e| names.visit_expr(e));
        }
        methods.iter_mut().for_each(|m| names.visit_method(m));
        while let Some(name) = names.0.pop() {
            let Some((owner, member)) = name.split_once(' ') else {
                continue;
            };
            let has = methods.iter().any(|m| property(&m.name.name) == name);
            let Some(set) = self.static_sets.get(owner).filter(|_| !has) else {
                continue;
            };
            for m in &set.methods {
                if property(&m.name.name) != member {
                    continue;
                }
                let mut m = m.clone();
                m.name.name = m.name.name.replace(member, &name);
                names.visit_method(&mut m);
                methods.push(m);
            }
        }
    }
}

/// A hidden field that runs `init`.
fn once(name: String, init: Expr) -> FieldDecl {
    let span = init.span;
    FieldDecl {
        declared: false,
        name: Ident { name, span },
        ty: Some(named("any", span)),
        init: Some(init),
        is_static: false,
        readonly: false,
        optional: false,
        definite: false,
        access: Access::Public,
        span,
    }
}
