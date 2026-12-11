//! Generatore C# dalla rappresentazione intermedia.
//!
//! C# ha i tipi fissi: int → long, float → double, str → string, list → List<T>, dict →
//! PyDict<K, V> (del supporto: mantiene l'ordine di inserimento come Python). Tutto il
//! programma sta nella classe statica `Programma`: le variabili del programma sono campi
//! statici, le funzioni metodi statici, le classi del programma classi annidate (così
//! vedono le variabili e le funzioni senza nome davanti). Le classi restano classi vere:
//! metodi virtual/override, costruttori con `: base(…)`, __str__ → ToString(). Le eccezioni
//! sono native: `catch (Exception x) when (Py.Exc(x).Is("ValueError"))`, quindi break,
//! continue, return e finally funzionano senza trucchi. Il supporto (cs_rt.cs) è in fondo.

use super::infer::{Info, EXC};
use super::ir::*;
use super::Options;
use std::collections::BTreeSet;

pub const RUNTIME: &str = include_str!("cs_rt.cs");

const KEYWORDS: &[&str] = &[
    "abstract", "as", "base", "bool", "break", "byte", "case", "catch", "char", "checked", "class", "const",
    "continue", "decimal", "default", "delegate", "do", "double", "else", "enum", "event", "explicit", "extern",
    "false", "finally", "fixed", "float", "for", "foreach", "goto", "if", "implicit", "in", "int", "interface",
    "internal", "is", "lock", "long", "namespace", "new", "null", "object", "operator", "out", "override", "params",
    "private", "protected", "public", "readonly", "ref", "return", "sbyte", "sealed", "short", "sizeof", "stackalloc",
    "static", "string", "struct", "switch", "this", "throw", "true", "try", "typeof", "uint", "ulong", "unchecked",
    "unsafe", "ushort", "using", "virtual", "void", "volatile", "while", "var", "dynamic", "value", "yield", "async",
    "await", "nameof", "when", "where", "record", "init",
];
const TAKEN: &[&str] = &[
    "Programma", "Py", "PyDict", "IPyDict", "PyExc", "Main", "Run", "Console", "Math", "List", "String", "Object",
    "System", "Exception", "Enumerable", "Environment", "Dictionary", "Random", "ToString", "Equals", "GetHashCode",
];

pub fn cs_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '\0' => o.push_str("\\0"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn is_prim(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Float | Ty::Bool)
}

