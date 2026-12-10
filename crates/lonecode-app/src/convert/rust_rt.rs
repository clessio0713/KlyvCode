// ---- supporto aggiunto da LoneCode: riproduce il comportamento di Python in Rust ----
// (liste, dizionari e oggetti condivisi come in Python, stampa dei valori, eccezioni)
// Questo file non è un modulo del progetto: il convertitore lo aggiunge in fondo al programma.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::panic::{catch_unwind, panic_any, resume_unwind, AssertUnwindSafe};
use std::rc::Rc;

/// PyExc è un'eccezione di Python (ValueError, IndexError, …): in Rust viaggia con panic.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct PyExc {
    pub ty: String,
    pub msg: String,
}

thread_local! {
    // classe base di ogni eccezione (quelle del programma si aggiungono all'avvio)
    static PY_PARENTS: RefCell<HashMap<String, String>> = RefCell::new(
        [("ValueError", "Exception"), ("ZeroDivisionError", "ArithmeticError"), ("OverflowError", "ArithmeticError"),
         ("ArithmeticError", "Exception"), ("IndexError", "LookupError"), ("KeyError", "LookupError"),
         ("LookupError", "Exception"), ("TypeError", "Exception"), ("RuntimeError", "Exception"),
         ("EOFError", "Exception"), ("AssertionError", "Exception"), ("AttributeError", "Exception")]
            .iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
    static PY_OUT: RefCell<std::io::BufWriter<std::io::Stdout>> = RefCell::new(std::io::BufWriter::new(std::io::stdout()));
    static PY_SEED: RefCell<u64> = RefCell::new(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(88172645463325252) | 1);
}

impl PyExc {
    pub fn new(ty: &str, msg: String) -> PyExc {
        PyExc { ty: ty.to_string(), msg }
    }
    pub fn is(&self, name: &str) -> bool {
        let mut t = self.ty.clone();
        loop {
            if t == name {
                return true;
            }
            match PY_PARENTS.with(|p| p.borrow().get(&t).cloned()) {
                Some(b) => t = b,
                None => return name == "Exception",
            }
        }
    }
}

pub fn py_add_exc(c: &str, base: &str) {
    PY_PARENTS.with(|p| p.borrow_mut().insert(c.to_string(), base.to_string()));
}
pub fn py_raise(t: &str, msg: impl Into<String>) -> ! {
    panic_any(PyExc::new(t, msg.into()))
}
pub fn py_throw(e: PyExc) -> ! {
    panic_any(e)
}

/// errori di Rust → eccezioni come quelle di Python
pub fn py_catch(p: Box<dyn Any + Send>) -> PyExc {
    if let Some(e) = p.downcast_ref::<PyExc>() {
        return e.clone();
    }
    let m = if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = p.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "errore".to_string()
    };
    if m.contains("index out of bounds") {
        return PyExc::new("IndexError", "list index out of range".into());
    }
    if m.contains("divide by zero") || m.contains("divisor of zero") {
        return PyExc::new("ZeroDivisionError", "integer division or modulo by zero".into());
    }
    if m.contains("overflow") {
        return PyExc::new("OverflowError", "risultato troppo grande per un intero di Rust (64 bit)".into());
    }
    if m.contains("stack") {
        return PyExc::new("RecursionError", "maximum recursion depth exceeded".into());
    }
    PyExc::new("RuntimeError", m)
}

/// esegue il programma: un errore non gestito si scrive come in Python ed esce con 1
pub fn py_top(f: impl FnOnce()) {
    std::panic::set_hook(Box::new(|_| {}));
    let r = catch_unwind(AssertUnwindSafe(f));
    py_flush();
    if let Err(p) = r {
        let e = py_catch(p);
        eprintln!("Traceback (most recent call last):");
        eprintln!("{}: {}", e.ty, e.msg);
        std::process::exit(1);
    }
}

