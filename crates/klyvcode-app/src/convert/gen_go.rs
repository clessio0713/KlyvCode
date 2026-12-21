//! Generatore Go dalla rappresentazione intermedia.
//!
//! Go ha i tipi fissi (come Java): int → int64, float → float64, list → *List[T],
//! dict → *Dict[K, V] (con l'ordine di inserimento, come Python). Le variabili di una
//! funzione si dichiarano tutte all'inizio (in Python valgono in tutta la funzione), quelle
//! del programma diventano variabili del pacchetto. Le eccezioni viaggiano con panic e
//! try/except diventa una funzione con defer/recover; break, continue e return dentro il
//! try passano con un codice. Le classi con sottoclassi hanno un'interfaccia, così un
//! metodo ridefinito viene chiamato come in Python. Il supporto di Python (go_rt.go) è in
//! fondo al file generato.

use super::infer::{Info, EXC};
use super::ir::*;
use super::Options;
use std::collections::BTreeSet;

pub const RUNTIME: &str = include_str!("go_rt.go");

const RESERVED: &[&str] = &[
    "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for", "func", "go",
    "goto", "if", "import", "interface", "map", "package", "range", "return", "select", "struct", "switch", "type",
    "var", "bool", "int", "int64", "float64", "string", "any", "error", "nil", "true", "false", "len", "cap", "make",
    "new", "append", "copy", "delete", "panic", "recover", "print", "println", "min", "max", "close", "complex",
    "real", "imag", "byte", "rune", "List", "Dict", "PyExc", "NewList", "NewDict", "main", "init", "strings",
    "strconv", "math", "fmt", "os", "bufio", "unicode", "utf8", "rand", "slices", "cmp", "c_", "r_", "self_",
];

pub fn go_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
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

