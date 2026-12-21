//! Generatore PHP. Il programma usa un piccolo supporto (`php_rt.php`, nello spazio dei
//! nomi `KlyvCode\Py`) che riproduce Python dove PHP è diverso: liste e dizionari come
//! oggetti (due variabili possono indicare la stessa lista), stampa dei valori come
//! Python, divisione intera e resto con i negativi, errori ValueError, IndexError…
//! Il programma sta nello spazio dei nomi `Programma`, così le sue funzioni non si
//! scontrano con quelle di PHP (per esempio una funzione chiamata «count»).

use super::gen_js::assigned_in;
use super::infer::{Info, EXC};
use super::ir::*;
use super::Options;
use std::collections::BTreeSet;

pub const RUNTIME: &str = include_str!("php_rt.php");

const RESERVED: &[&str] = &[
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "match",
    "namespace",
    "new",
    "or",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "return",
    "static",
    "switch",
    "throw",
    "trait",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "yield",
    "parent",
    "self",
    "int",
    "float",
    "bool",
    "string",
    "true",
    "false",
    "null",
    "void",
    "iterable",
    "object",
    "mixed",
    "never",
];

/// classi del supporto (importate con «use» nel programma)
const RT_CLASSES: &[&str] = &[
    "PyList",
    "PyDict",
    "PyException",
    "ArithmeticError",
    "ZeroDivisionError",
    "OverflowError",
    "LookupError",
    "IndexError",
    "KeyError",
    "ValueError",
    "TypeError",
    "RuntimeError",
    "EOFError",
    "AssertionError",
    "NameError",
    "AttributeError",
    "NotImplementedError",
];

pub struct Gen<'a> {
    info: &'a Info,
    opt: &'a Options,
    out: Vec<String>,
    ind: usize,
    pub diags: Vec<Diag>,
    pub changes: Vec<String>,
    tmp: usize,
    cur_exc: Option<String>,
    /// variabili del programma (fuori dalle funzioni)
    module_vars: Vec<String>,
    class: Option<String>,
    in_func: bool,
    scope: String,
}