pub fn py_print(s: &str) {
    PY_OUT.with(|o| {
        let _ = o.borrow_mut().write_all(s.as_bytes());
    });
}
pub fn py_println(s: String) {
    py_print(&s);
    py_print("\n");
}
pub fn py_flush() {
    PY_OUT.with(|o| {
        let _ = o.borrow_mut().flush();
    });
}
pub fn py_exit(code: i64) -> ! {
    py_flush();
    std::process::exit(code as i32)
}
/// input() di Python
pub fn py_input(prompt: &str) -> String {
    py_print(prompt);
    py_flush();
    let mut l = String::new();
    match std::io::stdin().lock().read_line(&mut l) {
        Ok(0) | Err(_) => py_raise("EOFError", "EOF when reading a line"),
        _ => {}
    }
    if l.ends_with('\n') {
        l.pop();
    }
    if l.ends_with('\r') {
        l.pop();
    }
    l
}

// ---------------------------------------------------------------- valori

/// chiave di un dizionario
#[derive(Hash, PartialEq, Eq, Clone)]
pub enum HK {
    I(i64),
    S(String),
    B(bool),
    F(u64),
}

/// ogni valore di Python: come si scrive (repr, str), uguaglianza, ordine, chiave
pub trait PyV: Clone + Default + 'static {
    fn py_r(&self) -> String;
    fn py_s(&self) -> String {
        self.py_r()
    }
    fn py_eq_(&self, o: &Self) -> bool;
    fn py_cmp(&self, _o: &Self) -> std::cmp::Ordering {
        py_raise("TypeError", "'<' not supported between instances")
    }
    fn py_hk(&self) -> HK {
        py_raise("TypeError", "unhashable type")
    }
    /// 1 = intero, 2 = decimale, 0 = altro (per il formato delle f-string)
    fn py_kind(&self) -> u8 {
        0
    }
    fn py_f(&self) -> f64 {
        0.0
    }
}

impl PyV for i64 {
    fn py_r(&self) -> String {
        self.to_string()
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self == o
    }
    fn py_cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.cmp(o)
    }
    fn py_hk(&self) -> HK {
        HK::I(*self)
    }
    fn py_kind(&self) -> u8 {
        1
    }
    fn py_f(&self) -> f64 {
        *self as f64
    }
}
impl PyV for f64 {
    fn py_r(&self) -> String {
        py_fstr(*self)
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self == o
    }
    fn py_cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.partial_cmp(o).unwrap_or(std::cmp::Ordering::Equal)
    }
    fn py_hk(&self) -> HK {
        HK::F(if *self == 0.0 { 0 } else { self.to_bits() })
    }
    fn py_kind(&self) -> u8 {
        2
    }
    fn py_f(&self) -> f64 {
        *self
    }
}
impl PyV for bool {
    fn py_r(&self) -> String {
        py_bools(*self)
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self == o
    }
    fn py_cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.cmp(o)
    }
    fn py_hk(&self) -> HK {
        HK::B(*self)
    }
}
impl PyV for String {
    fn py_r(&self) -> String {
        py_repr_str(self)
    }
    fn py_s(&self) -> String {
        self.clone()
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self == o
    }
    fn py_cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.cmp(o)
    }
    fn py_hk(&self) -> HK {
        HK::S(self.clone())
    }
}
impl PyV for PyExc {
    fn py_r(&self) -> String {
        format!("{}({})", self.ty, py_repr_str(&self.msg))
    }
    fn py_s(&self) -> String {
        self.msg.clone()
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self == o
    }
}

pub fn py_bools(b: bool) -> String {
    if b { "True".into() } else { "False".into() }
}
pub fn py_eq<T: PyV>(a: &T, b: &T) -> bool {
    a.py_eq_(b)
}

/// numero decimale scritto come in Python (2.0, 1e+16, 1.5e-05)
pub fn py_fstr(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    let a = x.abs();
    if a != 0.0 && (a >= 1e16 || a < 1e-4) {
        let s = format!("{x:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let e: i32 = e.parse().unwrap_or(0);
        return format!("{m}e{}{:02}", if e < 0 { "-" } else { "+" }, e.abs());
    }
    let s = format!("{x}");
    if s.contains('.') { s } else { s + ".0" }
}

/// repr() di un testo
pub fn py_repr_str(v: &str) -> String {
    let q = if v.contains('\'') && !v.contains('"') { '"' } else { '\'' };
    let mut o = String::new();
    o.push(q);
    for c in v.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            '\'' if q == '\'' => o.push_str("\\'"),
            c => o.push(c),
        }
    }
    o.push(q);
    o
}