/// try in corso: cicli aperti dentro (break/continue li riguardano) e codici usati
struct Frame {
    loops: usize,
    handler: bool,
    codes: u8,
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
    frames: Vec<Frame>,
    cur_exc: Option<String>,
    module_body: Vec<Stmt>,
    renames: Vec<(String, String)>,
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
            frames: Vec::new(),
            cur_exc: None,
            module_body: Vec::new(),
            renames: Vec::new(),
        }
    }
    fn line(&mut self, s: impl AsRef<str>) {
        self.out.push(format!("{}{}", "\t".repeat(self.ind), s.as_ref()));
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
        let mut s = if self.opt.adapt_names && !n.chars().next().is_some_and(|c| c.is_uppercase()) {
            camel(n)
        } else {
            n.to_string()
        };
        if RESERVED.contains(&s.as_str()) || s.starts_with("py") && s.len() > 2 && s[2..].starts_with(|c: char| c.is_uppercase()) {
            let o = s.clone();
            s.push('_');
            self.change(format!("«{o}» è una parola riservata di Go: rinominato «{s}»"));
        }
        s
    }

    // ----------------------------------------------------------- classi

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
    /// la classe ha sottoclassi nel programma: i suoi valori sono un'interfaccia
    fn poly(&self, c: &str) -> bool {
        self.info.classes.iter().any(|(k, ci)| k != c && ci.base.as_deref() == Some(c) && !ci.is_exc)
    }
    fn root(&self, c: &str) -> String {
        self.ancestors(c).last().cloned().unwrap_or_else(|| c.to_string())
    }
    fn has_method(&self, c: &str, m: &str) -> bool {
        self.ancestors(c).iter().any(|k| self.info.classes.get(k).is_some_and(|ci| ci.methods.contains_key(m)))
    }
    /// il metodo `m` è ridefinito in una sottoclasse di `c`
    fn overridden_below(&self, c: &str, m: &str) -> bool {
        self.info.classes.iter().any(|(k, ci)| k != c && ci.methods.contains_key(m) && self.ancestors(k).iter().any(|a| a == c))
    }

    pub fn gty(&mut self, t: &Ty, line: usize, what: &str) -> String {
        match t {
            Ty::Int => "int64".into(),
            Ty::Float => "float64".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "string".into(),
            Ty::None => String::new(),
            Ty::List(e) => format!("*List[{}]", self.gty(e, line, what)),
            Ty::Dict(k, v) => {
                if !matches!(**k, Ty::Int | Ty::Str | Ty::Bool | Ty::Float) {
                    self.err(line, format!("{what}: in Go le chiavi di un dizionario devono essere numeri o testi"));
                }
                format!("*Dict[{}, {}]", self.gty(k, line, what), self.gty(v, line, what))
            }
            Ty::Obj(c) => {
                if self.is_exc(c) {
                    "*PyExc".into()
                } else if self.poly(c) {
                    format!("{}I", self.id(c))
                } else {
                    format!("*{}", self.id(c))
                }
            }
            Ty::Unknown => {
                self.err(line, format!("{what}: il tipo non si può stabilire (per esempio una lista sempre vuota): Go ha bisogno di un tipo; aggiungi un'annotazione come «x: list[int] = []»"));
                "any".into()
            }
            Ty::Mixed => {
                self.err(line, format!("{what}: contiene valori di tipi diversi; in Go una variabile ha un solo tipo"));
                "any".into()
            }
        }
    }

    // ----------------------------------------------------------- espressioni

    /// valore passato a una funzione che accetta qualsiasi valore (any): i numeri con il tipo giusto
    fn anyv(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match e.ty {
            Ty::Int if !s.starts_with("int64(") => format!("int64({s})"),
            Ty::Float if !s.starts_with("float64(") => format!("float64({s})"),
            _ => s,
        }
    }
    /// valore con il tipo voluto (un intero dove serve un decimale)
    fn coerce(&mut self, e: &Expr, want: &Ty) -> String {
        // [] e {} vuoti: il tipo viene da dove vanno (la variabile o l'attributo)
        match (&e.k, want) {
            (E::List(v) | E::Tuple(v), Ty::List(_)) if v.is_empty() => {
                let t = self.gty(want, e.line, "lista");
                return format!("NewList[{}]()", &t[6..t.len() - 1]);
            }
            (E::Dict(v), Ty::Dict(..)) if v.is_empty() => {
                let t = self.gty(want, e.line, "dizionario");
                return format!("NewDict[{}]()", &t[6..t.len() - 1]);
            }
            _ => {}
        }
        let s = self.expr(e);
        if *want == Ty::Float && e.ty == Ty::Int {
            return format!("float64({s})");
        }
        if let (Ty::Obj(w), Ty::Obj(have)) = (want, &e.ty) {
            if w != have && self.poly(w) && !self.poly(have) {
                // *Cane dove serve AnimaleI: Go lo converte da solo
                return s;
            }
        }
        s
    }
    fn num(&mut self, e: &Expr, float: bool) -> String {
        let s = self.expr(e);
        if float && e.ty == Ty::Int {
            format!("float64({s})")
        } else {
            s
        }
    }
    fn truthy(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match &e.ty {
            Ty::Bool => s,
            Ty::Int => format!("({s}) != 0"),
            Ty::Float => format!("({s}) != 0"),
            Ty::Str => format!("({s}) != \"\""),
            Ty::List(_) | Ty::Dict(..) => format!("{s}.Len() > 0"),
            Ty::Obj(_) | Ty::None => format!("({s}) != nil"),
            _ => {
                self.err(e.line, "condizione su un valore di tipo non noto: non convertibile in Go");
                "false".into()
            }
        }
    }
    fn py_str(&mut self, e: &Expr) -> String {
        match &e.ty {
            Ty::Str => self.expr(e),
            Ty::Int => {
                let s = self.expr(e);
                format!("strconv.FormatInt({s}, 10)")
            }
            Ty::Float => {
                let s = self.expr(e);
                format!("pyFstr({s})")
            }
            Ty::Obj(c) if !self.is_exc(c) && !self.has_method(c, "__str__") => {
                self.warn(e.line, format!("stampare un oggetto «{c}» senza __str__: Python scrive il suo indirizzo in memoria, Go i valori dei campi"));
                let s = self.expr(e);
                format!("pyStr({s})")
            }
            _ => {
                let s = self.anyv(e);
                format!("pyStr({s})")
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
    /// sorgente di un ciclo o di sorted/list come *List[T]
    fn iterable(&mut self, it: &Expr) -> String {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") {
                return self.range_call(a);
            }
        }
        let s = self.expr(it);
        match &it.ty {
            Ty::Str => format!("pyChars({s})"),
            Ty::Dict(..) => format!("{s}.Keys()"),
            _ => s,
        }
    }
    fn range_call(&mut self, a: &[Expr]) -> String {
        let v: Vec<String> = a.iter().map(|x| self.expr(x)).collect();
        match v.len() {
            1 => format!("pyRange(0, {}, 1)", v[0]),
            2 => format!("pyRange({}, {}, 1)", v[0], v[1]),
            _ => format!("pyRange({}, {}, {})", v[0], v[1], v[2]),
        }
    }

    pub fn expr(&mut self, e: &Expr) -> String {
        let line = e.line;
        match &e.k {
            E::Int(n) => n.to_string(),
            E::Float(f) => {
                if f.is_infinite() {
                    if *f > 0.0 { "math.Inf(1)".into() } else { "math.Inf(-1)".into() }
                } else {
                    format!("{f:?}")
                }
            }
            E::Str(s) => go_str(s),
            E::Bool(b) => b.to_string(),
            E::None => "nil".into(),
            E::FStr(parts) => {
                let mut v = Vec::new();
                for p in parts {
                    match p {
                        FPart::Lit(s) => v.push(go_str(s)),
                        FPart::Expr(x, spec, repr) => {
                            if *repr {
                                let s = self.anyv(x);
                                v.push(format!("pyRepr({s})"));
                            } else if spec.is_empty() {
                                v.push(self.py_str(x));
                            } else {
                                let s = self.anyv(x);
                                v.push(format!("pyFmt({s}, {})", go_str(spec)));
                            }
                        }
                    }
                }
                if v.is_empty() { "\"\"".into() } else { format!("({})", v.join(" + ")) }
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
                let gt = self.gty(&et, line, "lista");
                let items: Vec<String> = v.iter().map(|x| self.coerce(x, &et)).collect();
                format!("NewList[{gt}]({})", items.join(", "))
            }
            E::Dict(v) => {
                let t = match &e.ty {
                    Ty::Dict(k, val) => (k.clone(), val.clone()),
                    _ => (Box::new(Ty::Unknown), Box::new(Ty::Unknown)),
                };
                let kt = self.gty(&t.0, line, "dizionario");
                let vt = self.gty(&t.1, line, "dizionario");
                let mut s = format!("NewDict[{kt}, {vt}]()");
                for (a, b) in v {
                    let k = self.coerce(a, &t.0);
                    let val = self.coerce(b, &t.1);
                    s.push_str(&format!(".With({k}, {val})"));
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
                    self.err(line, "«and»/«or» tra valori che non sono True/False: in Go non danno un valore; scrivi la condizione con un confronto");
                    "false".into()
                }
            }
            E::Un(op, a) => match op {
                UnOp::Not => {
                    let s = self.truthy(a);
                    format!("!({s})")
                }
                UnOp::Neg => {
                    let s = self.expr(a);
                    format!("(-{s})")
                }
                UnOp::Pos => self.expr(a),
                UnOp::Inv => {
                    let s = self.expr(a);
                    format!("(^{s})")
                }
            },
            E::IfExp(a, c, b) => {
                let t = self.gty(&e.ty, line, "valore dell'espressione condizionale");
                let cs = self.truthy(c);
                let x = self.coerce(a, &e.ty);
                let y = self.coerce(b, &e.ty);
                format!("func() {t} {{ if {cs} {{ return {x} }}; return {y} }}()")
            }
            E::Attr(o, n) => {
                if let E::Name(m) = &o.k {
                    if let Some(module) = self.info.modules.get(m).cloned() {
                        return self.lib_attr(&module, n, line);
                    }
                }
                let s = self.expr(o);
                let f = self.id(n);
                match &o.ty {
                    Ty::Obj(c) if self.poly(c) && !matches!(&o.k, E::Name(x) if x == "self") => {
                        let c = self.id(c);
                        format!("{s}.base_{c}().{f}")
                    }
                    _ => format!("{s}.{f}"),
                }
            }
            E::Index(o, i) => {
                let s = self.expr(o);
                match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let ks = self.coerce(i, &kk);
                        format!("{s}.Get({ks})")
                    }
                    Ty::Str => {
                        let ix = self.expr(i);
                        format!("pyCharAt({s}, {ix})")
                    }
                    _ => {
                        let ix = self.expr(i);
                        format!("{s}.Get({ix})")
                    }
                }
            }
            E::Slice(o, a, b) => {
                let s = self.expr(o);
                let a = a.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "0".into());
                let b = b.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "math.MaxInt64".into());
                if o.ty == Ty::Str {
                    format!("pyStrSlice({s}, {a}, {b})")
                } else {
                    format!("{s}.Slice({a}, {b})")
                }
            }
            E::ListComp(el, var, it, cond) => {
                let src = self.iterable(it);
                let et = self.gty(&el.ty, line, "elemento della lista");
                let vt = Self::elem_ty(&it.ty);
                let vt = if matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range")) { Ty::Int } else { vt };
                let _ = self.gty(&vt, line, "variabile della comprensione");
                let v = format!("{}_c", self.id(var));
                self.renames.push((var.clone(), v.clone()));
                let body = self.coerce(el, &el.ty);
                let filt = cond.as_ref().map(|c| self.truthy(c));
                self.renames.pop();
                let add = match filt {
                    Some(c) => format!("if {c} {{ r_c.Append({body}) }}"),
                    None => format!("r_c.Append({body})"),
                };
                format!("func() *List[{et}] {{ r_c := NewList[{et}](); for _, {v} := range {src}.a {{ {add} }}; return r_c }}()")
            }
            E::Call(f, args, kw) => self.call(f, args, kw, line, &e.ty),
        }
    }

    fn lib_attr(&mut self, m: &str, x: &str, line: usize) -> String {
        match (m, x) {
            ("math", "pi") => "math.Pi".into(),
            ("math", "e") => "math.E".into(),
            ("math", "inf") => "math.Inf(1)".into(),
            _ => {
                self.err(line, format!("«{m}.{x}» usato come valore: non convertibile"));
                "nil".into()
            }
        }
    }

    fn lib_call(&mut self, m: &str, x: &str, args: &[Expr], line: usize) -> String {
        let f: Vec<String> = args.iter().map(|a| self.num(a, true)).collect();
        let i: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let fj = f.join(", ");
        match (m, x) {
            ("math", "sqrt") => format!("pySqrt({fj})"),
            ("math", "floor") => format!("int64(math.Floor({fj}))"),
            ("math", "ceil") => format!("int64(math.Ceil({fj}))"),
            ("math", "fabs") => format!("math.Abs({fj})"),
            ("math", "pow") => format!("math.Pow({fj})"),
            ("math", "hypot") => format!("math.Hypot({fj})"),
            ("math", "sin") => format!("math.Sin({fj})"),
            ("math", "cos") => format!("math.Cos({fj})"),
            ("math", "tan") => format!("math.Tan({fj})"),
            ("math", "exp") => format!("math.Exp({fj})"),
            ("math", "log10") => format!("math.Log10({fj})"),
            ("math", "log") if f.len() == 2 => format!("(pyLog({}) / pyLog({}))", f[0], f[1]),
            ("math", "log") => format!("pyLog({fj})"),
            ("math", "gcd") => format!("pyGcd({})", i.join(", ")),
            ("math", "isqrt") => format!("int64(math.Sqrt({fj}))"),
            ("random", "randint") => {
                self.change("random.randint → math/rand di Go (numeri casuali diversi da quelli di Python)");
                format!("pyRandint({})", i.join(", "))
            }
            ("random", "random") => "rand.Float64()".into(),
            ("random", "choice") => format!("pyChoice({})", i.join(", ")),
            ("random", "seed") => {
                self.warn(line, "random.seed(): Go usa un generatore diverso da Python, quindi i numeri casuali sono diversi anche con lo stesso seme");
                format!("rand.Seed({})", i.join(", "))
            }
            ("sys", "exit") => format!("pyExit({})", if i.is_empty() { "0".into() } else { format!("int({})", i[0]) }),
            _ => {
                self.err(line, format!("«{m}.{x}»: non convertibile"));
                "nil".into()
            }
        }
    }

    fn bin(&mut self, op: BinOp, a: &Expr, b: &Expr, line: usize, ty: &Ty) -> String {
        let ints = matches!((&a.ty, &b.ty), (Ty::Int, Ty::Int));
        let float = *ty == Ty::Float || a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            BinOp::Add => match (&a.ty, &b.ty) {
                (Ty::List(_), _) => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("pyConcat({x}, {y})")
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
                (Ty::Str, _) | (_, Ty::Str) => {
                    let (s, n) = if a.ty == Ty::Str { (a, b) } else { (b, a) };
                    let s = self.expr(s);
                    let n = self.expr(n);
                    format!("pyRepeat({s}, {n})")
                }
                (Ty::List(_), _) | (_, Ty::List(_)) => {
                    let (l, n) = if matches!(a.ty, Ty::List(_)) { (a, b) } else { (b, a) };
                    let l = self.expr(l);
                    let n = self.expr(n);
                    format!("pyRepeatList({l}, {n})")
                }
                _ if ints => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("pyMul({x}, {y})")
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
                format!("pyDiv({x}, {y})")
            }
            BinOp::FloorDiv | BinOp::Mod => {
                let name = if op == BinOp::Mod { "pyMod" } else { "pyFloorDiv" };
                if ints {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("{name}({x}, {y})")
                } else {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("{name}F({x}, {y})")
                }
            }
            BinOp::Pow => {
                if *ty == Ty::Int {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("pyIpow({x}, {y})")
                } else {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("math.Pow({x}, {y})")
                }
            }
            _ => {
                if !ints {
                    self.err(line, "operazione sui bit tra valori che non sono interi: non convertibile");
                }
                let x = self.expr(a);
                let y = self.expr(b);
                let o = match op {
                    BinOp::BitAnd => "&",
                    BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    BinOp::Shl => "<<",
                    _ => ">>",
                };
                format!("({x} {o} {y})")
            }
        }
    }

    fn cmp1(&mut self, a: &Expr, op: CmpOp, b: &Expr) -> String {
        let prim = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool | Ty::Str);
        let float = a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            CmpOp::Eq | CmpOp::Ne => {
                let neg = op == CmpOp::Ne;
                if matches!(b.k, E::None) || matches!(a.k, E::None) || (prim(&a.ty) && prim(&b.ty)) {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    return format!("({x} {} {y})", if neg { "!=" } else { "==" });
                }
                let x = self.anyv(a);
                let y = self.anyv(b);
                format!("{}pyEq({x}, {y})", if neg { "!" } else { "" })
            }
            CmpOp::Is | CmpOp::IsNot => {
                let x = self.expr(a);
                let y = self.expr(b);
                format!("({x} {} {y})", if op == CmpOp::IsNot { "!=" } else { "==" })
            }
            CmpOp::In | CmpOp::NotIn => {
                let neg = if op == CmpOp::NotIn { "!" } else { "" };
                let ys = self.expr(b);
                match &b.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let x = self.coerce(a, &kk);
                        format!("{neg}{ys}.Has({x})")
                    }
                    Ty::Str => {
                        let x = self.expr(a);
                        format!("{neg}strings.Contains({ys}, {x})")
                    }
                    _ => {
                        let et = Self::elem_ty(&b.ty);
                        let x = self.coerce(a, &et);
                        format!("{neg}{ys}.Contains({x})")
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
                if !prim(&a.ty) || !prim(&b.ty) || a.ty == Ty::Bool {
                    self.err(a.line, format!("confronto «{o}» tra {} e {}: non convertibile", a.ty.name(), b.ty.name()));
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
                self.warn(b.line, "confronto a catena con un'espressione al centro: in Go viene calcolata due volte");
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
                    if self.is_exc(&base) {
                        return String::new();
                    }
                    let b = self.id(&base);
                    let a = self.args_for(Some(&base), m, args, kw);
                    let mm = if m == "__init__" { "init_".to_string() } else { self.id(m) };
                    return format!("self.{b}.{mm}({a})");
                }
            }
            if let Ty::Obj(c) = &o.ty {
                let c = c.clone();
                let s = self.expr(o);
                let a = self.args_for(Some(&c), m, args, kw);
                let mm = if m == "__str__" { "String".to_string() } else { self.id(m) };
                // dentro un metodo: un metodo ridefinito in una sottoclasse si chiama sull'oggetto vero
                if matches!(&o.k, E::Name(x) if x == "self") && self.overridden_below(&c, m) {
                    let ci = self.id(&c);
                    return format!("self.self_.({ci}I).{mm}({a})");
                }
                return format!("{s}.{mm}({a})");
            }
            return self.method(o, m, args, kw, line, ty);
        }
        let E::Name(name) = &f.k else {
            self.err(line, "chiamata di un valore che non è una funzione: non convertibile");
            return "nil".into();
        };
        if self.info.funcs.contains_key(name) {
            let a = self.args_for(None, name, args, kw);
            let n = self.id(name);
            return format!("{n}({a})");
        }
        if self.info.classes.contains_key(name) {
            if self.is_exc(name) {
                let msg = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                return format!("&PyExc{{{}, {msg}}}", go_str(name));
            }
            let a = self.args_for(Some(name), "__init__", args, kw);
            let n = self.id(name);
            return format!("New{n}({a})");
        }
        if EXC.contains(&name.as_str()) {
            let msg = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
            return format!("&PyExc{{{}, {msg}}}", go_str(name));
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
                        let val = self.expr(x);
                        let t = self.tmpv();
                        self.line(format!("{t} := {val}"));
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
                    _ => format!("strings.Join([]string{{{}}}, {})", parts.join(", "), sep.unwrap_or_else(|| "\" \"".into())),
                };
                format!("pyPrint({body} + {})", end.unwrap_or_else(|| "\"\\n\"".into()))
            }
            "input" => {
                let p = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                format!("pyInput({p})")
            }
            "len" => {
                let s = self.expr(&args[0]);
                if t0 == Ty::Str { format!("pyLen({s})") } else { format!("{s}.Len()") }
            }
            "int" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => s,
                    Ty::Float => format!("int64({s})"),
                    Ty::Bool => format!("pyBoolInt({s})"),
                    _ => format!("pyInt({s})"),
                }
            }
            "float" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => format!("float64({s})"),
                    Ty::Float => s,
                    _ => format!("pyFloat({s})"),
                }
            }
            "str" => self.py_str(&args[0]),
            "repr" => {
                let s = self.anyv(&args[0]);
                format!("pyRepr({s})")
            }
            "bool" => self.truthy(&args[0]),
            "abs" => {
                let s = self.anyv(&args[0]);
                format!("pyAbs({s})")
            }
            "round" => {
                if args.len() == 1 {
                    let s = self.expr(&args[0]);
                    if t0 == Ty::Int { s } else { format!("pyRound({s})") }
                } else {
                    let s = self.num(&args[0], true);
                    let n = self.expr(&args[1]);
                    format!("pyRoundN({s}, {n})")
                }
            }
            "min" | "max" => {
                if args.len() == 1 {
                    let src = self.iterable(&args[0]);
                    format!("py{}L({src})", if name == "min" { "Min" } else { "Max" })
                } else {
                    if matches!(ty, Ty::Mixed) {
                        self.err(line, format!("{name}() tra interi e decimali: in Python il tipo del risultato dipende dal valore, in Go no; converti prima con float()"));
                    }
                    let float = *ty == Ty::Float;
                    let a: Vec<String> = args.iter().map(|x| self.num(x, float)).collect();
                    format!("{name}({})", a.join(", "))
                }
            }
            "sum" => {
                let s = self.expr(&args[0]);
                format!("pySum({s})")
            }
            "range" => self.range_call(args),
            "sorted" | "reversed" => {
                let src = self.iterable(&args[0]);
                if name == "reversed" {
                    return format!("pyReversed({src})");
                }
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("pySorted({src}, {rev})")
            }
            "list" => {
                if args.is_empty() {
                    let t = self.gty(ty, line, "lista");
                    let t = t.trim_start_matches("*List[").trim_end_matches(']').to_string();
                    format!("NewList[{t}]()")
                } else {
                    let src = self.iterable(&args[0]);
                    if matches!(args[0].ty, Ty::List(_)) { format!("{src}.Copy()") } else { src }
                }
            }
            "dict" => {
                let t = self.gty(ty, line, "dizionario");
                format!("NewDict[{}]()", t.trim_start_matches("*Dict[").trim_end_matches(']'))
            }
            "ord" => {
                let s = self.expr(&args[0]);
                format!("int64([]rune({s})[0])")
            }
            "chr" => {
                let s = self.expr(&args[0]);
                format!("string(rune({s}))")
            }
            "pow" => {
                if *ty == Ty::Int {
                    let x = self.expr(&args[0]);
                    let y = self.expr(&args[1]);
                    format!("pyIpow({x}, {y})")
                } else {
                    let x = self.num(&args[0], true);
                    let y = self.num(&args[1], true);
                    format!("math.Pow({x}, {y})")
                }
            }
            _ => {
                self.err(line, format!("funzione «{name}()»: non convertibile in Go"));
                "nil".into()
            }
        }
    }

    fn method(&mut self, o: &Expr, m: &str, args: &[Expr], kw: &[(String, Expr)], line: usize, _ty: &Ty) -> String {
        let s = self.expr(o);
        let et = match &o.ty {
            Ty::List(e) => (**e).clone(),
            Ty::Dict(_, v) => (**v).clone(),
            _ => Ty::Unknown,
        };
        let kt = match &o.ty {
            Ty::Dict(k, _) => (**k).clone(),
            _ => Ty::Unknown,
        };
        let a: Vec<String> = match &o.ty {
            Ty::List(_) => args
                .iter()
                .enumerate()
                .map(|(i, x)| if (matches!(m, "insert" | "pop") && i == 0) || m == "extend" { self.expr(x) } else { self.coerce(x, &et) })
                .collect(),
            Ty::Dict(..) => args.iter().enumerate().map(|(i, x)| if i == 0 && m != "update" { self.coerce(x, &kt) } else { self.coerce(x, &et) }).collect(),
            _ => args.iter().map(|x| self.expr(x)).collect(),
        };
        let a0 = a.first().cloned().unwrap_or_default();
        match (&o.ty, m) {
            (Ty::Str, "upper") => format!("strings.ToUpper({s})"),
            (Ty::Str, "lower") => format!("strings.ToLower({s})"),
            (Ty::Str, "strip") if a.is_empty() => format!("strings.TrimSpace({s})"),
            (Ty::Str, "lstrip") if a.is_empty() => format!("strings.TrimLeftFunc({s}, unicode.IsSpace)"),
            (Ty::Str, "rstrip") if a.is_empty() => format!("strings.TrimRightFunc({s}, unicode.IsSpace)"),
            (Ty::Str, "strip" | "lstrip" | "rstrip") => format!("pyStripChars({s}, {a0}, \"{m}\")"),
            (Ty::Str, "replace") => format!("strings.ReplaceAll({s}, {})", a.join(", ")),
            (Ty::Str, "split") if a.is_empty() => format!("pySplit({s})"),
            (Ty::Str, "split") => format!("pySplitSep({s}, {a0})"),
            (Ty::Str, "join") => {
                let src = self.iterable(&args[0]);
                format!("strings.Join({src}.a, {s})")
            }
            (Ty::Str, "find") => format!("pyFind({s}, {a0})"),
            (Ty::Str, "index") => format!("pySindex({s}, {a0})"),
            (Ty::Str, "count") => format!("pyCount({s}, {a0})"),
            (Ty::Str, "startswith") => format!("strings.HasPrefix({s}, {a0})"),
            (Ty::Str, "endswith") => format!("strings.HasSuffix({s}, {a0})"),
            (Ty::Str, "isdigit") => format!("pyIsDigit({s})"),
            (Ty::Str, "isalpha") => format!("pyIsAlpha({s})"),
            (Ty::Str, "isspace") => format!("pyIsSpace({s})"),
            (Ty::Str, "isupper") => format!("({s} != strings.ToLower({s}) && {s} == strings.ToUpper({s}))"),
            (Ty::Str, "islower") => format!("({s} != strings.ToUpper({s}) && {s} == strings.ToLower({s}))"),
            (Ty::Str, "title") => format!("pyTitle({s})"),
            (Ty::Str, "capitalize") => format!("pyCapitalize({s})"),
            (Ty::Str, "zfill") => format!("pyZfill({s}, {a0})"),
            (Ty::Str, "ljust") => format!("pyLjust({s}, {a0})"),
            (Ty::Str, "rjust") => format!("pyRjust({s}, {a0})"),
            (Ty::Str, "center") => format!("pyCenter({s}, {a0})"),
            (Ty::List(_), "append") => format!("{s}.Append({a0})"),
            (Ty::List(_), "extend") => format!("{s}.Extend({a0})"),
            (Ty::List(_), "insert") => format!("{s}.Insert({}, {})", a[0], a[1]),
            (Ty::List(_), "pop") => format!("{s}.Pop({})", if a.is_empty() { "-1".to_string() } else { a0 }),
            (Ty::List(_), "remove") => format!("{s}.Remove({a0})"),
            (Ty::List(_), "index") => format!("{s}.Index({a0})"),
            (Ty::List(_), "count") => format!("{s}.Count({a0})"),
            (Ty::List(_), "clear") => format!("{s}.Clear()"),
            (Ty::List(_), "reverse") => format!("{s}.Reverse()"),
            (Ty::List(_), "copy") => format!("{s}.Copy()"),
            (Ty::List(_), "sort") => {
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("pySort({s}, {rev})")
            }
            (Ty::Dict(..), "get") if a.len() == 1 => {
                self.warn(line, "d.get(chiave) senza valore predefinito: se la chiave manca Python dà None, in Go il programma si ferma con KeyError");
                format!("{s}.Get({a0})")
            }
            (Ty::Dict(..), "get") => format!("{s}.GetOr({a0}, {})", a[1]),
            (Ty::Dict(..), "keys") => format!("{s}.Keys()"),
            (Ty::Dict(..), "values") => format!("{s}.Values()"),
            (Ty::Dict(..), "pop") => format!("{s}.Pop({a0})"),
            (Ty::Dict(..), "clear") => format!("{s}.Clear()"),
            (Ty::Dict(..), "update") => format!("{s}.Update({a0})"),
            _ => {
                self.err(line, format!("metodo «.{m}()» su {}: non convertibile in Go", o.ty.name()));
                "nil".into()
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
                let id = self.id(n);
                self.line(format!("{id} = {val}"));
            }
            Target::Attr(o, f) => {
                let s = self.expr(&Expr { k: E::Attr(Box::new(o.clone()), f.clone()), line, ty: Ty::Unknown });
                self.line(format!("{s} = {val}"));
            }
            Target::Index(o, i) => {
                let s = self.expr(o);
                let k = match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        self.coerce(i, &kk)
                    }
                    _ => self.expr(i),
                };
                self.line(format!("{s}.Set({k}, {val})"));
            }
            Target::Tuple(_) => self.err(line, "assegnazione multipla da una lista: in Go scrivila una variabile per volta"),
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

    fn loop_body(&mut self, b: &[Stmt]) {
        if let Some(f) = self.frames.last_mut() {
            f.loops += 1;
        }
        self.block(b);
        if let Some(f) = self.frames.last_mut() {
            f.loops -= 1;
        }
    }

    /// break (1) e continue (2): dentro un try (fuori dai suoi cicli) passano con un codice
    fn jump(&mut self, code: u8) {
        let kw = if code == 1 { "break" } else { "continue" };
        match self.frames.last_mut() {
            Some(f) if f.loops == 0 => {
                f.codes |= 1 << code;
                if f.handler {
                    self.line(format!("c_ = {code}"));
                    self.line("return");
                } else {
                    self.line(format!("return {code}"));
                }
            }
            _ => self.line(kw),
        }
    }
    fn ret(&mut self, val: Option<String>) {
        match self.frames.last_mut() {
            Some(f) => {
                f.codes |= 1 << 3;
                let h = f.handler;
                if let Some(v) = val {
                    self.line(format!("r_ = {v}"));
                }
                if h {
                    self.line("c_ = 3");
                    self.line("return");
                } else {
                    self.line("return 3");
                }
            }
            None => match val {
                Some(v) => self.line(format!("return {v}")),
                None => self.line("return"),
            },
        }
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
            S::Break => self.jump(1),
            S::Continue => self.jump(2),
            S::Expr(e) => {
                if let E::Str(_) = e.k {
                    return;
                }
                if matches!(&e.k, E::Call(f, _, _) if matches!(&f.k, E::Attr(o, m) if m == "__init__" && matches!(&o.k, E::Call(x, _, _) if matches!(&x.k, E::Name(n) if n == "super"))))
                {
                    let x = self.expr(e);
                    if !x.is_empty() {
                        self.line(x);
                    }
                    return;
                }
                let x = self.expr(e);
                if e.ty == Ty::None || x.starts_with("pyPrint(") {
                    self.line(x);
                } else {
                    self.line(format!("_ = {x}"));
                }
                self.comment(&s.comment);
            }
            S::Assign(t, v, _) => {
                if let (Target::Tuple(ts), E::Tuple(vs)) = (t, &v.k) {
                    if ts.len() == vs.len() {
                        // a, b = b, a: prima tutti i valori, poi le assegnazioni
                        let vals: Vec<String> = ts.iter().zip(vs.iter()).map(|(x, y)| {
                            let w = self.target_ty(x);
                            self.coerce(y, &w)
                        }).collect();
                        if ts.iter().all(|x| matches!(x, Target::Name(_))) {
                            let names: Vec<String> = ts.iter().map(|x| match x { Target::Name(n) => self.id(n), _ => String::new() }).collect();
                            self.line(format!("{} = {}", names.join(", "), vals.join(", ")));
                        } else {
                            let tmps: Vec<String> = vals.iter().map(|_| self.tmpv()).collect();
                            self.line(format!("{} := {}", tmps.join(", "), vals.join(", ")));
                            for (x, tv) in ts.iter().zip(tmps) {
                                self.assign(x, tv, line);
                            }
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
                    self.err(line, "una variabile intera diventa decimale: in Go una variabile ha un solo tipo; inizializzala con un decimale (per esempio 0.0)");
                }
                let simple = matches!(t, Target::Name(_) | Target::Attr(..))
                    && matches!(op, BinOp::Add | BinOp::Sub)
                    && ((cur.ty.is_num() && v.ty.is_num() && !(cur.ty == Ty::Int && v.ty == Ty::Float)) || (cur.ty == Ty::Str && v.ty == Ty::Str));
                if simple {
                    let lhs = self.expr(&cur);
                    let rhs = self.coerce(v, &cur.ty);
                    self.line(format!("{lhs} {}= {rhs}", if *op == BinOp::Add { "+" } else { "-" }));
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
                        self.line(format!("if {cs} {{"));
                    } else {
                        self.line(format!("}} else if {cs} {{"));
                    }
                    self.comment(&s.comment);
                    self.block(b);
                }
                if !els.is_empty() {
                    self.line("} else {");
                    self.block(els);
                }
                self.line("}");
            }
            S::While(c, b) => {
                if matches!(c.k, E::Bool(true)) {
                    self.line("for {");
                } else {
                    let cs = self.truthy(c);
                    self.line(format!("for {cs} {{"));
                }
                self.loop_body(b);
                self.line("}");
            }
            S::For(vars, it, b) => self.for_loop(vars, it, b, line),
            S::Return(v) => {
                let val = v.as_ref().map(|e| {
                    let r = self.ret.clone();
                    self.coerce(e, &r)
                });
                self.ret(val);
            }
            S::Raise(v) => match v {
                Some(e) => {
                    let x = self.expr(e);
                    self.line(format!("panic({x})"));
                }
                None => match self.cur_exc.clone() {
                    Some(c) => self.line(format!("panic({c})")),
                    None => self.err(line, "«raise» senza eccezione fuori da un except"),
                },
            },
            S::Try(b, hs, fin) => self.try_stmt(b, hs, fin, line),
            S::Assert(c, m) => {
                let cs = self.truthy(c);
                let msg = m.as_ref().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                self.line(format!("if !({cs}) {{"));
                self.line(format!("\tpyRaise(\"AssertionError\", {msg})"));
                self.line("}");
            }
        }
    }

    fn try_stmt(&mut self, b: &[Stmt], hs: &[Handler], fin: &[Stmt], line: usize) {
        let open = self.out.len();
        self.line("PLACEHOLDER");
        self.ind += 1;
        self.frames.push(Frame { loops: 0, handler: true, codes: 0 });
        if !fin.is_empty() {
            self.line("defer func() {");
            self.block(fin);
            self.line("}()");
        }
        if !hs.is_empty() {
            let ev = format!("e{}_", self.tmpv().trim_end_matches('_'));
            self.line("defer func() {");
            self.ind += 1;
            self.line("r := recover()");
            self.line("if r == nil {");
            self.line("\treturn");
            self.line("}");
            self.line(format!("{ev} := pyCatch(r)"));
            let prev = self.cur_exc.replace(ev.clone());
            let mut first = true;
            let mut catch_all = false;
            for h in hs {
                let cond = match &h.kind {
                    None => None,
                    Some(k) if k == "Exception" => None,
                    Some(k) => Some(format!("{ev}.Is({})", go_str(k))),
                };
                match (&cond, first) {
                    (Some(c), true) => self.line(format!("if {c} {{")),
                    (Some(c), false) => self.line(format!("}} else if {c} {{")),
                    (None, true) => self.line("{"),
                    (None, false) => self.line("} else {"),
                }
                catch_all = cond.is_none();
                self.ind += 1;
                if let Some(v) = &h.var {
                    let id = self.id(v);
                    self.line(format!("{id} = {ev}"));
                }
                for st in &h.body {
                    self.stmt(st);
                }
                self.ind -= 1;
                first = false;
                if catch_all {
                    break;
                }
            }
            if catch_all {
                self.line("}");
            } else {
                self.line("} else {");
                self.line(format!("\tpanic({ev})"));
                self.line("}");
            }
            self.cur_exc = prev;
            self.ind -= 1;
            self.line("}()");
        }
        if let Some(f) = self.frames.last_mut() {
            f.handler = false;
        }
        for s in b {
            self.stmt(s);
        }
        let fr = self.frames.pop().unwrap_or(Frame { loops: 0, handler: false, codes: 0 });
        if fr.codes == 0 {
            self.ind -= 1;
            self.out[open] = format!("{}func() {{", "\t".repeat(self.ind));
            self.line("}()");
            return;
        }
        self.line("return 0");
        self.ind -= 1;
        self.out[open] = format!("{}if c_ := func() (c_ int) {{", "\t".repeat(self.ind));
        self.line("}(); c_ != 0 {");
        self.ind += 1;
        for code in [1u8, 2, 3] {
            if fr.codes & (1 << code) == 0 {
                continue;
            }
            self.line(format!("if c_ == {code} {{"));
            self.ind += 1;
            if code == 3 {
                let v = if self.ret != Ty::None && self.frames.is_empty() { Some("r_".to_string()) } else { None };
                if self.frames.is_empty() {
                    match v {
                        Some(v) => self.line(format!("return {v}")),
                        None => self.line("return"),
                    }
                } else {
                    self.ret(None);
                }
            } else {
                self.jump(code);
            }
            self.ind -= 1;
            self.line("}");
        }
        self.ind -= 1;
        self.line("}");
        let _ = line;
    }

    fn for_loop(&mut self, vars: &[String], it: &Expr, b: &[Stmt], line: usize) {
        let ids: Vec<String> = vars.iter().map(|v| self.id(v)).collect();
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") && vars.len() == 1 {
                let a: Vec<String> = a.iter().map(|x| self.expr(x)).collect();
                let (start, end, step) = match a.len() {
                    1 => ("0".to_string(), a[0].clone(), "1".to_string()),
                    2 => (a[0].clone(), a[1].clone(), "1".to_string()),
                    _ => (a[0].clone(), a[1].clone(), a[2].clone()),
                };
                let Ok(st) = step.trim_matches(|c| c == '(' || c == ')').replace(' ', "").parse::<i64>() else {
                    self.err(line, "range() con un passo non costante: non ancora convertibile in Go");
                    return;
                };
                if st == 0 {
                    self.err(line, "range() con passo zero");
                    return;
                }
                let lv = self.tmpv();
                let en = self.tmpv();
                let cmp = if st < 0 { ">" } else { "<" };
                let inc = match st {
                    1 => format!("{lv}++"),
                    -1 => format!("{lv}--"),
                    _ => format!("{lv} += {st}"),
                };
                self.line(format!("for {lv}, {en} := int64({start}), int64({end}); {lv} {cmp} {en}; {inc} {{"));
                self.line(format!("\t{} = {lv}", ids[0]));
                self.loop_body(b);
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
            let d = self.tmpv();
            self.line(format!("{d} := {src}"));
            self.line(format!("for _, {k} := range {d}.Keys().a {{"));
            self.line(format!("\t{}, {} = {k}, {d}.Get({k})", ids[0], ids[1]));
            self.loop_body(b);
            self.line("}");
            return;
        }
        if is_enum && vars.len() == 2 {
            let E::Call(_, a, _) = &it.k else { return };
            let src = self.iterable(&a[0]);
            let i = self.tmpv();
            let x = self.tmpv();
            self.line(format!("for {i}, {x} := range {src}.a {{"));
            self.line(format!("\t{}, {} = int64({i}), {x}", ids[0], ids[1]));
            self.loop_body(b);
            self.line("}");
            return;
        }
        let src = self.iterable(it);
        let x = self.tmpv();
        self.line(format!("for _, {x} := range {src}.a {{"));
        if vars.len() == 1 {
            self.line(format!("\t{} = {x}", ids[0]));
        } else {
            for (i, id) in ids.iter().enumerate() {
                self.line(format!("\t{id} = {x}.Get({i})"));
            }
        }
        self.loop_body(b);
        self.line("}");
    }

    /// variabili locali della funzione (tutte all'inizio, come valgono in Python)
    fn declare_locals(&mut self, scope: &str, skip: &[String], line: usize, body: &[Stmt]) {
        // solo le variabili assegnate nella funzione (le altre sono del programma)
        let mut assigned = Vec::new();
        super::gen_js::assigned_in(body, &mut assigned);
        assigned.extend(super::gen_js::handler_vars(body));
        let vars: Vec<(String, Ty)> = self
            .info
            .scopes
            .get(scope)
            .map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let mut names = Vec::new();
        for (n, t) in vars {
            if !assigned.contains(&n) || skip.contains(&n) || n == "self" || n == "_" || self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) {
                continue;
            }
            if !scope.is_empty() && self.info.globals_in.get(scope).is_some_and(|g| g.contains(&n)) {
                continue;
            }
            let gt = self.gty(&t, line, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            self.line(format!("var {id} {gt}"));
            names.push(id);
        }
        if !names.is_empty() {
            self.line(format!("_ = []any{{{}}} // Go vuole che ogni variabile dichiarata sia usata", names.join(", ")));
        }
    }

    fn func(&mut self, f: &Func, class: Option<&str>) {
        let saved = (self.scope.clone(), self.tmp, self.ret.clone(), self.class.clone());
        self.scope = match class {
            Some(c) => format!("{c}.{}", f.name),
            None => f.name.clone(),
        };
        self.class = class.map(String::from);
        self.ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        if let (Some(d), true) = (&f.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("// {}", l.trim()));
            }
        }
        let skip = if class.is_some() { 1 } else { 0 };
        let mut ps = Vec::new();
        for (i, (p, _, _)) in f.params.iter().enumerate().skip(skip) {
            let t = f.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
            let gt = self.gty(&t, f.line, &format!("il parametro «{p}» di «{}»", f.name));
            let id = self.id(p);
            ps.push(format!("{id} {gt}"));
        }
        let rt = if self.ret == Ty::None { String::new() } else {
            let r = self.ret.clone();
            format!(" {}", self.gty(&r, f.line, &format!("il valore restituito da «{}»", f.name)))
        };
        let header = match class {
            Some(c) => {
                let cid = self.id(c);
                let name = match f.name.as_str() {
                    "__init__" => "init_".to_string(),
                    "__str__" => "String".to_string(),
                    n if n.starts_with("__") && n.ends_with("__") => {
                        self.err(f.line, format!("metodo speciale «{n}»: non ancora convertibile in Go"));
                        n.to_string()
                    }
                    n => self.id(n),
                };
                format!("func (self *{cid}) {name}({}){rt}", ps.join(", "))
            }
            None => format!("func {}({}){rt}", self.id(&f.name), ps.join(", ")),
        };
        self.line(format!("{header} {{"));
        self.ind += 1;
        let params: Vec<String> = f.params.iter().map(|p| p.0.clone()).collect();
        let scope = self.scope.clone();
        self.declare_locals(&scope, &params, f.line, &f.body);
        if self.ret != Ty::None && format!("{:?}", f.body).contains("Try(") {
            let r = self.ret.clone();
            let gt = self.gty(&r, f.line, "valore restituito");
            self.line(format!("var r_ {gt}"));
            self.line("_ = r_");
        }
        for s in &f.body {
            self.stmt(s);
        }
        // Go vuole che una funzione con risultato finisca con return (un try qui non conta)
        fn go_ends(b: &[Stmt]) -> bool {
            match b.iter().rev().find(|s| !matches!(s.k, S::Comment(_))).map(|s| &s.k) {
                Some(S::Return(_) | S::Raise(_)) => true,
                Some(S::If(arms, els)) => !els.is_empty() && arms.iter().all(|(_, x)| go_ends(x)) && go_ends(els),
                _ => false,
            }
        }
        if self.ret != Ty::None && !go_ends(&f.body) {
            self.line("panic(&PyExc{\"RuntimeError\", \"la funzione è finita senza return (in Python darebbe None)\"})");
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        self.scope = saved.0;
        self.tmp = saved.1;
        self.ret = saved.2;
        self.class = saved.3;
    }

    fn class(&mut self, c: &Class) {
        if self.is_exc(&c.name) {
            if !c.fields.is_empty() || c.methods.iter().any(|m| m.name != "__init__") {
                self.err(c.line, format!("eccezione «{}» con attributi o metodi: in Go non ancora convertibile (vanno bene le eccezioni con solo «pass»)", c.name));
            }
            return;
        }
        if let (Some(d), true) = (&c.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("// {}", l.trim()));
            }
        }
        let name = self.id(&c.name);
        let poly_h = self.poly(&self.root(&c.name));
        self.line(format!("type {name} struct {{"));
        self.ind += 1;
        if let Some(b) = &c.base {
            if self.info.classes.contains_key(b) {
                let b = self.id(b);
                self.line(format!("{b} // eredita da {b}"));
            } else {
                self.err(c.line, format!("classe base «{b}»: non convertibile in Go"));
            }
        } else if poly_h {
            self.line("self_ any // l'oggetto vero (anche di una sottoclasse): per chiamare i metodi ridefiniti");
        }
        let inherited: Vec<String> = self.ancestors(&c.name).iter().skip(1).flat_map(|k| self.info.classes.get(k).map(|ci| ci.fields.iter().map(|f| f.0.clone()).collect::<Vec<_>>()).unwrap_or_default()).collect();
        for (f, t) in c.fields.clone() {
            if inherited.contains(&f) {
                continue;
            }
            let gt = self.gty(&t, c.line, &format!("l'attributo «{f}» di «{}»", c.name));
            let id = self.id(&f);
            self.line(format!("{id} {gt}"));
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        // costruttore: crea l'oggetto e chiama __init__ (anche quello ereditato)
        let init = self.find_func(Some(&c.name), "__init__");
        let mut ps = Vec::new();
        let mut call = Vec::new();
        if let Some(f) = &init {
            for (i, (p, _, _)) in f.params.iter().enumerate().skip(1) {
                let t = f.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
                let gt = self.gty(&t, f.line, &format!("il parametro «{p}» di «{}.__init__»", c.name));
                let id = self.id(p);
                ps.push(format!("{id} {gt}"));
                call.push(id);
            }
        }
        self.line(format!("func New{name}({}) *{name} {{", ps.join(", ")));
        self.line(format!("\to := &{name}{{}}"));
        if poly_h {
            self.line("\to.self_ = o");
        }
        if init.is_some() {
            self.line(format!("\to.init_({})", call.join(", ")));
        }
        self.line("\treturn o");
        self.line("}");
        self.line("");
        if self.poly(&c.name) {
            // interfaccia: un valore di questa classe può essere anche di una sottoclasse
            let mut ms: Vec<String> = Vec::new();
            let mut seen = Vec::new();
            for k in self.ancestors(&c.name) {
                let methods: Vec<Func> = self.module_body.iter().filter_map(|s| match &s.k {
                    S::Class(cc) if cc.name == k => Some(cc.methods.clone()),
                    _ => None,
                }).flatten().collect();
                for m in methods {
                    if m.name == "__init__" || seen.contains(&m.name) {
                        continue;
                    }
                    seen.push(m.name.clone());
                    let mut ps = Vec::new();
                    for (i, (p, _, _)) in m.params.iter().enumerate().skip(1) {
                        let t = m.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
                        let gt = self.gty(&t, m.line, "parametro");
                        ps.push(format!("{} {gt}", self.id(p)));
                    }
                    let rt = if m.ret == Ty::None { String::new() } else { format!(" {}", self.gty(&m.ret, m.line, "risultato")) };
                    let mn = if m.name == "__str__" { "String".to_string() } else { self.id(&m.name) };
                    ms.push(format!("\t{mn}({}){rt}", ps.join(", ")));
                }
            }
            self.line(format!("type {name}I interface {{"));
            self.line(format!("\tbase_{name}() *{name}"));
            for m in ms {
                self.line(m);
            }
            self.line("}");
            self.line("");
            self.line(format!("func (self *{name}) base_{name}() *{name} {{ return self }}"));
            self.line("");
            self.change(format!("«{}» ha sottoclassi: in Go i suoi valori sono l'interfaccia «{name}I», così i metodi ridefiniti funzionano come in Python", c.name));
        }
        for m in &c.methods {
            self.func(m, Some(&c.name));
        }
    }

    /// Tutto il file: package, import, variabili del programma, classi, funzioni, main, supporto.
    pub fn module(mut self, m: &Module) -> (String, Vec<Diag>, Vec<String>) {
        self.module_body = m.body.clone();
        if let (Some(d), true) = (&m.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("// {}", l.trim()));
            }
        }
        self.line("package main");
        self.line("");
        self.line("import (");
        for i in ["bufio", "cmp", "fmt", "math", "math/rand", "os", "slices", "strconv", "strings", "unicode", "unicode/utf8"] {
            self.line(format!("\t\"{i}\""));
        }
        self.line(")");
        self.line("");
        // variabili del programma: del pacchetto, così le funzioni le vedono come in Python
        let globals: Vec<(String, Ty)> = self.info.scopes.get("").map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let mut any_g = false;
        for (n, t) in globals {
            if self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) || self.info.from_names.contains_key(&n) {
                continue;
            }
            let gt = self.gty(&t, 0, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            self.line(format!("var {id} {gt}"));
            any_g = true;
        }
        if any_g {
            self.line("");
        }
        for s in &m.body {
            if let S::Class(c) = &s.k {
                self.class(c);
            }
        }
        for s in &m.body {
            if let S::Def(f) = &s.k {
                self.func(f, None);
            }
        }
        self.line("func main() {");
        self.ind += 1;
        self.line("defer pyTop() // un errore non gestito si scrive come in Python");
        let excs: BTreeSet<(String, String)> = self.info.classes.iter().filter(|(_, ci)| ci.is_exc).map(|(k, ci)| (k.clone(), ci.base.clone().unwrap_or_else(|| "Exception".into()))).collect();
        for (k, b) in excs {
            self.line(format!("pyParents[{}] = {}", go_str(&k), go_str(&b)));
        }
        self.scope = String::new();
        for s in &m.body {
            if matches!(s.k, S::Def(_) | S::Class(_)) {
                continue;
            }
            self.stmt(s);
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        let mut text = self.out.join("\n");
        text.push('\n');
        text.push_str(RUNTIME);
        (text, self.diags, self.changes)
    }
}
