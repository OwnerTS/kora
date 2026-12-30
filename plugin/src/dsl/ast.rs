//! AST nodes for `.kora` declarative single-file components.

#[derive(Clone, Debug)]
pub struct AttrDecl {
    pub raw: String,
    pub name: String,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct StateDecl {
    pub name: String,
    pub ty: String,
    pub signal_ctor: &'static str,
    pub init_expr: String,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct DerivedDecl {
    pub name: String,
    pub ty: String,
    pub computed_ctor: &'static str,
    pub computer_iface: &'static str,
    pub expr: String,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Prop {
    pub key: String,
    pub val: String,
    pub two_way: bool,
    pub col: u64,
}

#[derive(Clone, Debug)]
pub enum EventHandler {
    Expr(String),
    Block(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct WidgetNode {
    pub kind: String,
    pub is_custom: bool,
    pub props: Vec<Prop>,
    pub handlers: Vec<(String, EventHandler, u64)>,
    pub children: Vec<Stmt>,
    pub slots: Vec<(String, Vec<Stmt>, u64)>,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    State(StateDecl),
    Derived(DerivedDecl),
    Local {
        name: String,
        ty: Option<String>,
        expr: String,
        is_var: bool,
        src_line: u64,
        src_col: u64,
    },
    If {
        branches: Vec<(String, Vec<Stmt>, u64, u64)>,
        else_body: Vec<Stmt>,
        #[allow(dead_code)]
        src_line: u64,
        #[allow(dead_code)]
        src_col: u64,
    },
    For {
        var_name: String,
        iterable: String,
        body: Vec<Stmt>,
        src_line: u64,
        src_col: u64,
    },
    When {
        subject: String,
        arms: Vec<(String, Vec<Stmt>, u64, u64)>,
        else_body: Vec<Stmt>,
        src_line: u64,
        src_col: u64,
    },
    Widget(WidgetNode),
    RawExpr {
        expr: String,
        src_line: u64,
        src_col: u64,
    },
}

#[derive(Clone, Debug)]
pub struct ComponentDecl {
    pub name: String,
    pub params: String,
    pub attrs: Vec<AttrDecl>,
    pub body: Vec<Stmt>,
    pub src_line: u64,
    pub src_col: u64,
}

#[derive(Clone, Debug)]
pub struct KoraFile {
    pub package: Option<String>,
    pub imports: Vec<(String, u64)>,
    pub components: Vec<ComponentDecl>,
}

pub fn signal_ctor_for_type(ty: &str) -> Option<&'static str> {
    match ty.trim() {
        "i32" | "Int" => Some("SignalI32"),
        "f32" | "Float" => Some("SignalF32"),
        "bool" | "Bool" => Some("SignalBool"),
        "String" | "str" => Some("SignalStr"),
        "Object" => Some("SignalObj"),
        _ => None,
    }
}

pub fn computed_for_type(ty: &str) -> Option<(&'static str, &'static str)> {
    match ty.trim() {
        "f32" | "Float" => Some(("ComputedF32", "FloatComputer")),
        "i32" | "Int" => Some(("ComputedI32", "IntComputer")),
        _ => None,
    }
}