// ---------------------------------------------------------------- liste (condivise come in Python)

#[derive(Clone, Default)]
pub struct List<T>(Rc<RefCell<Vec<T>>>);

fn py_pos(n: usize, i: i64, what: &str) -> usize {
    let n = n as i64;
    let j = if i < 0 { i + n } else { i };
    if j < 0 || j >= n {
        py_raise("IndexError", what);
    }
    j as usize
}

fn py_slice_idx(a: i64, b: i64, n: usize) -> (usize, usize) {
    let n = n as i64;
    let a = if a < 0 { a + n } else { a }.clamp(0, n);
    let b = if b < 0 { b + n } else { b }.clamp(0, n);
    (a as usize, b.max(a) as usize)
}

impl<T: PyV> List<T> {
    pub fn new(v: Vec<T>) -> List<T> {
        List(Rc::new(RefCell::new(v)))
    }
    pub fn len(&self) -> i64 {
        self.0.borrow().len() as i64
    }
    pub fn snap(&self) -> Vec<T> {
        self.0.borrow().clone()
    }
    pub fn get(&self, i: i64) -> T {
        let b = self.0.borrow();
        b[py_pos(b.len(), i, "list index out of range")].clone()
    }
    pub fn set(&self, i: i64, v: T) {
        let mut b = self.0.borrow_mut();
        let p = py_pos(b.len(), i, "list assignment index out of range");
        b[p] = v;
    }
    pub fn append(&self, v: T) {
        self.0.borrow_mut().push(v);
    }
    pub fn extend(&self, o: List<T>) {
        let v = o.snap();
        self.0.borrow_mut().extend(v);
    }
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }
    pub fn copy(&self) -> List<T> {
        List::new(self.snap())
    }
    pub fn insert(&self, i: i64, v: T) {
        let mut b = self.0.borrow_mut();
        let n = b.len() as i64;
        let j = if i < 0 { (i + n).max(0) } else { i.min(n) };
        b.insert(j as usize, v);
    }
    pub fn pop(&self, i: i64) -> T {
        let mut b = self.0.borrow_mut();
        if b.is_empty() {
            drop(b);
            py_raise("IndexError", "pop from empty list");
        }
        let n = b.len();
        let p = py_pos(n, i, "pop index out of range");
        b.remove(p)
    }
    pub fn index(&self, x: T) -> i64 {
        match self.0.borrow().iter().position(|y| y.py_eq_(&x)) {
            Some(i) => i as i64,
            None => py_raise("ValueError", format!("{} is not in list", x.py_r())),
        }
    }
    pub fn count(&self, x: T) -> i64 {
        self.0.borrow().iter().filter(|y| y.py_eq_(&x)).count() as i64
    }
    pub fn remove(&self, x: T) {
        let p = self.0.borrow().iter().position(|y| y.py_eq_(&x));
        match p {
            Some(i) => {
                self.0.borrow_mut().remove(i);
            }
            None => py_raise("ValueError", "list.remove(x): x not in list"),
        }
    }
    pub fn contains(&self, x: T) -> bool {
        self.0.borrow().iter().any(|y| y.py_eq_(&x))
    }
    pub fn reverse(&self) {
        self.0.borrow_mut().reverse();
    }
    pub fn slice(&self, a: i64, b: i64) -> List<T> {
        let v = self.0.borrow();
        let (i, j) = py_slice_idx(a, b, v.len());
        List::new(v[i..j].to_vec())
    }
}

impl<T: PyV> PyV for List<T> {
    fn py_r(&self) -> String {
        let p: Vec<String> = self.0.borrow().iter().map(|x| x.py_r()).collect();
        format!("[{}]", p.join(", "))
    }
    fn py_eq_(&self, o: &Self) -> bool {
        let (a, b) = (self.snap(), o.snap());
        a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.py_eq_(y))
    }
    fn py_cmp(&self, o: &Self) -> std::cmp::Ordering {
        let (a, b) = (self.snap(), o.snap());
        for (x, y) in a.iter().zip(b.iter()) {
            let c = x.py_cmp(y);
            if c != std::cmp::Ordering::Equal {
                return c;
            }
        }
        a.len().cmp(&b.len())
    }
}