fn php_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '$' => o.push_str("\\$"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 || c as u32 == 127 => {
                o.push_str(&format!("\\u{{{:x}}}", c as u32))
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn float_lit(f: f64) -> String {
    if f.is_infinite() {
        return if f > 0.0 { "INF".into() } else { "-INF".into() };
    }
    if f.is_nan() {
        return "NAN".into();
    }
    format!("{f:?}")
}

fn camel(s: &str) -> String {
    let mut o = String::new();
    let mut up = false;
    for (i, c) in s.chars().enumerate() {
        if c == '_' && i > 0 {
            up = true;
        } else if up {
            o.extend(c.to_uppercase());
            up = false;
        } else {
            o.push(c);
        }
    }
    o
}

fn is_main_check(c: &Expr) -> bool {
    matches!(&c.k, E::Cmp(a, v) if matches!(&a.k, E::Name(n) if n == "__name__") && v.len() == 1 && v[0].0 == CmpOp::Eq && matches!(&v[0].1.k, E::Str(s) if s == "__main__"))
}

/// nomi (variabili) che compaiono in un pezzo di programma
fn names_in(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("Name(\"") {
        rest = &rest[i + 6..];
        if let Some(j) = rest.find('"') {
            v.push(rest[..j].to_string());
            rest = &rest[j..];
        }
    }
    v
}

fn num(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Float)
}

impl<'a> Gen<'a> {
    pub fn new(info: &'a Info, opt: &'a Options) -> Gen<'a> {
        Gen {
            info,
            opt,
            out: Vec::new(),
            ind: 0,
            diags: Vec::new(),
            changes: Vec::new(),
            tmp: 0,
            cur_exc: None,
            module_vars: Vec::new(),
            class: None,
            in_func: false,
            scope: String::new(),
        }
    }
    fn line(&mut self, s: impl AsRef<str>) {
        let s = s.as_ref();
        self.out.push(format!("{}{}", "    ".repeat(self.ind), s));
    }
    fn err(&mut self, line: usize, m: impl Into<String>) {
        let d = Diag::err(line, m);
        if !self.diags.contains(&d) {
            self.diags.push(d);
        }
    }
    fn warn(&mut self, line: usize, m: impl Into<String>) {
        let d = Diag::warn(line, m);
        if !self.diags.contains(&d) {
            self.diags.push(d);
        }
    }
    fn change(&mut self, m: impl Into<String>) {
        let m = m.into();
        if !self.changes.contains(&m) {
            self.changes.push(m);
        }
    }
    fn tmpv(&mut self) -> String {
        self.tmp += 1;
        format!("$__t{}", self.tmp)
    }
    /// variabile PHP
    fn var(&self, n: &str) -> String {
        if n == "self" && self.class.is_some() {
            return "$this".into();
        }
        let n = if self.opt.adapt_names {
            camel(n)
        } else {
            n.to_string()
        };
        if n == "this" || n.starts_with("__t") {
            format!("${n}_")
        } else {
            format!("${n}")
        }
    }
    /// nome di funzione, classe o metodo
    fn name(&self, n: &str) -> String {
        let n = if self.opt.adapt_names && !self.info.classes.contains_key(n) {
            camel(n)
        } else {
            n.to_string()
        };
        if RESERVED.contains(&n.to_ascii_lowercase().as_str())
            || RT_CLASSES.contains(&n.as_str()) && self.info.classes.contains_key(&n)
        {
            format!("{n}_")
        } else {
            n
        }
    }
    fn class_ref(&self, n: &str) -> String {
        match n {
            "Exception" | "BaseException" => "PyException".into(),
            _ if self.info.classes.contains_key(n) => self.name(n),
            _ => n.to_string(),
        }
    }
    /// valore di verità di Python
    fn truthy(&mut self, e: &Expr) -> String {
        match &e.k {
            E::And(a, b) => format!("({} && {})", self.truthy(a), self.truthy(b)),
            E::Or(a, b) => format!("({} || {})", self.truthy(a), self.truthy(b)),
            E::Un(UnOp::Not, a) => format!("!{}", self.truthy(a)),
            E::Cmp(..) | E::Bool(_) => self.expr(e),
            _ if e.ty == Ty::Bool => self.expr(e),
            _ => format!("py_bool({})", self.expr(e)),
        }
    }
    fn str_of(&mut self, e: &Expr) -> String {
        let x = self.expr(e);
        if e.ty == Ty::Str {
            x
        } else {
            format!("py_str({x})")
        }
    }

    pub fn expr(&mut self, e: &Expr) -> String {
        let line = e.line;
        match &e.k {
            E::Int(n) => n.to_string(),
            E::Float(f) => float_lit(*f),
            E::Str(s) => php_str(s),
            E::FStr(parts) => {
                let mut v = Vec::new();
                for p in parts {
                    match p {
                        FPart::Lit(s) => v.push(php_str(s)),
                        FPart::Expr(x, spec, r) => {
                            let s = if *r {
                                format!("py_repr({})", self.expr(x))
                            } else if spec.is_empty() {
                                self.str_of(x)
                            } else {
                                self.expr(x)
                            };
                            if spec.is_empty() {
                                v.push(s);
                            } else {
                                v.push(format!("py_format({s}, {})", php_str(spec)));
                            }
                        }
                    }
                }
                if v.is_empty() {
                    "\"\"".into()
                } else if v.len() == 1 {
                    v.remove(0)
                } else {
                    format!("({})", v.join(" . "))
                }
            }
            E::Bool(b) => if *b { "true" } else { "false" }.into(),
            E::None => "null".into(),
            E::Name(n) => {
                if let Some((m, x)) = self.info.from_names.get(n).cloned() {
                    return self.lib_attr(&m, &x, line);
                }
                self.var(n)
            }
            E::List(v) | E::Tuple(v) => {
                let items: Vec<String> = v.iter().map(|x| self.expr(x)).collect();
                format!("new PyList([{}])", items.join(", "))
            }
            E::Dict(v) => {
                let items: Vec<String> = v
                    .iter()
                    .map(|(a, b)| format!("[{}, {}]", self.expr(a), self.expr(b)))
                    .collect();
                format!("py_dict([{}])", items.join(", "))
            }
            E::Bin(op, a, b) => {
                let x = self.expr(a);
                let y = self.expr(b);
                self.bin(*op, x, &a.ty, y, &b.ty)
            }
            E::Cmp(a, v) => {
                let mut parts = Vec::new();
                let mut left = (self.expr(a), a.ty.clone());
                for (op, b) in v {
                    let y = self.expr(b);
                    parts.push(self.cmp1(&left.0, &left.1, *op, &y, &b.ty));
                    left = (y, b.ty.clone());
                }
                if parts.len() == 1 {
                    parts.remove(0)
                } else {
                    format!("({})", parts.join(" && "))
                }
            }
            E::And(a, b) => {
                if a.ty == Ty::Bool && b.ty == Ty::Bool {
                    return format!("({} && {})", self.expr(a), self.expr(b));
                }
                let t = self.tmpv();
                let x = self.expr(a);
                let y = self.expr(b);
                format!("(!py_bool({t} = {x}) ? {t} : {y})")
            }
            E::Or(a, b) => {
                if a.ty == Ty::Bool && b.ty == Ty::Bool {
                    return format!("({} || {})", self.expr(a), self.expr(b));
                }
                let t = self.tmpv();
                let x = self.expr(a);
                let y = self.expr(b);
                format!("(py_bool({t} = {x}) ? {t} : {y})")
            }
            E::Un(op, a) => match op {
                UnOp::Neg => format!("(-{})", self.expr(a)),
                UnOp::Pos => self.expr(a),
                UnOp::Not => format!("!{}", self.truthy(a)),
                UnOp::Inv => format!("(~{})", self.expr(a)),
            },
            E::IfExp(a, c, b) => {
                let c = self.truthy(c);
                format!("({c} ? {} : {})", self.expr(a), self.expr(b))
            }
            E::Call(f, args, kw) => self.call(f, args, kw, line),
            E::Attr(o, name) => {
                if let E::Name(m) = &o.k {
                    if let Some(md) = self.info.modules.get(m).cloned() {
                        return self.lib_attr(&md, name, line);
                    }
                }
                format!("{}->{}", self.expr(o), name)
            }
            E::Index(o, i) => format!("py_getitem({}, {})", self.expr(o), self.expr(i)),
            E::Slice(o, a, b) => {
                let o = self.expr(o);
                let a = a
                    .as_ref()
                    .map(|x| self.expr(x))
                    .unwrap_or_else(|| "null".into());
                let b = b
                    .as_ref()
                    .map(|x| self.expr(x))
                    .unwrap_or_else(|| "null".into());
                format!("py_slice({o}, {a}, {b})")
            }
            E::ListComp(el, v, it, cond) => {
                let it = self.expr(it);
                let p = self.var(v);
                let el = self.expr(el);
                match cond {
                    Some(c) => {
                        let c = self.truthy(c);
                        format!("py_comp({it}, fn({p}) => {el}, fn({p}) => {c})")
                    }
                    None => format!("py_comp({it}, fn({p}) => {el})"),
                }
            }
        }
    }

    fn bin(&mut self, op: BinOp, x: String, xt: &Ty, y: String, yt: &Ty) -> String {
        match op {
            BinOp::Add if num(xt) && num(yt) => format!("({x} + {y})"),
            BinOp::Add if *xt == Ty::Str && *yt == Ty::Str => format!("({x} . {y})"),
            BinOp::Add => format!("py_add({x}, {y})"),
            BinOp::Sub => format!("({x} - {y})"),
            BinOp::Mul if num(xt) && num(yt) => format!("({x} * {y})"),
            BinOp::Mul => format!("py_mul({x}, {y})"),
            BinOp::Div => format!("py_div({x}, {y})"),
            BinOp::FloorDiv => format!("py_floordiv({x}, {y})"),
            BinOp::Mod => format!("py_mod({x}, {y})"),
            BinOp::Pow => format!("py_pow({x}, {y})"),
            BinOp::BitAnd => format!("({x} & {y})"),
            BinOp::BitOr => format!("({x} | {y})"),
            BinOp::BitXor => format!("({x} ^ {y})"),
            BinOp::Shl => format!("({x} << {y})"),
            BinOp::Shr => format!("({x} >> {y})"),
        }
    }

    fn cmp1(&mut self, x: &str, xt: &Ty, op: CmpOp, y: &str, yt: &Ty) -> String {
        let same_simple = xt == yt && matches!(xt, Ty::Int | Ty::Str | Ty::Bool | Ty::Float);
        match op {
            CmpOp::Eq if same_simple => format!("({x} === {y})"),
            CmpOp::Eq if num(xt) && num(yt) => format!("({x} == {y})"),
            CmpOp::Eq => format!("py_eq({x}, {y})"),
            CmpOp::Ne if same_simple => format!("({x} !== {y})"),
            CmpOp::Ne if num(xt) && num(yt) => format!("({x} != {y})"),
            CmpOp::Ne => format!("!py_eq({x}, {y})"),
            CmpOp::Lt | CmpOp::Le | CmpOp::Gt | CmpOp::Ge => {
                let (o, f) = match op {
                    CmpOp::Lt => ("<", "py_lt"),
                    CmpOp::Le => ("<=", "py_le"),
                    CmpOp::Gt => (">", "py_gt"),
                    _ => (">=", "py_ge"),
                };
                if num(xt) && num(yt) {
                    format!("({x} {o} {y})")
                } else if *xt == Ty::Str && *yt == Ty::Str {
                    format!("(strcmp({x}, {y}) {o} 0)")
                } else {
                    format!("{f}({x}, {y})")
                }
            }
            CmpOp::In => format!("py_in({x}, {y})"),
            CmpOp::NotIn => format!("!py_in({x}, {y})"),
            CmpOp::Is => format!("({x} === {y})"),
            CmpOp::IsNot => format!("({x} !== {y})"),
        }
    }

    fn lib_attr(&mut self, m: &str, x: &str, line: usize) -> String {
        match (m, x) {
            ("math", "pi") => "M_PI".into(),
            ("math", "e") => "M_E".into(),
            ("math", "tau") => "(2 * M_PI)".into(),
            ("math", "inf") => "INF".into(),
            _ => {
                self.err(
                    line,
                    format!("«{m}.{x}» usato come valore: non convertibile"),
                );
                "null".into()
            }
        }
    }

    fn lib_call(&mut self, m: &str, x: &str, a: &[String], line: usize) -> String {
        let j = a.join(", ");
        match (m, x) {
            ("math", "sqrt") => format!("py_sqrt({j})"),
            ("math", "floor") => format!("(int)\\floor({j})"),
            ("math", "ceil") => format!("(int)\\ceil({j})"),
            ("math", "fabs") => format!("\\abs((float){j})"),
            ("math", "pow") if a.len() == 2 => format!("((float){} ** {})", a[0], a[1]),
            ("math", "hypot") => format!("\\hypot({j})"),
            ("math", "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "exp" | "log10") => {
                format!("\\{x}({j})")
            }
            ("math", "log") => format!("py_log({j})"),
            ("math", "gcd") => format!("py_gcd({j})"),
            ("math", "isqrt") => format!("(int)\\floor(\\sqrt({j}))"),
            ("random", "randint") => {
                self.change("random.randint → mt_rand (numeri casuali diversi a ogni esecuzione, come in Python)");
                format!("\\mt_rand({j})")
            }
            ("random", "random") => "(\\mt_rand() / \\mt_getrandmax())".into(),
            ("random", "choice") => format!("py_choice({j})"),
            ("random", "seed") => {
                self.warn(line, "random.seed(): in PHP il seme fissa la sequenza di mt_rand, ma i numeri sono diversi da quelli di Python");
                format!("\\mt_srand({j})")
            }
            ("sys", "exit") => format!("exit({})", if a.is_empty() { "0" } else { &a[0] }),
            _ => {
                self.err(line, format!("«{m}.{x}»: non convertibile in PHP"));
                "null".into()
            }
        }
    }

    fn call(&mut self, f: &Expr, args: &[Expr], kw: &[(String, Expr)], line: usize) -> String {
        let a: Vec<String> = args.iter().map(|x| self.expr(x)).collect();
        let kwv = |s: &mut Self, k: &str| kw.iter().find(|x| x.0 == k).map(|x| s.expr(&x.1));
        match &f.k {
            E::Name(n) => {
                if let Some((m, x)) = self.info.from_names.get(n).cloned() {
                    return self.lib_call(&m, &x, &a, line);
                }
                let j = a.join(", ");
                let user_fn = self.info.funcs.contains_key(n);
                if !user_fn && !self.info.classes.contains_key(n) {
                    match n.as_str() {
                        "print" => {
                            let sep = kwv(self, "sep");
                            let end = kwv(self, "end");
                            return match (sep, end) {
                                (None, None) => format!("py_print([{j}])"),
                                (s, e) => format!(
                                    "py_print([{j}], {}, {})",
                                    s.unwrap_or_else(|| "\" \"".into()),
                                    e.unwrap_or_else(|| "\"\\n\"".into())
                                ),
                            };
                        }
                        "input" => return format!("py_input({j})"),
                        "len" => return format!("py_len({j})"),
                        "int" => return format!("py_int({j})"),
                        "float" => return format!("py_float({j})"),
                        "str" if a.is_empty() => return "\"\"".into(),
                        "str" => return self.str_of(&args[0]),
                        "repr" => return format!("py_repr({j})"),
                        "bool" if a.is_empty() => return "false".into(),
                        "bool" => return self.truthy(&args[0]),
                        "abs" => return format!("py_abs({j})"),
                        "round" => return format!("py_round({j})"),
                        "min" => return format!("py_min({j})"),
                        "max" => return format!("py_max({j})"),
                        "sum" => return format!("py_sum({j})"),
                        "range" => return format!("py_range({j})"),
                        "sorted" => {
                            return match kwv(self, "reverse") {
                                Some(r) => format!("py_sorted({}, {r})", a[0]),
                                None => format!("py_sorted({j})"),
                            }
                        }
                        "list" | "tuple" => return format!("py_list({j})"),
                        "dict" if a.is_empty() => return "new PyDict()".into(),
                        "ord" => return format!("py_ord({j})"),
                        "chr" => return format!("py_chr({j})"),
                        "pow" => return format!("py_pow({j})"),
                        "divmod" => return format!("py_divmod({j})"),
                        "reversed" => return format!("py_reversed({j})"),
                        "enumerate" => return format!("py_enumerate({j})"),
                        "zip" => return format!("py_zip({j})"),
                        "any" => return format!("py_any({j})"),
                        "all" => return format!("py_all({j})"),
                        "isinstance" if args.len() == 2 => {
                            let x = &a[0];
                            if let E::Name(c) = &args[1].k {
                                return match c.as_str() {
                                    "int" => format!("\\is_int({x})"),
                                    "float" => format!("\\is_float({x})"),
                                    "str" => format!("\\is_string({x})"),
                                    "bool" => format!("\\is_bool({x})"),
                                    "list" => format!("({x} instanceof PyList)"),
                                    "dict" => format!("({x} instanceof PyDict)"),
                                    c => format!("({x} instanceof {})", self.class_ref(c)),
                                };
                            }
                        }
                        "exit" | "quit" => {
                            return format!("exit({})", if a.is_empty() { "0" } else { &a[0] })
                        }
                        _ => {}
                    }
                }
                if self.info.classes.contains_key(n) || EXC.contains(&n.as_str()) {
                    let c = self.class_ref(n);
                    return format!("new {c}({j})");
                }
                if user_fn {
                    let mut all = a;
                    for (k, v) in kw {
                        let v = self.expr(v);
                        all.push(format!("{}: {v}", self.var(k).trim_start_matches('$')));
                    }
                    return format!("{}({})", self.name(n), all.join(", "));
                }
                self.err(line, format!("funzione «{n}»: non convertibile in PHP"));
                "null".into()
            }
            E::Attr(o, m) => {
                if let E::Name(mn) = &o.k {
                    if let Some(md) = self.info.modules.get(mn).cloned() {
                        return self.lib_call(&md, m, &a, line);
                    }
                }
                if let E::Call(sf, _, _) = &o.k {
                    if matches!(&sf.k, E::Name(s) if s == "super") {
                        let mm = if m == "__init__" {
                            "__construct".to_string()
                        } else {
                            self.name(m)
                        };
                        return format!("parent::{mm}({})", a.join(", "));
                    }
                }
                let ox = self.expr(o);
                let mut all = a;
                match (m.as_str(), kw) {
                    ("sort", [(k, v)]) if k == "reverse" => all.push(self.expr(v)),
                    (_, []) => {}
                    _ => {
                        if let Ty::Obj(_) = &o.ty {
                            for (k, v) in kw {
                                let v = self.expr(v);
                                all.push(format!("{k}: {v}"));
                            }
                        } else {
                            self.err(
                                line,
                                format!(
                                    "argomenti con nome nel metodo «{m}»: non convertibili in PHP"
                                ),
                            );
                        }
                    }
                }
                if let Ty::Obj(c) = &o.ty {
                    if self.info.classes.contains_key(c) {
                        return format!("{ox}->{}({})", self.name(m), all.join(", "));
                    }
                }
                let mut v = vec![ox, php_str(m)];
                v.extend(all);
                format!("py_m({})", v.join(", "))
            }
            _ => {
                self.err(line, "chiamata di un'espressione: non convertibile");
                "null".into()
            }
        }
    }

    fn assign_to(&mut self, t: &Target, val: String) {
        match t {
            Target::Name(n) => {
                let v = self.var(n);
                self.line(format!("{v} = {val};"));
            }
            Target::Index(o, i) => {
                let o = self.expr(o);
                let i = self.expr(i);
                self.line(format!("py_setitem({o}, {i}, {val});"));
            }
            Target::Attr(o, f) => {
                let o = self.expr(o);
                self.line(format!("{o}->{f} = {val};"));
            }
            Target::Tuple(ts) => {
                let t = self.tmpv();
                self.line(format!("{t} = py_unpack({val}, {});", ts.len()));
                for (i, x) in ts.iter().enumerate() {
                    self.assign_to(x, format!("{t}[{i}]"));
                }
            }
        }
    }

    fn block(&mut self, b: &[Stmt]) {
        self.ind += 1;
        for s in b {
            self.stmt(s);
        }
        self.ind -= 1;
    }

    fn stmt(&mut self, s: &Stmt) {
        let line = s.line;
        let tail = match (&s.comment, self.opt.keep_comments) {
            (Some(c), true) => format!(" // {c}"),
            _ => String::new(),
        };
        match &s.k {
            S::Comment(c) => {
                if self.opt.keep_comments {
                    self.line(format!("// {c}"));
                }
            }
            S::Expr(e) => {
                if matches!(e.k, E::Str(_)) {
                    return;
                }
                let x = self.expr(e);
                self.line(format!("{x};{tail}"));
            }
            S::Assign(t, v, _) => {
                // a, b = x, y: i valori a destra si calcolano prima di assegnare
                if let (Target::Tuple(ts), E::Tuple(vs) | E::List(vs)) = (t, &v.k) {
                    if ts.len() == vs.len() {
                        let vals: Vec<String> = vs.iter().map(|x| self.expr(x)).collect();
                        if ts.iter().all(|x| matches!(x, Target::Name(_))) {
                            let names: Vec<String> = ts
                                .iter()
                                .map(|x| match x {
                                    Target::Name(n) => self.var(n),
                                    _ => unreachable!(),
                                })
                                .collect();
                            self.line(format!(
                                "[{}] = [{}];{tail}",
                                names.join(", "),
                                vals.join(", ")
                            ));
                        } else {
                            let tv = self.tmpv();
                            self.line(format!("{tv} = [{}];", vals.join(", ")));
                            for (i, x) in ts.iter().enumerate() {
                                self.assign_to(x, format!("{tv}[{i}]"));
                            }
                        }
                        return;
                    }
                }
                let val = self.expr(v);
                self.assign_to(t, val);
                if !tail.is_empty() {
                    if let Some(l) = self.out.last_mut() {
                        l.push_str(&tail);
                    }
                }
            }
            S::AugAssign(t, op, v) => {
                let y = self.expr(v);
                match t {
                    Target::Name(n) => {
                        let vn = self.var(n);
                        let xt = self.var_ty(n);
                        let e = self.bin(*op, vn.clone(), &xt, y, &v.ty);
                        self.line(format!("{vn} = {e};{tail}"));
                    }
                    Target::Index(o, i) => {
                        let o = self.expr(o);
                        let i = self.expr(i);
                        let e =
                            self.bin(*op, format!("py_getitem({o}, {i})"), &Ty::Unknown, y, &v.ty);
                        self.line(format!("py_setitem({o}, {i}, {e});{tail}"));
                    }
                    Target::Attr(o, f) => {
                        let ot = o.ty.clone();
                        let o = self.expr(o);
                        let ft = match &ot {
                            Ty::Obj(c) => self
                                .info
                                .classes
                                .get(c)
                                .and_then(|ci| {
                                    ci.fields.iter().find(|x| &x.0 == f).map(|x| x.1.clone())
                                })
                                .unwrap_or(Ty::Unknown),
                            _ => Ty::Unknown,
                        };
                        let e = self.bin(*op, format!("{o}->{f}"), &ft, y, &v.ty);
                        self.line(format!("{o}->{f} = {e};{tail}"));
                    }
                    Target::Tuple(_) => {
                        self.err(line, "assegnazione combinata a più variabili: non valida")
                    }
                }
            }
            S::If(branches, els) => {
                if branches.len() == 1 && els.is_empty() && is_main_check(&branches[0].0) {
                    self.line("// if __name__ == \"__main__\": il programma parte da qui");
                    for x in &branches[0].1 {
                        self.stmt(x);
                    }
                    return;
                }
                for (i, (c, b)) in branches.iter().enumerate() {
                    let c = self.truthy(c);
                    if i == 0 {
                        self.line(format!("if ({c}) {{{tail}"));
                    } else {
                        self.line(format!("}} elseif ({c}) {{"));
                    }
                    self.block(b);
                }
                if !els.is_empty() {
                    self.line("} else {");
                    self.block(els);
                }
                self.line("}");
            }
            S::While(c, b) => {
                let c = self.truthy(c);
                self.line(format!("while ({c}) {{{tail}"));
                self.block(b);
                self.line("}");
            }
            S::For(vars, it, b) => {
                let itx = self.expr(it);
                if vars.len() == 1 {
                    let v = self.var(&vars[0]);
                    self.line(format!("foreach (py_iter({itx}) as {v}) {{{tail}"));
                    self.block(b);
                } else {
                    let t = self.tmpv();
                    self.line(format!("foreach (py_iter({itx}) as {t}) {{{tail}"));
                    let names: Vec<String> = vars.iter().map(|v| self.var(v)).collect();
                    self.ind += 1;
                    self.line(format!(
                        "[{}] = py_unpack({t}, {});",
                        names.join(", "),
                        vars.len()
                    ));
                    self.ind -= 1;
                    self.block(b);
                }
                self.line("}");
            }
            S::Break => self.line(format!("break;{tail}")),
            S::Continue => self.line(format!("continue;{tail}")),
            S::Pass => {
                if !tail.is_empty() {
                    self.line(tail.trim_start());
                }
            }
            S::Return(v) => match v {
                Some(e) => {
                    let x = self.expr(e);
                    self.line(format!("return {x};{tail}"));
                }
                None => self.line(format!("return;{tail}")),
            },
            S::Raise(v) => match v {
                None => match self.cur_exc.clone() {
                    Some(e) => self.line(format!("throw {e};{tail}")),
                    None => self.err(
                        line,
                        "«raise» senza argomenti fuori da un «except»: non convertibile",
                    ),
                },
                Some(e) => {
                    let x = match &e.k {
                        E::Name(n)
                            if self.info.classes.contains_key(n) || EXC.contains(&n.as_str()) =>
                        {
                            format!("new {}()", self.class_ref(n))
                        }
                        _ => self.expr(e),
                    };
                    self.line(format!("throw {x};{tail}"));
                }
            },
            S::Try(body, handlers, fin) => {
                self.line(format!("try {{{tail}"));
                self.block(body);
                for h in handlers {
                    let cls = match h.kind.as_deref() {
                        None | Some("Exception") | Some("BaseException") => {
                            "\\Throwable".to_string()
                        }
                        Some(k) if self.info.classes.contains_key(k) => self.name(k),
                        Some(k) if RT_CLASSES.contains(&k) || EXC.contains(&k) => k.to_string(),
                        Some(k) => {
                            self.err(line, format!("eccezione «{k}»: non convertibile in PHP"));
                            k.to_string()
                        }
                    };
                    let v = match &h.var {
                        Some(n) => self.var(n),
                        None => "$__e".to_string(),
                    };
                    self.line(format!("}} catch ({cls} {v}) {{"));
                    let prev = self.cur_exc.replace(v);
                    self.block(&h.body);
                    self.cur_exc = prev;
                }
                if !fin.is_empty() {
                    self.line("} finally {");
                    self.block(fin);
                }
                self.line("}");
            }
            S::Def(f) => {
                if self.in_func {
                    self.err(
                        line,
                        "funzioni dentro funzioni: non ancora convertibili in PHP",
                    );
                    return;
                }
                self.func(f, None);
            }
            S::Class(c) => self.class(c),
            S::Global(names) => {
                let v: Vec<String> = names.iter().map(|n| self.var(n)).collect();
                self.line(format!("global {};{tail}", v.join(", ")));
            }
            S::Import(m, _) | S::FromImport(m, _) => match m.as_str() {
                "math" | "random" | "sys" => {
                    if self.opt.keep_comments {
                        self.line(format!("// import {m}: funzioni già presenti in PHP"));
                    }
                }
                _ => self.err(line, format!("libreria «{m}»: non convertibile in PHP")),
            },
            S::Assert(c, m) => {
                let c = self.truthy(c);
                let m = m
                    .as_ref()
                    .map(|x| self.expr(x))
                    .unwrap_or_else(|| "\"\"".into());
                self.line(format!("if (!({c})) throw new AssertionError({m});{tail}"));
            }
        }
    }

    fn var_ty(&self, n: &str) -> Ty {
        self.info
            .scopes
            .get(&self.scope)
            .and_then(|m| m.get(n))
            .or_else(|| self.info.scopes.get("").and_then(|m| m.get(n)))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }

    fn func(&mut self, f: &Func, class: Option<&str>) {
        if let (Some(d), true) = (&f.doc, self.opt.keep_comments) {
            self.line("/**");
            for l in d.lines() {
                self.line(format!(" * {}", l.trim()));
            }
            self.line(" */");
        }
        let skip = if class.is_some() { 1 } else { 0 };
        let mut ps = Vec::new();
        for (p, d, _) in f.params.iter().skip(skip) {
            let v = self.var(p);
            match d {
                Some(d) => {
                    if matches!(d.k, E::List(_) | E::Dict(_)) {
                        self.warn(f.line, format!("valore predefinito «{p}» modificabile: in Python è creato una volta sola, in PHP a ogni chiamata"));
                    }
                    let x = self.expr(d);
                    ps.push(format!("{v} = {x}"));
                }
                None => ps.push(v),
            }
        }
        let (name, ret) = match class {
            Some(_) if f.name == "__init__" => ("__construct".to_string(), ""),
            Some(_) if f.name == "__str__" => ("__toString".to_string(), ": string"),
            Some(_) if f.name == "__repr__" => ("__repr__".to_string(), ": string"),
            Some(_) if f.name.starts_with("__") && f.name.ends_with("__") => {
                self.err(
                    f.line,
                    format!("metodo speciale «{}»: non ancora convertibile", f.name),
                );
                (f.name.clone(), "")
            }
            _ => (self.name(&f.name), ""),
        };
        let kw = if class.is_some() {
            "public function"
        } else {
            "function"
        };
        self.line(format!("{kw} {name}({}){ret}", ps.join(", ")));
        self.line("{");
        self.ind += 1;
        let prev_func = std::mem::replace(&mut self.in_func, true);
        let prev_scope = std::mem::replace(
            &mut self.scope,
            match class {
                Some(c) => format!("{c}.{}", f.name),
                None => f.name.clone(),
            },
        );
        // variabili del programma lette dalla funzione: in PHP vanno dichiarate «global»
        let mut locals: Vec<String> = f.params.iter().map(|p| p.0.clone()).collect();
        assigned_in(&f.body, &mut locals);
        let declared = self
            .info
            .globals_in
            .get(&self.scope)
            .cloned()
            .unwrap_or_default();
        let mut need: BTreeSet<String> = BTreeSet::new();
        for n in names_in(&format!("{:?}", f.body)) {
            if self.module_vars.contains(&n)
                && (!locals.contains(&n) || declared.contains(&n))
                && !declared.contains(&n)
            {
                need.insert(n);
            }
        }
        if !need.is_empty() {
            let v: Vec<String> = need.iter().map(|n| self.var(n)).collect();
            self.line(format!("global {};", v.join(", ")));
        }
        for s in &f.body {
            self.stmt(s);
        }
        self.scope = prev_scope;
        self.in_func = prev_func;
        self.ind -= 1;
        self.line("}");
    }

    fn class(&mut self, c: &Class) {
        if let (Some(d), true) = (&c.doc, self.opt.keep_comments) {
            self.line("/**");
            for l in d.lines() {
                self.line(format!(" * {}", l.trim()));
            }
            self.line(" */");
        }
        let name = self.name(&c.name);
        let base = c.base.as_ref().map(|b| self.class_ref(b));
        self.line("#[\\AllowDynamicProperties]");
        match &base {
            Some(b) => self.line(format!("class {name} extends {b}")),
            None => self.line(format!("class {name}")),
        }
        self.line("{");
        self.ind += 1;
        let prev = self.class.replace(c.name.clone());
        let mut inherited: Vec<String> = Vec::new();
        let mut b = c.base.clone();
        while let Some(x) = b {
            match self.info.classes.get(&x) {
                Some(ci) => {
                    inherited.extend(ci.fields.iter().map(|f| f.0.clone()));
                    b = ci.base.clone();
                }
                None => break,
            }
        }
        let fields = self
            .info
            .classes
            .get(&c.name)
            .map(|ci| ci.fields.clone())
            .unwrap_or_else(|| c.fields.clone());
        for (f, _) in fields {
            if !inherited.contains(&f) {
                self.line(format!("public ${f} = null;"));
            }
        }
        for m in &c.methods {
            self.func(m, Some(&c.name));
        }
        self.class = prev;
        self.ind -= 1;
        self.line("}");
    }

    /// Genera tutto il file: supporto, poi il programma.
    pub fn module(mut self, m: &Module) -> (String, Vec<Diag>, Vec<String>, Vec<&'static str>) {
        assigned_in(&m.body, &mut self.module_vars);
        if let (Some(d), true) = (&m.doc, self.opt.keep_comments) {
            self.line("/**");
            for l in d.lines() {
                self.line(format!(" * {}", l.trim()));
            }
            self.line(" */");
        }
        self.ind = 1;
        for s in &m.body {
            self.stmt(s);
        }
        let body = std::mem::take(&mut self.out);
        let text_body = body.join("\n");
        // funzioni del supporto usate dal programma
        let mut fns: BTreeSet<String> = BTreeSet::new();
        let mut rest = text_body.as_str();
        while let Some(i) = rest.find("py_") {
            let before = text_body.len() - rest.len() + i;
            let prev = text_body[..before].chars().last();
            let w: String = rest[i..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !prev.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '>')
                && rest[i + w.len()..].starts_with('(')
            {
                fns.insert(w.clone());
            }
            rest = &rest[i + w.len().max(3)..];
        }
        let classes: Vec<&str> = RT_CLASSES
            .iter()
            .copied()
            .filter(|c| text_body.contains(c))
            .collect();
        let mut out = vec![
            "<?php".to_string(),
            String::new(),
            RUNTIME.trim_end().to_string(),
            String::new(),
            "namespace Programma {".to_string(),
        ];
        if !fns.is_empty() {
            out.push(format!(
                "    use function KlyvCode\\Py\\{{{}}};",
                fns.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        if !classes.is_empty() {
            out.push(format!("    use KlyvCode\\Py\\{{{}}};", classes.join(", ")));
        }
        out.push(String::new());
        out.push(text_body);
        out.push("}".into());
        let mut text = out.join("\n");
        text.push('\n');
        (text, self.diags, self.changes, Vec::new())
    }
}