pub struct Gen<'a> {
    info: &'a Info,
    opt: &'a Options,
    out: Vec<String>,
    ind: usize,
    pub diags: Vec<Diag>,
    pub changes: Vec<String>,
    scope: String,
    class: Option<String>,
    tmp: usize,
    ret: Ty,
    module_body: Vec<Stmt>,
    renames: Vec<(String, String)>,
    /// profondità dei blocchi finally (in C# non si può uscire da un finally con return/break)
    in_finally: usize,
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
            scope: String::new(),
            class: None,
            tmp: 0,
            ret: Ty::None,
            module_body: Vec::new(),
            renames: Vec::new(),
            in_finally: 0,
        }
    }
    fn line(&mut self, s: impl AsRef<str>) {
        self.out.push(format!("{}{}", "    ".repeat(self.ind), s.as_ref()));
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
        format!("t{}_", self.tmp)
    }
    pub fn id(&mut self, n: &str) -> String {
        if let Some((_, r)) = self.renames.iter().rev().find(|x| x.0 == n) {
            return r.clone();
        }
        if n == "self" && self.class.is_some() {
            return "this".into();
        }
        if KEYWORDS.contains(&n) {
            // in C# una parola riservata con @ davanti è un nome normale
            return format!("@{n}");
        }
        if TAKEN.contains(&n) || n.starts_with("Py") && n.len() > 2 && n[2..].starts_with(char::is_uppercase) {
            let s = format!("{n}_");
            self.change(format!("«{n}» è un nome già usato da C# o dal supporto: rinominato «{s}»"));
            return s;
        }
        n.to_string()
    }

    // ----------------------------------------------------------- classi e tipi

    fn is_exc(&self, c: &str) -> bool {
        EXC.contains(&c) || self.info.classes.get(c).is_some_and(|ci| ci.is_exc)
    }
    fn ancestors(&self, c: &str) -> Vec<String> {
        let mut v = vec![c.to_string()];
        let mut cur = self.info.classes.get(c).and_then(|ci| ci.base.clone());
        while let Some(b) = cur {
            if v.contains(&b) || !self.info.classes.contains_key(&b) {
                break;
            }
            v.push(b.clone());
            cur = self.info.classes.get(&b).and_then(|ci| ci.base.clone());
        }
        v
    }
    fn has_method(&self, c: &str, m: &str) -> bool {
        self.ancestors(c).iter().any(|k| self.info.classes.get(k).is_some_and(|ci| ci.methods.contains_key(m)))
    }

    pub fn cty(&mut self, t: &Ty, line: usize, what: &str) -> String {
        match t {
            Ty::Int => "long".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "string".into(),
            Ty::None => "void".into(),
            Ty::List(e) => format!("List<{}>", self.cty(e, line, what)),
            Ty::Dict(k, v) => format!("PyDict<{}, {}>", self.cty(k, line, what), self.cty(v, line, what)),
            Ty::Obj(c) => {
                if self.is_exc(c) {
                    "PyExc".into()
                } else {
                    self.id(c)
                }
            }
            Ty::Unknown => {
                self.err(line, format!("{what}: il tipo non si può stabilire (per esempio una lista sempre vuota): C# ha bisogno di un tipo; aggiungi un'annotazione come «x: list[int] = []»"));
                "object".into()
            }
            Ty::Mixed => {
                self.err(line, format!("{what}: contiene valori di tipi diversi; in C# una variabile ha un solo tipo"));
                "object".into()
            }
        }
    }
    fn default_val(t: &Ty) -> &'static str {
        match t {
            Ty::Int => "0",
            Ty::Float => "0.0",
            Ty::Bool => "false",
            _ => "null",
        }
    }

    // ----------------------------------------------------------- espressioni

    /// valore passato a una funzione che accetta qualsiasi tipo: gli interi scritti come long
    fn anyv(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match (&e.k, &e.ty) {
            (E::Int(_), _) => format!("{s}L"),
            (E::Un(UnOp::Neg, x), _) if matches!(x.k, E::Int(_)) => format!("({s}L)"),
            _ => s,
        }
    }
    fn coerce(&mut self, e: &Expr, want: &Ty) -> String {
        match (&e.k, want) {
            (E::List(v) | E::Tuple(v), Ty::List(_)) if v.is_empty() => {
                let t = self.cty(want, e.line, "lista");
                return format!("new {t}()");
            }
            (E::Dict(v), Ty::Dict(..)) if v.is_empty() => {
                let t = self.cty(want, e.line, "dizionario");
                return format!("new {t}()");
            }
            _ => {}
        }
        let s = self.expr(e);
        if *want == Ty::Float && e.ty == Ty::Int {
            return format!("(double)({s})");
        }
        s
    }
    fn truthy(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match &e.ty {
            Ty::Bool => s,
            Ty::Int | Ty::Float => format!("(({s}) != 0)"),
            Ty::Str => format!("(({s}).Length > 0)"),
            Ty::List(_) | Ty::Dict(..) => format!("(({s}).Count > 0)"),
            Ty::Obj(_) => format!("(({s}) != null)"),
            _ => {
                self.err(e.line, "condizione su un valore di tipo non noto: non convertibile in C#");
                "false".into()
            }
        }
    }
    fn py_str(&mut self, e: &Expr) -> String {
        match &e.ty {
            Ty::Str => self.expr(e),
            Ty::None => {
                if !matches!(e.k, E::None) {
                    let s = self.expr(e);
                    self.line(format!("{s};"));
                }
                "\"None\"".into()
            }
            t => {
                if let Ty::Obj(c) = t {
                    if !self.is_exc(c) && !self.has_method(c, "__str__") {
                        self.warn(e.line, format!("stampare un oggetto «{c}» senza __str__: Python scrive anche il suo indirizzo in memoria, C# il nome della classe"));
                    }
                }
                let s = self.anyv(e);
                format!("Py.Str({s})")
            }
        }
    }
    fn elem_ty(t: &Ty) -> Ty {
        match t {
            Ty::List(e) => (**e).clone(),
            Ty::Str => Ty::Str,
            Ty::Dict(k, _) => (**k).clone(),
            _ => Ty::Unknown,
        }
    }
    fn is_range(e: &Expr) -> bool {
        matches!(&e.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range"))
    }
    fn range_args(&mut self, a: &[Expr]) -> (String, String, String) {
        let v: Vec<String> = a.iter().map(|x| self.expr(x)).collect();
        match v.len() {
            1 => ("0".into(), v[0].clone(), "1".into()),
            2 => (v[0].clone(), v[1].clone(), "1".into()),
            _ => (v[0].clone(), v[1].clone(), v[2].clone()),
        }
    }
    /// sorgente come List<T> (per sorted, list, min, max, cicli)
    fn as_list(&mut self, it: &Expr) -> String {
        if let E::Call(_, a, _) = &it.k {
            if Self::is_range(it) {
                let (x, y, z) = self.range_args(a);
                return format!("Py.Range({x}, {y}, {z})");
            }
        }
        let s = self.expr(it);
        match &it.ty {
            Ty::Str => format!("Py.Chars({s})"),
            Ty::Dict(..) => format!("({s}).Keys()"),
            _ => s,
        }
    }

    pub fn expr(&mut self, e: &Expr) -> String {
        let line = e.line;
        match &e.k {
            E::Int(n) => {
                if *n > i32::MAX as i64 || *n < i32::MIN as i64 {
                    format!("{n}L")
                } else {
                    n.to_string()
                }
            }
            E::Float(f) => {
                if f.is_infinite() {
                    if *f > 0.0 { "double.PositiveInfinity".into() } else { "double.NegativeInfinity".into() }
                } else {
                    let s = format!("{f:?}");
                    if s.contains(['.', 'e']) { s } else { format!("{s}.0") }
                }
            }
            E::Str(s) => cs_str(s),
            E::Bool(b) => b.to_string(),
            E::None => "null".into(),
            E::FStr(parts) => {
                let mut v = Vec::new();
                for p in parts {
                    match p {
                        FPart::Lit(s) => v.push(cs_str(s)),
                        FPart::Expr(x, spec, repr) => {
                            if *repr {
                                let s = self.anyv(x);
                                v.push(format!("Py.Repr({s})"));
                            } else if spec.is_empty() {
                                v.push(self.py_str(x));
                            } else {
                                let s = self.anyv(x);
                                v.push(format!("Py.Fmt({s}, {})", cs_str(spec)));
                            }
                        }
                    }
                }
                match v.len() {
                    0 => "\"\"".into(),
                    1 => v[0].clone(),
                    _ => format!("({})", v.join(" + ")),
                }
            }
            E::Name(n) => {
                if n == "__name__" {
                    return "\"__main__\"".into();
                }
                if let Some((m, x)) = self.info.from_names.get(n).cloned() {
                    return self.lib_attr(&m, &x, line);
                }
                self.id(n)
            }
            E::List(v) | E::Tuple(v) => {
                let et = Self::elem_ty(&e.ty);
                let t = self.cty(&et, line, "lista");
                if v.is_empty() {
                    return format!("new List<{t}>()");
                }
                let items: Vec<String> = v.iter().map(|x| self.coerce(x, &et)).collect();
                format!("new List<{t}> {{ {} }}", items.join(", "))
            }
            E::Dict(v) => {
                let (kt, vt) = match &e.ty {
                    Ty::Dict(k, val) => ((**k).clone(), (**val).clone()),
                    _ => (Ty::Unknown, Ty::Unknown),
                };
                let t = self.cty(&e.ty, line, "dizionario");
                let mut s = format!("new {t}()");
                for (k, val) in v {
                    let ks = self.coerce(k, &kt);
                    let vs = self.coerce(val, &vt);
                    s.push_str(&format!(".With({ks}, {vs})"));
                }
                s
            }
            E::Bin(op, a, b) => self.bin(*op, a, b, line, &e.ty),
            E::Cmp(a, v) => self.cmp(a, v),
            E::And(a, b) | E::Or(a, b) => {
                let and = matches!(e.k, E::And(..));
                if a.ty == Ty::Bool && b.ty == Ty::Bool {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("({x} {} {y})", if and { "&&" } else { "||" })
                } else {
                    self.err(line, "«and»/«or» tra valori che non sono True/False: in C# non danno un valore; scrivi la condizione con un confronto");
                    "false".into()
                }
            }
            E::Un(op, a) => match op {
                UnOp::Not => {
                    let s = self.truthy(a);
                    format!("!{s}")
                }
                UnOp::Neg => {
                    let s = self.expr(a);
                    format!("(-{s})")
                }
                UnOp::Pos => self.expr(a),
                UnOp::Inv => {
                    let s = self.expr(a);
                    format!("(~{s})")
                }
            },
            E::IfExp(a, c, b) => {
                let cs = self.truthy(c);
                let x = self.coerce(a, &e.ty);
                let y = self.coerce(b, &e.ty);
                format!("({cs} ? {x} : {y})")
            }
            E::Attr(o, n) => {
                if let E::Name(m) = &o.k {
                    if let Some(module) = self.info.modules.get(m).cloned() {
                        return self.lib_attr(&module, n, line);
                    }
                }
                if let Ty::Obj(c) = &o.ty {
                    if self.is_exc(c) {
                        self.err(line, format!("attributo «{n}» di un'eccezione: in C# non ancora convertibile"));
                        return "null".into();
                    }
                }
                let s = self.expr(o);
                let f = self.id(n);
                format!("{s}.{f}")
            }
            E::Index(o, i) => {
                let s = self.expr(o);
                match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let ks = self.coerce(i, &kk);
                        format!("{s}[{ks}]")
                    }
                    Ty::Str => {
                        let ix = self.expr(i);
                        format!("Py.CharAt({s}, {ix})")
                    }
                    _ => {
                        let ix = self.expr(i);
                        format!("Py.Idx({s}, {ix})")
                    }
                }
            }
            E::Slice(o, a, b) => {
                let s = self.expr(o);
                let a = a.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "0".into());
                let b = b.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "long.MaxValue".into());
                if o.ty == Ty::Str {
                    format!("Py.StrSlice({s}, {a}, {b})")
                } else {
                    format!("Py.Slice({s}, {a}, {b})")
                }
            }
            E::ListComp(el, var, it, cond) => {
                let src = if Self::is_range(it) {
                    let E::Call(_, a, _) = &it.k else { unreachable!() };
                    let (x, y, z) = self.range_args(a);
                    format!("Py.RangeIt({x}, {y}, {z})")
                } else {
                    self.as_list(it)
                };
                let elt = el.ty.clone();
                let et = self.cty(&elt, line, "elemento della lista");
                // il parametro della lambda non può avere il nome di una variabile della funzione
                let v = format!("{}_c", self.id(var).trim_start_matches('@'));
                self.renames.push((var.clone(), v.clone()));
                let body = self.coerce(el, &elt);
                let filt = cond.as_ref().map(|c| self.truthy(c));
                self.renames.pop();
                let w = filt.map(|c| format!(".Where({v} => {c})")).unwrap_or_default();
                let sel = if matches!(&el.k, E::Name(n) if n == var) { String::new() } else { format!(".Select({v} => ({et})({body}))") };
                format!("{src}{w}{sel}.ToList()")
            }
            E::Call(f, args, kw) => self.call(f, args, kw, line, &e.ty),
        }
    }

    fn lib_attr(&mut self, m: &str, x: &str, line: usize) -> String {
        match (m, x) {
            ("math", "pi") => "Math.PI".into(),
            ("math", "e") => "Math.E".into(),
            ("math", "inf") => "double.PositiveInfinity".into(),
            _ => {
                self.err(line, format!("«{m}.{x}» usato come valore: non convertibile"));
                "null".into()
            }
        }
    }

    fn lib_call(&mut self, m: &str, x: &str, args: &[Expr], line: usize) -> String {
        let a: Vec<String> = args.iter().map(|y| self.expr(y)).collect();
        let j = a.join(", ");
        match (m, x) {
            ("math", "sqrt") => format!("Py.Sqrt({j})"),
            ("math", "floor") => format!("(long)Math.Floor((double)({j}))"),
            ("math", "ceil") => format!("(long)Math.Ceiling((double)({j}))"),
            ("math", "fabs") => format!("Math.Abs((double)({j}))"),
            ("math", "pow") => format!("Math.Pow({j})"),
            ("math", "hypot") => format!("Math.Sqrt(Math.Pow({}, 2) + Math.Pow({}, 2))", a[0], a[1]),
            ("math", "sin") => format!("Math.Sin({j})"),
            ("math", "cos") => format!("Math.Cos({j})"),
            ("math", "tan") => format!("Math.Tan({j})"),
            ("math", "exp") => format!("Math.Exp({j})"),
            ("math", "log10") => format!("Math.Log10({j})"),
            ("math", "log") if a.len() == 2 => format!("(Py.Log({}) / Py.Log({}))", a[0], a[1]),
            ("math", "log") => format!("Py.Log({j})"),
            ("math", "gcd") => format!("Py.Gcd({j})"),
            ("math", "isqrt") => format!("(long)Math.Floor(Math.Sqrt({j}))"),
            ("random", "randint") => {
                self.change("random.randint → System.Random (numeri casuali diversi da quelli di Python)");
                format!("Py.Randint({j})")
            }
            ("random", "random") => "Py.Random()".into(),
            ("random", "choice") => format!("Py.Choice({j})"),
            ("random", "seed") => {
                self.warn(line, "random.seed(): C# usa un generatore diverso da Python, quindi i numeri casuali sono diversi anche con lo stesso seme");
                format!("Py.Seed({j})")
            }
            ("sys", "exit") => format!("Py.Exit({})", if a.is_empty() { "0".into() } else { j }),
            _ => {
                self.err(line, format!("«{m}.{x}»: non convertibile"));
                "null".into()
            }
        }
    }

    fn num(&mut self, e: &Expr, float: bool) -> String {
        let s = self.expr(e);
        if float && e.ty == Ty::Int {
            format!("(double)({s})")
        } else {
            s
        }
    }

    fn bin(&mut self, op: BinOp, a: &Expr, b: &Expr, line: usize, ty: &Ty) -> String {
        let ints = matches!((&a.ty, &b.ty), (Ty::Int | Ty::Bool, Ty::Int | Ty::Bool));
        let float = *ty == Ty::Float || a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            BinOp::Add => match (&a.ty, &b.ty) {
                (Ty::List(_), _) => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("Py.Concat({x}, {y})")
                }
                _ => {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    format!("({x} + {y})")
                }
            },
            BinOp::Sub => {
                let x = self.num(a, float);
                let y = self.num(b, float);
                format!("({x} - {y})")
            }
            BinOp::Mul => match (&a.ty, &b.ty) {
                (Ty::Str, _) | (_, Ty::Str) | (Ty::List(_), _) | (_, Ty::List(_)) => {
                    let (s, n) = if matches!(a.ty, Ty::Str | Ty::List(_)) { (a, b) } else { (b, a) };
                    let s = self.expr(s);
                    let n = self.expr(n);
                    format!("Py.Repeat({s}, {n})")
                }
                // Python non ha limiti sugli interi: in C# si avvisa invece di sbagliare in silenzio
                _ if ints => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("checked({x} * {y})")
                }
                _ => {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("({x} * {y})")
                }
            },
            BinOp::Div => {
                let x = self.num(a, true);
                let y = self.num(b, true);
                format!("Py.Div({x}, {y})")
            }
            BinOp::FloorDiv | BinOp::Mod => {
                let name = if op == BinOp::Mod { "Py.Mod" } else { "Py.FloorDiv" };
                let x = self.num(a, !ints);
                let y = self.num(b, !ints);
                format!("{name}({x}, {y})")
            }
            BinOp::Pow => {
                if *ty == Ty::Int {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("Py.Ipow({x}, {y})")
                } else {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("Math.Pow({x}, {y})")
                }
            }
            _ => {
                if !ints {
                    self.err(line, "operazione sui bit tra valori che non sono interi: non convertibile");
                }
                let x = self.expr(a);
                let y = self.expr(b);
                match op {
                    BinOp::BitAnd => format!("({x} & {y})"),
                    BinOp::BitOr => format!("({x} | {y})"),
                    BinOp::BitXor => format!("({x} ^ {y})"),
                    BinOp::Shl => format!("({x} << (int)({y}))"),
                    _ => format!("({x} >> (int)({y}))"),
                }
            }
        }
    }

    fn cmp1(&mut self, a: &Expr, op: CmpOp, b: &Expr) -> String {
        let num = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool);
        let float = a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            CmpOp::Eq | CmpOp::Ne | CmpOp::Is | CmpOp::IsNot => {
                let neg = matches!(op, CmpOp::Ne | CmpOp::IsNot);
                let o = if neg { "!=" } else { "==" };
                if matches!(b.k, E::None) || matches!(a.k, E::None) {
                    let x = if matches!(a.k, E::None) { b } else { a };
                    if is_prim(&x.ty) {
                        self.err(a.line, "confronto con None di un numero: in C# non ancora convertibile");
                        return "false".into();
                    }
                    let s = self.expr(x);
                    return format!("({s} {o} null)");
                }
                if (num(&a.ty) && num(&b.ty)) || (a.ty == Ty::Str && b.ty == Ty::Str) || matches!(op, CmpOp::Is | CmpOp::IsNot) || matches!(a.ty, Ty::Obj(_)) {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    return format!("({x} {o} {y})");
                }
                let x = self.anyv(a);
                let y = self.anyv(b);
                format!("{}Py.Eq({x}, {y})", if neg { "!" } else { "" })
            }
            CmpOp::In | CmpOp::NotIn => {
                let neg = if op == CmpOp::NotIn { "!" } else { "" };
                let ys = self.expr(b);
                match &b.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let x = self.coerce(a, &kk);
                        format!("{neg}{ys}.ContainsKey({x})")
                    }
                    Ty::Str => {
                        let x = self.expr(a);
                        format!("{neg}{ys}.Contains({x})")
                    }
                    _ => {
                        let et = Self::elem_ty(&b.ty);
                        let x = self.coerce(a, &et);
                        format!("{neg}Py.In({ys}, {x})")
                    }
                }
            }
            _ => {
                let o = match op {
                    CmpOp::Lt => "<",
                    CmpOp::Le => "<=",
                    CmpOp::Gt => ">",
                    _ => ">=",
                };
                if a.ty == Ty::Str && b.ty == Ty::Str {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    return format!("(string.CompareOrdinal({x}, {y}) {o} 0)");
                }
                if !num(&a.ty) || !num(&b.ty) || a.ty == Ty::Bool {
                    let x = self.anyv(a);
                    let y = self.anyv(b);
                    if matches!(a.ty, Ty::List(_)) && a.ty == b.ty {
                        return format!("(Py.Cmp({x}, {y}) {o} 0)");
                    }
                    self.err(a.line, format!("confronto «{o}» tra {} e {}: non convertibile", a.ty.name(), b.ty.name()));
                    return "false".into();
                }
                let x = self.num(a, float);
                let y = self.num(b, float);
                format!("({x} {o} {y})")
            }
        }
    }

    fn cmp(&mut self, a: &Expr, v: &[(CmpOp, Expr)]) -> String {
        if v.len() == 1 {
            return self.cmp1(a, v[0].0, &v[0].1);
        }
        let mut parts = Vec::new();
        let mut left = a.clone();
        for (op, b) in v {
            if !matches!(b.k, E::Name(_) | E::Int(_) | E::Float(_) | E::Str(_)) {
                self.warn(b.line, "confronto a catena con un'espressione al centro: in C# viene calcolata due volte");
            }
            parts.push(self.cmp1(&left, *op, b));
            left = b.clone();
        }
        format!("({})", parts.join(" && "))
    }

    fn find_func(&self, class: Option<&str>, name: &str) -> Option<Func> {
        let body = &self.module_body;
        let in_body = |class: Option<&str>| -> Option<Func> {
            for s in body {
                match (&s.k, class) {
                    (S::Def(f), None) if f.name == name => return Some((**f).clone()),
                    (S::Class(c), Some(cn)) if c.name == cn => {
                        if let Some(m) = c.methods.iter().find(|m| m.name == name) {
                            return Some(m.clone());
                        }
                    }
                    _ => {}
                }
            }
            None
        };
        match class {
            None => in_body(None),
            Some(c) => self.ancestors(c).iter().find_map(|k| in_body(Some(k))),
        }
    }

    fn args_for(&mut self, class: Option<&str>, name: &str, args: &[Expr], kw: &[(String, Expr)]) -> String {
        let def = self.find_func(class, name);
        let skip = if class.is_some() { 1 } else { 0 };
        let mut a = Vec::new();
        for (i, x) in args.iter().enumerate() {
            let pt = def.as_ref().and_then(|f| f.ptys.get(i + skip).cloned()).unwrap_or(Ty::Unknown);
            a.push(self.coerce(x, &pt));
        }
        if let Some(f) = &def {
            let params: Vec<_> = f.params.iter().skip(skip).cloned().collect();
            for (i, (p, d, _)) in params.iter().enumerate().skip(a.len()) {
                let pt = f.ptys.get(i + skip).cloned().unwrap_or(Ty::Unknown);
                if let Some((_, v)) = kw.iter().find(|k| &k.0 == p) {
                    let s = self.coerce(v, &pt);
                    a.push(s);
                } else if let Some(d) = d {
                    let s = self.coerce(d, &pt);
                    a.push(s);
                }
            }
        }
        a.join(", ")
    }

    fn exc_new(&mut self, name: &str, args: &[Expr]) -> String {
        let msg = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
        format!("new PyExc({}, {msg})", cs_str(name))
    }

    fn call(&mut self, f: &Expr, args: &[Expr], kw: &[(String, Expr)], line: usize, ty: &Ty) -> String {
        if let E::Attr(o, m) = &f.k {
            if let E::Name(mn) = &o.k {
                if let Some(module) = self.info.modules.get(mn).cloned() {
                    return self.lib_call(&module, m, args, line);
                }
            }
            if let E::Call(sf, sa, _) = &o.k {
                if matches!(&sf.k, E::Name(n) if n == "super") && sa.is_empty() {
                    let cls = self.class.clone().unwrap_or_default();
                    let base = self.info.classes.get(&cls).and_then(|c| c.base.clone()).unwrap_or_default();
                    if m == "__init__" {
                        self.err(line, "super().__init__(…) deve essere la prima istruzione di __init__ per diventare «: base(…)» in C#");
                        return String::new();
                    }
                    let a = self.args_for(Some(&base), m, args, kw);
                    let mm = self.mname(m);
                    return format!("base.{mm}({a})");
                }
            }
            if let Ty::Obj(c) = &o.ty {
                let c = c.clone();
                if self.is_exc(&c) {
                    self.err(line, format!("metodo «{m}» di un'eccezione: in C# non ancora convertibile"));
                    return "null".into();
                }
                let s = self.expr(o);
                let a = self.args_for(Some(&c), m, args, kw);
                let mm = self.mname(m);
                return format!("{s}.{mm}({a})");
            }
            return self.method(o, m, args, kw, line);
        }
        let E::Name(name) = &f.k else {
            self.err(line, "chiamata di un valore che non è una funzione: non convertibile");
            return "null".into();
        };
        if self.info.funcs.contains_key(name) {
            let a = self.args_for(None, name, args, kw);
            let n = self.id(name);
            return format!("{n}({a})");
        }
        if self.info.classes.contains_key(name) {
            if self.is_exc(name) {
                return self.exc_new(name, args);
            }
            let a = self.args_for(Some(name), "__init__", args, kw);
            let n = self.id(name);
            return format!("new {n}({a})");
        }
        if EXC.contains(&name.as_str()) {
            return self.exc_new(name, args);
        }
        if let Some((m, x)) = self.info.from_names.get(name).cloned() {
            return self.lib_call(&m, &x, args, line);
        }
        let t0 = args.first().map(|x| x.ty.clone()).unwrap_or(Ty::Unknown);
        match name.as_str() {
            "print" => {
                let sep = kw.iter().find(|k| k.0 == "sep").map(|k| self.expr(&k.1));
                let end = kw.iter().find(|k| k.0 == "end").map(|k| self.expr(&k.1));
                // in Python print riceve prima tutti i valori e poi li scrive: se un argomento
                // cambia una lista che è anche stampata (print(l, l.pop())), conta il valore finale
                let mutable = args.iter().any(|x| matches!(x.ty, Ty::List(_) | Ty::Dict(..) | Ty::Obj(_)));
                let calls = args.iter().any(|x| format!("{x:?}").contains("Call("));
                let parts: Vec<String> = if mutable && calls && args.len() > 1 {
                    let mut v = Vec::new();
                    for x in args {
                        if x.ty == Ty::None {
                            let s = self.expr(x);
                            if !matches!(x.k, E::None) {
                                self.line(format!("{s};"));
                            }
                            v.push("\"None\"".to_string());
                            continue;
                        }
                        let val = self.expr(x);
                        let t = self.tmpv();
                        let ct = self.cty(&x.ty, line, "valore");
                        self.line(format!("{ct} {t} = {val};"));
                        let n = Expr { k: E::Name(t.clone()), line: x.line, ty: x.ty.clone() };
                        self.renames.push((t.clone(), t.clone()));
                        v.push(self.py_str(&n));
                        self.renames.pop();
                    }
                    v
                } else {
                    args.iter().map(|x| self.py_str(x)).collect()
                };
                let body = match parts.len() {
                    0 => "\"\"".to_string(),
                    1 => parts[0].clone(),
                    _ => format!("string.Join({}, {})", sep.unwrap_or_else(|| "\" \"".into()), parts.join(", ")),
                };
                format!("Py.Print({body} + {})", end.unwrap_or_else(|| "\"\\n\"".into()))
            }
            "input" => {
                let p = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                format!("Py.Input({p})")
            }
            "len" => {
                let s = self.expr(&args[0]);
                if t0 == Ty::Str { format!("Py.Len({s})") } else { format!("(long)({s}).Count") }
            }
            "int" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => s,
                    Ty::Float => format!("(long)({s})"),
                    Ty::Bool => format!("(({s}) ? 1L : 0L)"),
                    _ => format!("Py.Int({s})"),
                }
            }
            "float" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => format!("(double)({s})"),
                    Ty::Float => s,
                    _ => format!("Py.Float({s})"),
                }
            }
            "str" => self.py_str(&args[0]),
            "repr" => {
                let s = self.anyv(&args[0]);
                format!("Py.Repr({s})")
            }
            "bool" => self.truthy(&args[0]),
            "abs" => {
                let s = self.expr(&args[0]);
                format!("Math.Abs({s})")
            }
            "round" => {
                if args.len() == 1 {
                    let s = self.expr(&args[0]);
                    if t0 == Ty::Int { s } else { format!("Py.Round({s})") }
                } else {
                    let s = self.num(&args[0], true);
                    let n = self.expr(&args[1]);
                    format!("Py.Round({s}, {n})")
                }
            }
            "min" | "max" => {
                let f = if name == "min" { "Py.Min" } else { "Py.Max" };
                if args.len() == 1 {
                    let src = self.as_list(&args[0]);
                    format!("{f}({src})")
                } else {
                    if matches!(ty, Ty::Mixed) {
                        self.err(line, format!("{name}() tra interi e decimali: in Python il tipo del risultato dipende dal valore, in C# no; converti prima con float()"));
                    }
                    let t = self.cty(ty, line, "valore");
                    let a: Vec<String> = args.iter().map(|x| self.coerce(x, ty)).collect();
                    format!("{f}(new List<{t}> {{ {} }})", a.join(", "))
                }
            }
            "sum" => {
                let s = self.as_list(&args[0]);
                format!("{s}.Sum()")
            }
            "range" => {
                let (x, y, z) = self.range_args(args);
                format!("Py.Range({x}, {y}, {z})")
            }
            "sorted" | "reversed" => {
                let src = self.as_list(&args[0]);
                if name == "reversed" {
                    return format!("Py.Reversed({src})");
                }
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("Py.Sorted({src}, {rev})")
            }
            "list" => {
                if args.is_empty() {
                    let t = self.cty(ty, line, "lista");
                    format!("new {t}()")
                } else {
                    let src = self.as_list(&args[0]);
                    if matches!(args[0].ty, Ty::List(_)) {
                        let t = self.cty(ty, line, "lista");
                        format!("new {t}({src})")
                    } else {
                        src
                    }
                }
            }
            "dict" => {
                let t = self.cty(ty, line, "dizionario");
                format!("new {t}()")
            }
            "ord" => {
                let s = self.expr(&args[0]);
                format!("Py.Ord({s})")
            }
            "chr" => {
                let s = self.expr(&args[0]);
                format!("Py.Chr({s})")
            }
            "pow" => {
                if *ty == Ty::Int {
                    let x = self.expr(&args[0]);
                    let y = self.expr(&args[1]);
                    format!("Py.Ipow({x}, {y})")
                } else {
                    let x = self.num(&args[0], true);
                    let y = self.num(&args[1], true);
                    format!("Math.Pow({x}, {y})")
                }
            }
            _ => {
                self.err(line, format!("funzione «{name}()»: non convertibile in C#"));
                "null".into()
            }
        }
    }

    fn method(&mut self, o: &Expr, m: &str, args: &[Expr], kw: &[(String, Expr)], line: usize) -> String {
        let s = self.expr(o);
        let (kt, et) = match &o.ty {
            Ty::List(e) => (Ty::Int, (**e).clone()),
            Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
            _ => (Ty::Unknown, Ty::Unknown),
        };
        let raw: Vec<String> = args.iter().map(|x| self.expr(x)).collect();
        let a0 = raw.first().cloned().unwrap_or_default();
        match (&o.ty, m) {
            (Ty::Str, "upper") => format!("{s}.ToUpperInvariant()"),
            (Ty::Str, "lower") => format!("{s}.ToLowerInvariant()"),
            (Ty::Str, "strip" | "lstrip" | "rstrip") => {
                let how = match m {
                    "lstrip" => 1,
                    "rstrip" => 2,
                    _ => 0,
                };
                format!("Py.Strip({s}, {}, {how})", if raw.is_empty() { "null" } else { &a0 })
            }
            (Ty::Str, "replace") => format!("Py.Replace({s}, {a0}, {})", raw[1]),
            (Ty::Str, "split") if raw.is_empty() => format!("Py.Split({s})"),
            (Ty::Str, "split") => format!("Py.Split({s}, {a0})"),
            (Ty::Str, "join") => {
                let src = self.as_list(&args[0]);
                format!("string.Join({s}, {src})")
            }
            (Ty::Str, "find") => format!("Py.Find({s}, {a0})"),
            (Ty::Str, "index") => format!("Py.SIndex({s}, {a0})"),
            (Ty::Str, "count") => format!("Py.SCount({s}, {a0})"),
            (Ty::Str, "startswith") => format!("{s}.StartsWith({a0}, StringComparison.Ordinal)"),
            (Ty::Str, "endswith") => format!("{s}.EndsWith({a0}, StringComparison.Ordinal)"),
            (Ty::Str, "isdigit") => format!("Py.IsDigit({s})"),
            (Ty::Str, "isalpha") => format!("Py.IsAlpha({s})"),
            (Ty::Str, "isspace") => format!("Py.IsSpace({s})"),
            (Ty::Str, "isupper") => format!("Py.IsUpper({s})"),
            (Ty::Str, "islower") => format!("Py.IsLower({s})"),
            (Ty::Str, "title") => format!("Py.Title({s})"),
            (Ty::Str, "capitalize") => format!("Py.Capitalize({s})"),
            (Ty::Str, "zfill") => format!("Py.Zfill({s}, {a0})"),
            (Ty::Str, "ljust") => format!("Py.Ljust({s}, {a0})"),
            (Ty::Str, "rjust") => format!("Py.Rjust({s}, {a0})"),
            (Ty::Str, "center") => format!("Py.Center({s}, {a0})"),
            (Ty::List(_), "append") => {
                let v = self.coerce(&args[0], &et);
                format!("{s}.Add({v})")
            }
            (Ty::List(_), "extend") => format!("Py.Extend({s}, {a0})"),
            (Ty::List(_), "insert") => {
                let v = self.coerce(&args[1], &et);
                format!("Py.Insert({s}, {a0}, {v})")
            }
            (Ty::List(_), "pop") => {
                if raw.is_empty() { format!("Py.Pop({s})") } else { format!("Py.Pop({s}, {a0})") }
            }
            (Ty::List(_), "remove" | "index" | "count") => {
                let v = self.coerce(&args[0], &et);
                let f = match m {
                    "remove" => "Remove",
                    "index" => "Index",
                    _ => "Count",
                };
                format!("Py.{f}({s}, {v})")
            }
            (Ty::List(_), "clear") => format!("{s}.Clear()"),
            (Ty::List(_), "reverse") => format!("{s}.Reverse()"),
            (Ty::List(_), "copy") => {
                let t = self.cty(&o.ty, line, "lista");
                format!("new {t}({s})")
            }
            (Ty::List(_), "sort") => {
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("Py.Sort({s}, {rev})")
            }
            (Ty::Dict(..), "get") if args.len() == 1 => {
                self.warn(line, "d.get(chiave) senza valore predefinito: se la chiave manca Python dà None, in C# il programma si ferma con KeyError");
                let k = self.coerce(&args[0], &kt);
                format!("{s}[{k}]")
            }
            (Ty::Dict(..), "get") => {
                let k = self.coerce(&args[0], &kt);
                let d = self.coerce(&args[1], &et);
                format!("{s}.Get({k}, {d})")
            }
            (Ty::Dict(..), "keys") => format!("{s}.Keys()"),
            (Ty::Dict(..), "values") => format!("{s}.Values()"),
            (Ty::Dict(..), "clear") => format!("{s}.Clear()"),
            (Ty::Dict(..), "pop") => {
                let k = self.coerce(&args[0], &kt);
                format!("{s}.Pop({k})")
            }
            (Ty::Dict(..), "update") => format!("{s}.Update({a0})"),
            _ => {
                self.err(line, format!("metodo «.{m}()» su {}: non convertibile in C#", o.ty.name()));
                "null".into()
            }
        }
    }

    // ----------------------------------------------------------- istruzioni

    fn local_ty(&self, n: &str) -> Ty {
        self.info
            .scopes
            .get(&self.scope)
            .and_then(|s| s.get(n))
            .or_else(|| self.info.scopes.get("").and_then(|s| s.get(n)))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }
    fn attr_ty(&self, o: &Expr, f: &str) -> Ty {
        if let Ty::Obj(c) = &o.ty {
            for k in self.ancestors(c) {
                if let Some(t) = self.info.classes.get(&k).and_then(|ci| ci.fields.iter().find(|x| x.0 == f)) {
                    return t.1.clone();
                }
            }
        }
        Ty::Unknown
    }
    fn target_ty(&self, t: &Target) -> Ty {
        match t {
            Target::Name(n) => self.local_ty(n),
            Target::Attr(o, f) => self.attr_ty(o, f),
            Target::Index(o, _) => match &o.ty {
                Ty::List(e) => (**e).clone(),
                Ty::Dict(_, v) => (**v).clone(),
                _ => Ty::Unknown,
            },
            Target::Tuple(_) => Ty::Unknown,
        }
    }

    fn assign(&mut self, t: &Target, val: String, line: usize) {
        match t {
            Target::Name(n) => {
                if n == "_" {
                    self.line(format!("_ = {val};"));
                    return;
                }
                let id = self.id(n);
                self.line(format!("{id} = {val};"));
            }
            Target::Attr(o, f) => {
                let s = self.expr(o);
                let f = self.id(f);
                self.line(format!("{s}.{f} = {val};"));
            }
            Target::Index(o, i) => {
                let s = self.expr(o);
                match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let ks = self.coerce(i, &kk);
                        self.line(format!("{s}[{ks}] = {val};"));
                    }
                    _ => {
                        let ix = self.expr(i);
                        self.line(format!("Py.SetIdx({s}, {ix}, {val});"));
                    }
                }
            }
            Target::Tuple(_) => self.err(line, "assegnazione multipla da una lista: in C# scrivila una variabile per volta"),
        }
    }

    fn comment(&mut self, c: &Option<String>) {
        if let (Some(c), true) = (c, self.opt.keep_comments) {
            if let Some(l) = self.out.last_mut() {
                l.push_str(&format!(" // {c}"));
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
        match &s.k {
            S::Comment(c) => {
                if self.opt.keep_comments {
                    self.line(format!("// {c}"));
                }
            }
            S::Pass | S::Global(_) | S::Import(..) | S::FromImport(..) | S::Def(_) | S::Class(_) => {}
            S::Break | S::Continue => {
                if self.in_finally > 0 {
                    self.err(line, "break/continue dentro finally: in C# non si può uscire da un finally");
                }
                self.line(if matches!(s.k, S::Break) { "break;" } else { "continue;" });
            }
            S::Expr(e) => {
                if let E::Str(_) = e.k {
                    return;
                }
                let x = self.expr(e);
                if x.is_empty() {
                    return;
                }
                // in C# solo chiamate e assegnazioni possono stare da sole su una riga
                if matches!(e.k, E::Call(..)) && (e.ty == Ty::None || x.ends_with(')')) {
                    self.line(format!("{x};"));
                } else {
                    self.line(format!("_ = {x};"));
                }
                self.comment(&s.comment);
            }
            S::Assign(t, v, _) => {
                if let (Target::Tuple(ts), E::Tuple(vs)) = (t, &v.k) {
                    if ts.len() == vs.len() {
                        // a, b = b, a: prima tutti i valori, poi le assegnazioni
                        let mut tmps = Vec::new();
                        for (x, y) in ts.iter().zip(vs.iter()) {
                            let w = self.target_ty(x);
                            let val = self.coerce(y, &w);
                            let ct = self.cty(&w, line, "valore");
                            let tv = self.tmpv();
                            self.line(format!("{ct} {tv} = {val};"));
                            tmps.push(tv);
                        }
                        for (x, tv) in ts.iter().zip(tmps) {
                            self.assign(x, tv, line);
                        }
                        self.comment(&s.comment);
                        return;
                    }
                }
                let want = self.target_ty(t);
                let val = self.coerce(v, &want);
                self.assign(t, val, line);
                self.comment(&s.comment);
            }
            S::AugAssign(t, op, v) => {
                let cur = match t {
                    Target::Name(n) => Expr { k: E::Name(n.clone()), line, ty: self.local_ty(n) },
                    Target::Attr(o, f) => Expr { k: E::Attr(Box::new(o.clone()), f.clone()), line, ty: self.attr_ty(o, f) },
                    Target::Index(o, i) => {
                        let et = self.target_ty(t);
                        Expr { k: E::Index(Box::new(o.clone()), Box::new(i.clone())), line, ty: et }
                    }
                    Target::Tuple(_) => return,
                };
                let rt = super::infer::bin_ty(*op, &cur.ty, &v.ty).unwrap_or(Ty::Mixed);
                if rt == Ty::Float && cur.ty == Ty::Int {
                    self.err(line, "una variabile intera diventa decimale: in C# una variabile ha un solo tipo; inizializzala con un decimale (per esempio 0.0)");
                }
                if matches!(cur.ty, Ty::List(_)) && *op == BinOp::Add {
                    // l += altra: in Python la lista cambia sul posto (chi la condivide vede il cambio)
                    let l = self.expr(&cur);
                    let o = self.expr(v);
                    self.line(format!("Py.Extend({l}, {o});"));
                    return;
                }
                let simple = matches!(t, Target::Name(_) | Target::Attr(..))
                    && matches!(op, BinOp::Add | BinOp::Sub)
                    && ((cur.ty.is_num() && v.ty.is_num() && !(cur.ty == Ty::Int && v.ty == Ty::Float)) || (cur.ty == Ty::Str && *op == BinOp::Add));
                if simple {
                    let lhs = self.expr(&cur);
                    let rhs = self.coerce(v, &cur.ty);
                    self.line(format!("{lhs} {}= {rhs};", if *op == BinOp::Add { "+" } else { "-" }));
                } else {
                    let val = self.bin(*op, &cur, v, line, &rt);
                    self.assign(t, val, line);
                }
                self.comment(&s.comment);
            }
            S::If(arms, els) => {
                for (i, (c, b)) in arms.iter().enumerate() {
                    let main_check = matches!(&c.k, E::Cmp(a, v) if matches!(&a.k, E::Name(n) if n == "__name__") && v.len() == 1 && matches!(&v[0].1.k, E::Str(s) if s == "__main__"));
                    let cs = if main_check { "true".to_string() } else { self.truthy(c) };
                    if i == 0 {
                        self.line(format!("if ({cs})"));
                    } else {
                        self.line(format!("else if ({cs})"));
                    }
                    self.line("{");
                    self.comment(&s.comment);
                    self.block(b);
                    self.line("}");
                }
                if !els.is_empty() {
                    self.line("else");
                    self.line("{");
                    self.block(els);
                    self.line("}");
                }
            }
            S::While(c, b) => {
                let cs = if matches!(c.k, E::Bool(true)) { "true".to_string() } else { self.truthy(c) };
                self.line(format!("while ({cs})"));
                self.line("{");
                self.block(b);
                self.line("}");
            }
            S::For(vars, it, b) => self.for_loop(vars, it, b, line),
            S::Return(v) => {
                if self.in_finally > 0 {
                    self.err(line, "return dentro finally: in C# non si può uscire da un finally");
                }
                match v {
                    Some(e) if self.ret != Ty::None => {
                        let r = self.ret.clone();
                        let x = self.coerce(e, &r);
                        self.line(format!("return {x};"));
                    }
                    _ => self.line("return;"),
                }
            }
            S::Raise(v) => match v {
                Some(e) => {
                    let x = self.expr(e);
                    self.line(format!("throw {x};"));
                }
                None => self.line("throw;"),
            },
            S::Try(b, hs, fin) => {
                self.line("try");
                self.line("{");
                self.block(b);
                self.line("}");
                // un nome diverso per ogni try: un try dentro un except non può riusarlo
                let xv = format!("x{}", self.tmpv());
                for h in hs {
                    let cond = match &h.kind {
                        None => None,
                        Some(k) if k == "Exception" => None,
                        Some(k) => Some(format!(" when (Py.Exc({xv}).Is({}))", cs_str(k), xv = xv)),
                    };
                    self.line(format!("catch (Exception {xv}){}", cond.clone().unwrap_or_default(), xv = xv));
                    self.line("{");
                    self.ind += 1;
                    if let Some(v) = &h.var {
                        let id = self.id(v);
                        self.line(format!("{id} = Py.Exc({xv});"));
                    }
                    self.ind -= 1;
                    self.block(&h.body);
                    self.line("}");
                    if cond.is_none() {
                        break;
                    }
                }
                if !fin.is_empty() {
                    self.line("finally");
                    self.line("{");
                    self.in_finally += 1;
                    self.block(fin);
                    self.in_finally -= 1;
                    self.line("}");
                }
            }
            S::Assert(c, m) => {
                let cs = self.truthy(c);
                let msg = m.as_ref().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                self.line(format!("if (!{cs}) throw new PyExc(\"AssertionError\", {msg});"));
            }
        }
    }

    fn set_loop_var(&mut self, n: &str, val: String) {
        if n == "_" {
            return;
        }
        let id = self.id(n);
        self.line(format!("    {id} = {val};"));
    }

    fn for_loop(&mut self, vars: &[String], it: &Expr, b: &[Stmt], line: usize) {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") && vars.len() == 1 {
                let (start, end, step) = self.range_args(a);
                let lv = self.tmpv();
                if let Ok(st) = step.parse::<i64>() {
                    if st == 0 {
                        self.err(line, "range() con passo zero");
                        return;
                    }
                    let en = self.tmpv();
                    let cmp = if st < 0 { ">" } else { "<" };
                    self.line(format!("for (long {lv} = {start}, {en} = {end}; {lv} {cmp} {en}; {lv} += {st})"));
                } else {
                    self.line(format!("foreach (long {lv} in Py.RangeIt({start}, {end}, {step}))"));
                }
                self.line("{");
                self.set_loop_var(&vars[0], lv);
                self.block(b);
                self.line("}");
                return;
            }
        }
        let is_enum = matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "enumerate"));
        let is_items = matches!(&it.k, E::Call(f, a, _) if a.is_empty() && matches!(&f.k, E::Attr(_, m) if m == "items"));
        if is_items && vars.len() == 2 {
            let E::Call(f, _, _) = &it.k else { return };
            let E::Attr(o, _) = &f.k else { return };
            let src = self.expr(o);
            let k = self.tmpv();
            let v = self.tmpv();
            self.line(format!("foreach (var ({k}, {v}) in {src}.Items())"));
            self.line("{");
            self.set_loop_var(&vars[0], k);
            self.set_loop_var(&vars[1], v);
            self.block(b);
            self.line("}");
            return;
        }
        if is_enum && vars.len() == 2 {
            let E::Call(_, a, _) = &it.k else { return };
            let src = self.as_list(&a[0]);
            let s = self.tmpv();
            let k = self.tmpv();
            self.line(format!("var {s} = {src};"));
            self.line(format!("for (int {k} = 0; {k} < {s}.Count; {k}++)"));
            self.line("{");
            self.set_loop_var(&vars[0], k.clone());
            self.set_loop_var(&vars[1], format!("{s}[{k}]"));
            self.block(b);
            self.line("}");
            return;
        }
        if is_enum || is_items {
            self.err(line, "enumerate()/items() con una sola variabile: in C# non ancora convertibile");
            return;
        }
        let src = self.as_list(it);
        let s = self.tmpv();
        let k = self.tmpv();
        // come Python: la lista si scorre mentre cambia (gli elementi aggiunti vengono visitati)
        self.line(format!("var {s} = {src};"));
        self.line(format!("for (int {k} = 0; {k} < {s}.Count; {k}++)"));
        self.line("{");
        if vars.len() == 1 {
            self.set_loop_var(&vars[0], format!("{s}[{k}]"));
        } else {
            for (i, v) in vars.iter().enumerate() {
                self.set_loop_var(v, format!("Py.Idx({s}[{k}], {i})"));
            }
        }
        self.block(b);
        self.line("}");
    }

    /// variabili locali della funzione (tutte all'inizio, come valgono in Python)
    fn declare_locals(&mut self, scope: &str, skip: &[String], line: usize, body: &[Stmt]) {
        let mut assigned = Vec::new();
        super::gen_js::assigned_in(body, &mut assigned);
        assigned.extend(super::gen_js::handler_vars(body));
        let vars: Vec<(String, Ty)> = self.info.scopes.get(scope).map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        for (n, t) in vars {
            if !assigned.contains(&n) || skip.contains(&n) || n == "self" || n == "_" || self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) {
                continue;
            }
            if self.info.globals_in.get(scope).is_some_and(|g| g.contains(&n)) {
                continue;
            }
            let ct = self.cty(&t, line, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            self.line(format!("{ct} {id} = {};", Self::default_val(&t)));
        }
    }

    fn params(&mut self, f: &Func, skip: usize) -> String {
        let mut ps = Vec::new();
        for (i, (p, _, _)) in f.params.iter().enumerate().skip(skip) {
            let t = f.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
            let ct = self.cty(&t, f.line, &format!("il parametro «{p}» di «{}»", f.name));
            let id = self.id(p);
            ps.push(format!("{ct} {id}"));
        }
        ps.join(", ")
    }
    fn mname(&mut self, m: &str) -> String {
        let n = self.id(m);
        // un membro non può avere il nome della sua classe
        if self.info.classes.contains_key(&n) {
            return format!("{n}_");
        }
        n
    }

    fn ends(b: &[Stmt]) -> bool {
        match b.iter().rev().find(|s| !matches!(s.k, S::Comment(_))).map(|s| &s.k) {
            Some(S::Return(_) | S::Raise(_)) => true,
            Some(S::If(arms, els)) => !els.is_empty() && arms.iter().all(|(_, x)| Self::ends(x)) && Self::ends(els),
            Some(S::While(c, b)) => matches!(c.k, E::Bool(true)) && !format!("{b:?}").contains("Break"),
            _ => false,
        }
    }

    /// corpo di una funzione o di un metodo (dopo la riga con il nome)
    fn body(&mut self, f: &Func, skip_first: bool) {
        self.line("{");
        self.ind += 1;
        let params: Vec<String> = f.params.iter().map(|p| p.0.clone()).collect();
        let scope = self.scope.clone();
        self.declare_locals(&scope, &params, f.line, &f.body);
        for (i, s) in f.body.iter().enumerate() {
            if skip_first && i == 0 {
                continue;
            }
            self.stmt(s);
        }
        if self.ret != Ty::None && !Self::ends(&f.body) {
            self.line("throw new PyExc(\"RuntimeError\", \"la funzione è finita senza return (in Python darebbe None)\");");
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
    }

    fn doc(&mut self, d: &Option<String>) {
        if let (Some(d), true) = (d, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("/// {}", l.trim()));
            }
        }
    }

    fn func(&mut self, f: &Func) {
        let saved = (self.scope.clone(), self.tmp, self.ret.clone());
        self.scope = f.name.clone();
        self.ret = f.ret.clone();
        self.doc(&f.doc);
        let rt = self.cty(&f.ret, f.line, &format!("il valore restituito da «{}»", f.name));
        let ps = self.params(f, 0);
        let n = self.id(&f.name);
        self.line(format!("public static {rt} {n}({ps})"));
        self.body(f, false);
        self.scope = saved.0;
        self.tmp = saved.1;
        self.ret = saved.2;
    }

    fn method_def(&mut self, c: &Class, f: &Func) {
        let saved = (self.scope.clone(), self.tmp, self.ret.clone(), self.class.clone());
        self.scope = format!("{}.{}", c.name, f.name);
        self.class = Some(c.name.clone());
        self.ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        let renamed_self = matches!(f.params.first(), Some((p0, _, _)) if p0 != "self");
        if renamed_self {
            self.renames.push((f.params[0].0.clone(), "this".into()));
        }
        self.doc(&f.doc);
        let cn = self.id(&c.name);
        let ps = self.params(f, 1);
        if f.name == "__init__" {
            // super().__init__(…) come prima istruzione diventa «: base(…)»
            let mut skip_first = false;
            let mut base_call = String::new();
            if let Some(Stmt { k: S::Expr(e), .. }) = f.body.iter().find(|s| !matches!(s.k, S::Comment(_))) {
                if let E::Call(cf, ca, ckw) = &e.k {
                    if let E::Attr(o, m) = &cf.k {
                        if m == "__init__" && matches!(&o.k, E::Call(sf, sa, _) if matches!(&sf.k, E::Name(n) if n == "super") && sa.is_empty()) {
                            let base = c.base.clone().unwrap_or_default();
                            if !self.is_exc(&base) {
                                let a = self.args_for(Some(&base), "__init__", ca, ckw);
                                base_call = format!(" : base({a})");
                            }
                            skip_first = matches!(f.body.first().map(|s| &s.k), Some(S::Expr(_)));
                        }
                    }
                }
            }
            self.line(format!("public {cn}({ps}){base_call}"));
            self.body(f, skip_first);
        } else if f.name == "__str__" {
            self.line("public override string ToString()");
            self.body(f, false);
        } else {
            if f.name.starts_with("__") && f.name.ends_with("__") {
                self.err(f.line, format!("metodo speciale «{}»: non ancora convertibile in C#", f.name));
            }
            let overrides = c.base.as_ref().is_some_and(|b| self.has_method(b, &f.name));
            let rt = self.cty(&self.ret.clone(), f.line, &format!("il valore restituito da «{}»", f.name));
            let mn = self.mname(&f.name);
            self.line(format!("public {} {rt} {mn}({ps})", if overrides { "override" } else { "virtual" }));
            self.body(f, false);
        }
        if renamed_self {
            self.renames.pop();
        }
        self.scope = saved.0;
        self.tmp = saved.1;
        self.ret = saved.2;
        self.class = saved.3;
    }

    fn class(&mut self, c: &Class) {
        if self.is_exc(&c.name) {
            if !c.fields.is_empty() || c.methods.iter().any(|m| m.name != "__init__") {
                self.err(c.line, format!("eccezione «{}» con attributi o metodi: in C# non ancora convertibile (vanno bene le eccezioni con solo «pass»)", c.name));
            }
            return;
        }
        let base = c.base.clone().filter(|b| self.info.classes.contains_key(b));
        if let Some(b) = &c.base {
            if !self.info.classes.contains_key(b) {
                self.err(c.line, format!("classe base «{b}»: non convertibile in C#"));
            }
        }
        self.doc(&c.doc);
        let cn = self.id(&c.name);
        let ext = base.as_ref().map(|b| format!(" : {}", self.id(b))).unwrap_or_default();
        self.line(format!("public class {cn}{ext}"));
        self.line("{");
        self.ind += 1;
        // attributi: quelli che le classi base non hanno già
        let inherited: Vec<String> = base
            .as_ref()
            .map(|b| self.ancestors(b).iter().flat_map(|k| self.info.classes.get(k).map(|ci| ci.fields.iter().map(|f| f.0.clone()).collect::<Vec<_>>()).unwrap_or_default()).collect())
            .unwrap_or_default();
        for (f, t) in &c.fields {
            if inherited.contains(f) {
                continue;
            }
            let ct = self.cty(t, c.line, &format!("l'attributo «{f}»"));
            let id = self.id(f);
            self.line(format!("public {ct} {id};"));
        }
        if !c.fields.is_empty() {
            self.line("");
        }
        let own_init = c.methods.iter().find(|m| m.name == "__init__");
        if let Some(f) = own_init {
            // per le sottoclassi che non chiamano super().__init__ (in Python la base non si inizializza)
            if f.params.len() > 1 {
                self.line(format!("protected {cn}() {{ }}"));
                self.line("");
            }
        } else if let Some(f) = base.as_ref().and_then(|b| self.find_func(Some(b), "__init__")) {
            // nessun __init__: si usa quello della classe base, come in Python
            let ps = self.params(&f, 1);
            let a: Vec<String> = f.params.iter().skip(1).map(|p| self.id(&p.0)).collect();
            self.line(format!("public {cn}({ps}) : base({}) {{ }}", a.join(", ")));
            if f.params.len() > 1 {
                self.line(format!("protected {cn}() {{ }}"));
            }
            self.line("");
        }
        for m in &c.methods {
            self.method_def(c, m);
        }
        if self.out.last().is_some_and(|l| l.trim().is_empty()) {
            self.out.pop();
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
    }

    /// Tutto il file: classe Programma (variabili, classi, funzioni, Main), poi il supporto.
    pub fn module(mut self, m: &Module) -> (String, Vec<Diag>, Vec<String>) {
        self.module_body = m.body.clone();
        if let (Some(d), true) = (&m.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("// {}", l.trim()));
            }
        }
        for u in ["System", "System.Collections.Generic", "System.IO", "System.Linq"] {
            self.line(format!("using {u};"));
        }
        self.line("");
        self.line("#nullable disable");
        let cname = if self.opt.main_class.is_empty() || self.opt.main_class == "Main" { "Programma".to_string() } else { self.opt.main_class.clone() };
        self.line(format!("public static class {cname}"));
        self.line("{");
        self.ind += 1;
        // variabili del programma: campi statici, così le funzioni le vedono come in Python
        let globals: Vec<(String, Ty)> = self.info.scopes.get("").map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let mut any = false;
        for (n, t) in globals {
            if n == "_" || self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) || self.info.from_names.contains_key(&n) {
                continue;
            }
            let ct = self.cty(&t, 0, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            self.line(format!("public static {ct} {id};"));
            any = true;
        }
        if any {
            self.line("");
        }
        for s in &m.body {
            if let S::Class(c) = &s.k {
                self.class(c);
            }
        }
        for s in &m.body {
            if let S::Def(f) = &s.k {
                self.func(f);
            }
        }
        self.line("public static void Main()");
        self.line("{");
        self.line("    Py.Init();");
        let excs: BTreeSet<(String, String)> = self.info.classes.iter().filter(|(_, ci)| ci.is_exc).map(|(k, ci)| (k.clone(), ci.base.clone().unwrap_or_else(|| "Exception".into()))).collect();
        for (k, b) in excs {
            self.line(format!("    Py.AddExc({}, {});", cs_str(&k), cs_str(&b)));
        }
        self.line("    try");
        self.line("    {");
        self.line("        Run();");
        self.line("    }");
        self.line("    catch (Exception e)");
        self.line("    {");
        self.line("        Py.Top(e);");
        self.line("    }");
        self.line("    Console.Out.Flush();");
        self.line("}");
        self.line("");
        self.line("/// il programma (le istruzioni fuori dalle funzioni)");
        self.line("public static void Run()");
        self.line("{");
        self.ind += 1;
        self.scope = String::new();
        for s in &m.body {
            if matches!(s.k, S::Def(_) | S::Class(_)) {
                continue;
            }
            self.stmt(s);
        }
        self.ind -= 1;
        self.line("}");
        self.ind -= 1;
        self.line("}");
        self.line("");
        self.line("#nullable enable");
        let mut text = self.out.join("\n");
        text.push('\n');
        text.push_str(RUNTIME);
        (text, self.diags, self.changes)
    }
}