pub fn py_concat<T: PyV>(a: &List<T>, b: &List<T>) -> List<T> {
    let mut v = a.snap();
    v.extend(b.snap());
    List::new(v)
}
pub fn py_repeat_list<T: PyV>(a: &List<T>, n: i64) -> List<T> {
    let s = a.snap();
    let mut v = Vec::new();
    for _ in 0..n.max(0) {
        v.extend(s.iter().cloned());
    }
    List::new(v)
}
pub fn py_range(a: i64, b: i64, s: i64) -> List<i64> {
    List::new(py_range_iter(a, b, s).collect())
}
pub fn py_range_iter(a: i64, b: i64, s: i64) -> impl Iterator<Item = i64> {
    if s == 0 {
        py_raise("ValueError", "range() arg 3 must not be zero");
    }
    let mut i = a;
    std::iter::from_fn(move || {
        if (s > 0 && i < b) || (s < 0 && i > b) {
            let r = i;
            i += s;
            Some(r)
        } else {
            None
        }
    })
}
pub fn py_sort<T: PyV>(l: &List<T>, rev: bool) {
    let mut v = l.snap();
    v.sort_by(|x, y| if rev { y.py_cmp(x) } else { x.py_cmp(y) });
    *l.0.borrow_mut() = v;
}
pub fn py_sorted<T: PyV>(l: &List<T>, rev: bool) -> List<T> {
    let r = l.copy();
    py_sort(&r, rev);
    r
}
pub fn py_reversed<T: PyV>(l: &List<T>) -> List<T> {
    let r = l.copy();
    r.reverse();
    r
}
pub fn py_min_l<T: PyV>(l: &List<T>) -> T {
    let v = l.snap();
    let mut it = v.into_iter();
    let Some(mut m) = it.next() else { py_raise("ValueError", "min() arg is an empty sequence") };
    for x in it {
        if x.py_cmp(&m) == std::cmp::Ordering::Less {
            m = x;
        }
    }
    m
}
pub fn py_max_l<T: PyV>(l: &List<T>) -> T {
    let v = l.snap();
    let mut it = v.into_iter();
    let Some(mut m) = it.next() else { py_raise("ValueError", "max() arg is an empty sequence") };
    for x in it {
        if x.py_cmp(&m) == std::cmp::Ordering::Greater {
            m = x;
        }
    }
    m
}
pub fn py_sum_i(l: &List<i64>) -> i64 {
    l.snap().iter().sum()
}
pub fn py_sum_f(l: &List<f64>) -> f64 {
    l.snap().iter().sum()
}
pub fn py_choice<T: PyV>(l: &List<T>) -> T {
    let n = l.len();
    if n == 0 {
        py_raise("IndexError", "Cannot choose from an empty sequence");
    }
    l.get((py_rand_u64() % n as u64) as i64)
}

// ---------------------------------------------------------------- dizionari (con l'ordine di inserimento)

pub struct DictD<K, V> {
    keys: Vec<K>,
    vals: Vec<V>,
    idx: HashMap<HK, usize>,
}
impl<K, V> Default for DictD<K, V> {
    fn default() -> Self {
        DictD { keys: Vec::new(), vals: Vec::new(), idx: HashMap::new() }
    }
}
#[derive(Clone, Default)]
pub struct Dict<K, V>(Rc<RefCell<DictD<K, V>>>);

impl<K: PyV, V: PyV> Dict<K, V> {
    pub fn new() -> Dict<K, V> {
        Dict(Rc::new(RefCell::new(DictD::default())))
    }
    pub fn with(self, k: K, v: V) -> Dict<K, V> {
        self.set(k, v);
        self
    }
    pub fn set(&self, k: K, v: V) {
        let h = k.py_hk();
        let mut d = self.0.borrow_mut();
        match d.idx.get(&h) {
            Some(&i) => d.vals[i] = v,
            None => {
                let n = d.keys.len();
                d.idx.insert(h, n);
                d.keys.push(k);
                d.vals.push(v);
            }
        }
    }
    pub fn get(&self, k: K) -> V {
        let d = self.0.borrow();
        match d.idx.get(&k.py_hk()) {
            Some(&i) => d.vals[i].clone(),
            None => {
                drop(d);
                py_raise("KeyError", k.py_r())
            }
        }
    }
    pub fn get_or(&self, k: K, def: V) -> V {
        let d = self.0.borrow();
        match d.idx.get(&k.py_hk()) {
            Some(&i) => d.vals[i].clone(),
            None => def,
        }
    }
    pub fn has(&self, k: K) -> bool {
        self.0.borrow().idx.contains_key(&k.py_hk())
    }
    pub fn len(&self) -> i64 {
        self.0.borrow().keys.len() as i64
    }
    pub fn keys(&self) -> List<K> {
        List::new(self.0.borrow().keys.clone())
    }
    pub fn values(&self) -> List<V> {
        List::new(self.0.borrow().vals.clone())
    }
    pub fn items(&self) -> Vec<(K, V)> {
        let d = self.0.borrow();
        d.keys.iter().cloned().zip(d.vals.iter().cloned()).collect()
    }
    pub fn clear(&self) {
        *self.0.borrow_mut() = DictD::default();
    }
    pub fn update(&self, o: Dict<K, V>) {
        for (k, v) in o.items() {
            self.set(k, v);
        }
    }
    pub fn pop(&self, k: K) -> V {
        let v = self.get(k.clone());
        let mut d = self.0.borrow_mut();
        let i = d.idx[&k.py_hk()];
        d.keys.remove(i);
        d.vals.remove(i);
        let ks: Vec<HK> = d.keys.iter().map(|x| x.py_hk()).collect();
        d.idx = ks.into_iter().enumerate().map(|(i, h)| (h, i)).collect();
        v
    }
}

impl<K: PyV, V: PyV> PyV for Dict<K, V> {
    fn py_r(&self) -> String {
        let p: Vec<String> = self.items().iter().map(|(k, v)| format!("{}: {}", k.py_r(), v.py_r())).collect();
        format!("{{{}}}", p.join(", "))
    }
    fn py_eq_(&self, o: &Self) -> bool {
        self.len() == o.len() && self.items().iter().all(|(k, v)| o.has(k.clone()) && o.get(k.clone()).py_eq_(v))
    }
}

// ---------------------------------------------------------------- testo (gli indici contano i caratteri, come Python)

pub fn py_len(s: &str) -> i64 {
    s.chars().count() as i64
}
pub fn py_char_at(s: &str, i: i64) -> String {
    let v: Vec<char> = s.chars().collect();
    let n = v.len() as i64;
    let j = if i < 0 { i + n } else { i };
    if j < 0 || j >= n {
        py_raise("IndexError", "string index out of range");
    }
    v[j as usize].to_string()
}
pub fn py_str_slice(s: &str, a: i64, b: i64) -> String {
    let v: Vec<char> = s.chars().collect();
    let (i, j) = py_slice_idx(a, b, v.len());
    v[i..j].iter().collect()
}
pub fn py_chars(s: &str) -> List<String> {
    List::new(s.chars().map(|c| c.to_string()).collect())
}
pub fn py_contains(s: &str, x: &str) -> bool {
    s.contains(x)
}
pub fn py_find(s: &str, x: &str) -> i64 {
    match s.find(x) {
        Some(i) => s[..i].chars().count() as i64,
        None => -1,
    }
}
pub fn py_sindex(s: &str, x: &str) -> i64 {
    let i = py_find(s, x);
    if i < 0 {
        py_raise("ValueError", "substring not found");
    }
    i
}
pub fn py_count(s: &str, x: &str) -> i64 {
    if x.is_empty() {
        return py_len(s) + 1;
    }
    s.matches(x).count() as i64
}
pub fn py_split(s: &str) -> List<String> {
    List::new(s.split_whitespace().map(String::from).collect())
}
pub fn py_split_sep(s: &str, sep: &str) -> List<String> {
    if sep.is_empty() {
        py_raise("ValueError", "empty separator");
    }
    List::new(s.split(sep).map(String::from).collect())
}
pub fn py_join(sep: &str, l: &List<String>) -> String {
    l.snap().join(sep)
}
pub fn py_replace(s: &str, a: &str, b: &str) -> String {
    s.replace(a, b)
}
pub fn py_repeat(s: &str, n: i64) -> String {
    s.repeat(n.max(0) as usize)
}
pub fn py_strip_chars(s: &str, c: &str, how: &str) -> String {
    let f = |x: char| c.contains(x);
    match how {
        "lstrip" => s.trim_start_matches(f).to_string(),
        "rstrip" => s.trim_end_matches(f).to_string(),
        _ => s.trim_matches(f).to_string(),
    }
}
pub fn py_startswith(s: &str, x: &str) -> bool {
    s.starts_with(x)
}
pub fn py_endswith(s: &str, x: &str) -> bool {
    s.ends_with(x)
}
pub fn py_isdigit(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_numeric())
}
pub fn py_isalpha(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_alphabetic())
}
pub fn py_isspace(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_whitespace())
}
pub fn py_isupper(s: &str) -> bool {
    s != s.to_lowercase() && s == s.to_uppercase()
}
pub fn py_islower(s: &str) -> bool {
    s != s.to_uppercase() && s == s.to_lowercase()
}
pub fn py_title(s: &str) -> String {
    let mut o = String::new();
    let mut prev = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            if prev {
                o.extend(c.to_lowercase());
            } else {
                o.extend(c.to_uppercase());
            }
            prev = true;
        } else {
            o.push(c);
            prev = false;
        }
    }
    o
}
pub fn py_capitalize(s: &str) -> String {
    let l = s.to_lowercase();
    let mut c = l.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
pub fn py_ljust(s: &str, w: i64) -> String {
    format!("{s}{}", " ".repeat((w - py_len(s)).max(0) as usize))
}
pub fn py_rjust(s: &str, w: i64) -> String {
    format!("{}{s}", " ".repeat((w - py_len(s)).max(0) as usize))
}
pub fn py_center(s: &str, w: i64) -> String {
    let n = py_len(s);
    if n >= w {
        return s.to_string();
    }
    let t = w - n;
    let mut l = t / 2;
    if t % 2 == 1 && w % 2 == 1 {
        l += 1;
    }
    format!("{}{s}{}", " ".repeat(l as usize), " ".repeat((t - l) as usize))
}
pub fn py_zfill(s: &str, w: i64) -> String {
    let n = py_len(s);
    if n >= w {
        return s.to_string();
    }
    let z = "0".repeat((w - n) as usize);
    if s.starts_with('-') || s.starts_with('+') {
        format!("{}{z}{}", &s[..1], &s[1..])
    } else {
        format!("{z}{s}")
    }
}

/// formato delle f-string: [allineamento][0][larghezza][.decimali][f|d|s]
pub fn py_fmt<T: PyV>(x: &T, spec: &str) -> String {
    let b = spec.as_bytes();
    let (mut al, mut zero, mut w, mut prec, mut kind) = (0u8, false, 0usize, -1i64, 0u8);
    let mut i = 0;
    if i < b.len() && b"<>^".contains(&b[i]) {
        al = b[i];
        i += 1;
    }
    if i < b.len() && b[i] == b'0' {
        zero = true;
        i += 1;
    }
    while i < b.len() && b[i].is_ascii_digit() {
        w = w * 10 + (b[i] - b'0') as usize;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        prec = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            prec = prec * 10 + (b[i] - b'0') as i64;
            i += 1;
        }
    }
    if i < b.len() {
        kind = b[i];
    }
    let num = x.py_kind() != 0;
    let s = if prec >= 0 || kind == b'f' {
        format!("{:.*}", if prec < 0 { 6 } else { prec as usize }, x.py_f())
    } else {
        x.py_s()
    };
    let n = s.chars().count();
    if n >= w {
        return s;
    }
    if zero && num && al == 0 {
        if let Some(r) = s.strip_prefix('-') {
            return format!("-{}{r}", "0".repeat(w - n));
        }
        return format!("{}{s}", "0".repeat(w - n));
    }
    if al == 0 {
        al = if num { b'>' } else { b'<' };
    }
    match al {
        b'>' => format!("{}{s}", " ".repeat(w - n)),
        b'<' => format!("{s}{}", " ".repeat(w - n)),
        _ => {
            let l = (w - n) / 2;
            format!("{}{s}{}", " ".repeat(l), " ".repeat(w - n - l))
        }
    }
}

// ---------------------------------------------------------------- numeri

pub fn py_int(s: &str) -> i64 {
    let t = s.trim().replace('_', "");
    let t = t.strip_prefix('+').unwrap_or(&t);
    match t.parse::<i64>() {
        Ok(v) => v,
        Err(e) => match e.kind() {
            std::num::IntErrorKind::PosOverflow | std::num::IntErrorKind::NegOverflow => {
                py_raise("OverflowError", format!("numero intero troppo grande per Rust: {s}"))
            }
            _ => py_raise("ValueError", format!("invalid literal for int() with base 10: {}", py_repr_str(s))),
        },
    }
}
pub fn py_float(s: &str) -> f64 {
    let t = s.trim().replace('_', "").to_lowercase();
    match t.parse::<f64>() {
        Ok(v) => v,
        Err(_) => py_raise("ValueError", format!("could not convert string to float: {}", py_repr_str(s))),
    }
}
pub fn py_div(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        py_raise("ZeroDivisionError", "division by zero");
    }
    a / b
}
pub fn py_floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        py_raise("ZeroDivisionError", "integer division or modulo by zero");
    }
    let q = a / b;
    if a % b != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
}
pub fn py_floordiv_f(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        py_raise("ZeroDivisionError", "float floor division by zero");
    }
    (a / b).floor()
}
pub fn py_mod(a: i64, b: i64) -> i64 {
    if b == 0 {
        py_raise("ZeroDivisionError", "integer modulo by zero");
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r }
}
pub fn py_mod_f(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        py_raise("ZeroDivisionError", "float modulo");
    }
    let r = a % b;
    if r != 0.0 && ((r < 0.0) != (b < 0.0)) { r + b } else { r }
}
/// moltiplicazione tra interi: errore invece di un risultato sbagliato se supera i 64 bit
pub fn py_mul(a: i64, b: i64) -> i64 {
    match a.checked_mul(b) {
        Some(c) => c,
        None => py_raise("OverflowError", "risultato troppo grande per un intero di Rust (64 bit)"),
    }
}
pub fn py_ipow(b: i64, e: i64) -> i64 {
    if e < 0 {
        py_raise("ValueError", "esponente negativo tra interi: usa un decimale (2.0 ** -1)");
    }
    let mut r = 1i64;
    for _ in 0..e {
        r = py_mul(r, b);
    }
    r
}
pub fn py_abs_i(x: i64) -> i64 {
    x.abs()
}
/// round() di Python: con un pareggio esatto va al numero pari
pub fn py_round(x: f64) -> i64 {
    x.round_ties_even() as i64
}
pub fn py_round_n(x: f64, n: i64) -> f64 {
    if x.is_nan() || x.is_infinite() || n > 15 {
        return x;
    }
    format!("{:.*}", n.max(0) as usize, x).parse().unwrap_or(x)
}
pub fn py_sqrt(x: f64) -> f64 {
    if x < 0.0 {
        py_raise("ValueError", "math domain error");
    }
    x.sqrt()
}
pub fn py_log(x: f64) -> f64 {
    if x <= 0.0 {
        py_raise("ValueError", "math domain error");
    }
    x.ln()
}
pub fn py_gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}
fn py_rand_u64() -> u64 {
    PY_SEED.with(|s| {
        let mut x = *s.borrow();
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *s.borrow_mut() = x;
        x
    })
}
pub fn py_seed(x: i64) {
    PY_SEED.with(|s| *s.borrow_mut() = (x as u64).wrapping_mul(6364136223846793005) | 1);
}
pub fn py_random() -> f64 {
    (py_rand_u64() >> 11) as f64 / (1u64 << 53) as f64
}
pub fn py_randint(a: i64, b: i64) -> i64 {
    if b < a {
        py_raise("ValueError", "empty range for randint()");
    }
    a + (py_rand_u64() % ((b - a + 1) as u64)) as i64
}
