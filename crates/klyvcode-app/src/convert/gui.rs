//! Generazione automatica dell'interfaccia grafica (GUI) di un programma.
//!
//! 1. `analyze`: legge il programma Python (lo stesso albero del convertitore) e trova
//!    gli ingressi (ogni `input()`, con il testo della domanda, il tipo in cui viene
//!    convertito e le risposte previste), le funzioni con i parametri e i tipi dedotti,
//!    i messaggi, gli errori e le chiamate tra le funzioni.
//! 2. `Spec`: la descrizione dell'interfaccia (titolo, dimensioni, colori, disposizione,
//!    controlli). L'utente la modifica nel progettista; `apply_user` accetta solo le
//!    modifiche sicure (testi, tipo di controllo compatibile, ordine, colori), così ogni
//!    controllo resta collegato a qualcosa di vero.
//! 3. I generatori (`gui_web`, `gui_py`, `gui_java`) scrivono i file dell'interfaccia:
//!    i pulsanti chiamano le funzioni vere del programma, i campi diventano i valori di
//!    `input()` e i parametri, risultati ed errori compaiono nella finestra.

use super::infer::{self, Info};
use super::ir::*;
use crate::server::json_str;

/// Controllo per un `input()` del programma.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// identificatore stabile (c1, c2…)
    pub id: String,
    pub label: String,
    /// text, textarea, int, float, select, radio, checkbox, date, time, lines
    pub kind: String,
    pub options: Vec<String>,
    /// testo della domanda di input() (None = domanda calcolata, es. f-string)
    pub prompt: Option<String>,
    /// la domanda è dentro un ciclo: un valore per riga
    pub repeat: bool,
    /// conversione fatta dal programma: str, int, float
    pub conv: &'static str,
    pub line: usize,
    /// dove si trova: «programma» o il nome della funzione
    pub scope: String,
}

/// Parametro di una funzione.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub label: String,
    /// text, textarea, int, float, checkbox, select, radio, list
    pub kind: String,
    pub options: Vec<String>,
    pub ty: Ty,
    /// valore iniziale (dal valore predefinito del parametro)
    pub default: String,
}

/// Funzione del programma che diventa un pulsante.
#[derive(Debug, Clone, PartialEq)]
pub struct FuncUi {
    pub name: String,
    pub label: String,
    pub button: String,
    pub doc: String,
    pub params: Vec<Param>,
    pub ret: Ty,
    pub line: usize,
    pub prints: bool,
    pub reads_input: bool,
    pub show: bool,
    /// perché non si può collegare da sola (parametro senza controllo adatto)
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub bg: String,
    pub fg: String,
    pub accent: String,
    /// "colonna" o "due"
    pub layout: String,
    pub run_label: String,
    /// il programma principale fa qualcosa (non solo definizioni)
    pub has_program: bool,
    pub run_show: bool,
    pub out_label: String,
    pub fields: Vec<Field>,
    pub funcs: Vec<FuncUi>,
    /// testi stampati e messaggi degli errori sollevati (per il resoconto)
    pub messages: Vec<String>,
    /// tipi di errore che il programma può sollevare
    pub errors: Vec<String>,
    /// chiamate tra le funzioni (chi chiama, chiamata)
    pub calls: Vec<(String, String)>,
    /// elementi da configurare a mano o limiti trovati
    pub problems: Vec<String>,
    /// il programma termina con sys.exit
    pub uses_exit: bool,
}

/// Tipi di controllo validi per un input() (e per i parametri di testo).
pub const FIELD_KINDS: &[&str] = &[
    "text", "textarea", "int", "float", "select", "radio", "checkbox", "date", "time",
];

fn walk_e<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr, Option<&'a Expr>), parent: Option<&'a Expr>) {
    f(e, parent);
    let mut w = |x: &'a Expr| walk_e(x, f, Some(e));
    match &e.k {
        E::FStr(p) => {
            for x in p {
                if let FPart::Expr(x, _, _) = x {
                    w(x);
                }
            }
        }
        E::List(v) | E::Tuple(v) => v.iter().for_each(w),
        E::Dict(v) => {
            for (a, b) in v {
                w(a);
                w(b);
            }
        }
        E::Bin(_, a, b) | E::And(a, b) | E::Or(a, b) | E::Index(a, b) => {
            w(a);
            w(b);
        }
        E::Cmp(a, v) => {
            w(a);
            for (_, x) in v {
                w(x);
            }
        }
        E::Un(_, a) | E::Attr(a, _) => w(a),
        E::IfExp(a, b, c) => {
            w(a);
            w(b);
            w(c);
        }
        E::Call(a, v, kw) => {
            w(a);
            v.iter().for_each(&mut w);
            for (_, x) in kw {
                w(x);
            }
        }
        E::Slice(a, b, c) => {
            w(a);
            if let Some(b) = b {
                w(b);
            }
            if let Some(c) = c {
                w(c);
            }
        }
        E::ListComp(a, _, b, c) => {
            w(a);
            w(b);
            if let Some(c) = c {
                w(c);
            }
        }
        _ => {}
    }
}

fn target_exprs<'a>(t: &'a Target, out: &mut Vec<&'a Expr>) {
    match t {
        Target::Name(_) => {}
        Target::Index(a, b) => {
            out.push(a);
            out.push(b);
        }
        Target::Attr(a, _) => out.push(a),
        Target::Tuple(v) => v.iter().for_each(|x| target_exprs(x, out)),
    }
}

/// Visita le istruzioni: (istruzione, dentro un ciclo, funzione che la contiene).
fn walk_s<'a>(b: &'a [Stmt], in_loop: bool, scope: &str, f: &mut dyn FnMut(&'a Stmt, bool, &str)) {
    for s in b {
        f(s, in_loop, scope);
        match &s.k {
            S::If(a, e) => {
                for (_, x) in a {
                    walk_s(x, in_loop, scope, f);
                }
                walk_s(e, in_loop, scope, f);
            }
            S::While(_, x) | S::For(_, _, x) => walk_s(x, true, scope, f),
            S::Try(x, h, fin) => {
                walk_s(x, in_loop, scope, f);
                for y in h {
                    walk_s(&y.body, in_loop, scope, f);
                }
                walk_s(fin, in_loop, scope, f);
            }
            S::Def(d) => walk_s(&d.body, false, &d.name, f),
            S::Class(c) => {
                for m in &c.methods {
                    walk_s(&m.body, false, &format!("{}.{}", c.name, m.name), f);
                }
            }
            _ => {}
        }
    }
}

/// Espressioni dirette di un'istruzione (non quelle dei blocchi annidati).
fn stmt_exprs(s: &Stmt) -> Vec<&Expr> {
    let mut v = Vec::new();
    match &s.k {
        S::Expr(e) | S::Return(Some(e)) | S::Raise(Some(e)) => v.push(e),
        S::Assign(t, e, _) | S::AugAssign(t, _, e) => {
            target_exprs(t, &mut v);
            v.push(e);
        }
        S::If(a, _) => a.iter().for_each(|(c, _)| v.push(c)),
        S::While(c, _) | S::For(_, c, _) => v.push(c),
        S::Assert(a, b) => {
            v.push(a);
            if let Some(b) = b {
                v.push(b);
            }
        }
        S::Def(d) => {
            for (_, dflt, _) in &d.params {
                if let Some(x) = dflt {
                    v.push(x);
                }
            }
        }
        _ => {}
    }
    v
}

fn is_input(e: &Expr) -> bool {
    matches!(&e.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "input"))
}

fn any_call(e: &Expr) -> bool {
    let mut found = false;
    walk_e(
        e,
        &mut |x, _| {
            if matches!(&x.k, E::Call(..) | E::ListComp(..)) {
                found = true;
            }
        },
        None,
    );
    found
}

/// Etichetta leggibile dal testo della domanda («Quanti anni hai? » → «Quanti anni hai?»).
pub fn label_of(prompt: &str) -> String {
    let t = prompt.trim();
    let t = t.trim_end_matches([':', '>', '-', '=']).trim();
    if t.is_empty() {
        return String::new();
    }
    let mut c = t.chars();
    let first = c.next().map(|x| x.to_uppercase().collect::<String>()).unwrap_or_default();
    format!("{first}{}", c.as_str())
}

/// Nome di variabile o funzione → etichetta («prezzo_unitario» → «Prezzo unitario»).
pub fn label_of_name(n: &str) -> String {
    label_of(&n.trim_matches('_').replace('_', " "))
}

fn kind_for_ty(t: &Ty) -> Option<&'static str> {
    Some(match t {
        Ty::Int => "int",
        Ty::Float => "float",
        Ty::Bool => "checkbox",
        Ty::Str | Ty::Unknown => "text",
        Ty::List(e) if matches!(**e, Ty::Int | Ty::Float | Ty::Str | Ty::Bool) => "list",
        _ => return None,
    })
}

fn lit(e: &Expr) -> String {
    match &e.k {
        E::Int(n) => n.to_string(),
        E::Float(f) => format!("{f:?}"),
        E::Str(s) => s.clone(),
        E::Bool(b) => if *b { "1" } else { "" }.into(),
        E::Un(UnOp::Neg, x) => match &x.k {
            E::Int(n) => format!("-{n}"),
            E::Float(f) => format!("-{f:?}"),
            _ => String::new(),
        },
        E::List(v) | E::Tuple(v) => v.iter().map(lit).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Programma senza la parte principale: definizioni, import e variabili con valori
/// semplici. Serve a chiamare le funzioni da sole (i pulsanti) senza eseguire il resto.
pub fn library(m: &Module) -> Module {
    let body = m
        .body
        .iter()
        .filter(|s| match &s.k {
            S::Def(_) | S::Class(_) | S::Import(..) | S::FromImport(..) | S::Comment(_) => true,
            S::Assign(Target::Name(_), e, _) => !any_call(e),
            _ => false,
        })
        .cloned()
        .collect();
    Module {
        body,
        doc: m.doc.clone(),
    }
}

/// Analizza il programma Python e propone l'interfaccia.
pub fn analyze(src: &str, title: &str) -> Result<(Spec, Module, Info), String> {
    let mut m = super::pyparse::parse(src).map_err(|d| {
        format!(
            "il programma non si può analizzare (riga {}): {}",
            d.line, d.msg
        )
    })?;
    let info = infer::analyze(&mut m);
    let mut sp = Spec {
        title: title.to_string(),
        width: 760,
        height: 560,
        bg: "#f5f7fa".into(),
        fg: "#1d2330".into(),
        accent: "#2f6fde".into(),
        layout: "colonna".into(),
        run_label: "Esegui il programma".into(),
        has_program: false,
        run_show: true,
        out_label: "Risultati".into(),
        fields: Vec::new(),
        funcs: Vec::new(),
        messages: Vec::new(),
        errors: Vec::new(),
        calls: Vec::new(),
        problems: Vec::new(),
        uses_exit: false,
    };
    // il programma principale fa qualcosa oltre a definire funzioni e costanti?
    sp.has_program = m.body.iter().any(|s| match &s.k {
        S::Def(_) | S::Class(_) | S::Import(..) | S::FromImport(..) | S::Comment(_) | S::Pass => false,
        S::Assign(Target::Name(_), e, _) => any_call(e),
        _ => true,
    });
    // ingressi: ogni chiamata a input(), in ordine di scrittura
    let mut var_of: Vec<(String, String, String)> = Vec::new(); // (ambito, variabile, campo)
    let top_funcs: Vec<String> = m
        .body
        .iter()
        .filter_map(|s| match &s.k {
            S::Def(f) => Some(f.name.clone()),
            _ => None,
        })
        .collect();
    let mut fields: Vec<Field> = Vec::new();
    let mut prints_in: Vec<String> = Vec::new();
    let mut inputs_in: Vec<String> = Vec::new();
    let mut calls: Vec<(String, String)> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut uses_exit = false;
    let mut cmps: Vec<(String, String, String)> = Vec::new(); // (ambito, variabile, valore confrontato)
    walk_s(&m.body, false, "", &mut |s, in_loop, scope| {
        let scope_name = if scope.is_empty() { "programma" } else { scope };
        // variabile = input(...) / int(input(...))
        let assigned = match &s.k {
            S::Assign(Target::Name(v), e, _) => Some((v.clone(), e)),
            _ => None,
        };
        if let S::Raise(Some(e)) = &s.k {
            if let E::Call(f, a, _) = &e.k {
                if let E::Name(n) = &f.k {
                    if !errors.contains(n) {
                        errors.push(n.clone());
                    }
                }
                if let Some(E::Str(t)) = a.first().map(|x| &x.k) {
                    if !messages.contains(t) {
                        messages.push(t.clone());
                    }
                }
            }
        }
        for e in stmt_exprs(s) {
            walk_e(
                e,
                &mut |x, parent| {
                    if let E::Call(f, a, _) = &x.k {
                        if let E::Name(n) = &f.k {
                            if n == "print" {
                                if !prints_in.contains(&scope_name.to_string()) {
                                    prints_in.push(scope_name.to_string());
                                }
                                if let Some(E::Str(t)) = a.first().map(|y| &y.k) {
                                    if !messages.contains(t) && messages.len() < 40 {
                                        messages.push(t.clone());
                                    }
                                }
                            }
                            if top_funcs.contains(n) && !scope.is_empty() {
                                let p = (scope.to_string(), n.clone());
                                if !calls.contains(&p) && scope != n {
                                    calls.push(p);
                                }
                            }
                        }
                        if let E::Attr(o, a2) = &f.k {
                            if a2 == "exit" && matches!(&o.k, E::Name(n) if n == "sys") {
                                uses_exit = true;
                            }
                        }
                    }
                    if let E::Name(n) = &x.k {
                        if n == "exit" || n == "quit" {
                            if let Some(p) = parent {
                                if matches!(&p.k, E::Call(f, _, _) if std::ptr::eq(&**f, x)) {
                                    uses_exit = true;
                                }
                            }
                        }
                    }
                    if !is_input(x) {
                        return;
                    }
                    if !inputs_in.contains(&scope_name.to_string()) {
                        inputs_in.push(scope_name.to_string());
                    }
                    let conv = match parent.map(|p| &p.k) {
                        Some(E::Call(f, a, _)) if a.len() == 1 && std::ptr::eq(&a[0], x) => {
                            match &f.k {
                                E::Name(n) if n == "int" => "int",
                                E::Name(n) if n == "float" => "float",
                                _ => "str",
                            }
                        }
                        _ => "str",
                    };
                    let prompt = match &x.k {
                        E::Call(_, a, _) => match a.first().map(|y| &y.k) {
                            Some(E::Str(t)) => Some(t.clone()),
                            None => Some(String::new()),
                            _ => None,
                        },
                        _ => None,
                    };
                    // stessa domanda già vista nello stesso modo: stesso campo
                    if let Some(p) = &prompt {
                        if let Some(f0) = fields.iter_mut().find(|f| f.prompt.as_deref() == Some(p.as_str()) && !p.is_empty()) {
                            if in_loop {
                                f0.repeat = true;
                            }
                            if let Some((v, _)) = &assigned {
                                var_of.push((scope.to_string(), v.clone(), f0.id.clone()));
                            }
                            return;
                        }
                    }
                    let n = fields.len() + 1;
                    let mut label = prompt.as_deref().map(label_of).unwrap_or_default();
                    if label.is_empty() {
                        label = match &assigned {
                            Some((v, _)) => label_of_name(v),
                            None => format!("Valore {n}"),
                        };
                    }
                    let id = format!("c{n}");
                    if let Some((v, _)) = &assigned {
                        var_of.push((scope.to_string(), v.clone(), id.clone()));
                    }
                    fields.push(Field {
                        id,
                        label,
                        kind: match conv {
                            "int" => "int",
                            "float" => "float",
                            _ => "text",
                        }
                        .into(),
                        options: Vec::new(),
                        prompt,
                        repeat: in_loop,
                        conv,
                        line: x.line,
                        scope: scope_name.to_string(),
                    });
                },
                None,
            );
            // confronti con testi fissi: variabile == "s" / variabile in ("a", "b")
            walk_e(
                e,
                &mut |x, _| {
                    if let E::Cmp(a, v) = &x.k {
                        let var = match &a.k {
                            E::Name(n) => Some(n.clone()),
                            E::Call(f, args, _) if args.is_empty() => match &f.k {
                                E::Attr(o, meth) if matches!(meth.as_str(), "strip" | "lower" | "upper") => match &o.k {
                                    E::Name(n) => Some(n.clone()),
                                    _ => None,
                                },
                                _ => None,
                            },
                            _ => None,
                        };
                        let Some(var) = var else { return };
                        if v.len() != 1 {
                            return;
                        }
                        match (&v[0].0, &v[0].1.k) {
                            (CmpOp::Eq | CmpOp::Ne, E::Str(t)) => cmps.push((scope.to_string(), var, t.clone())),
                            (CmpOp::In | CmpOp::NotIn, E::List(l) | E::Tuple(l)) => {
                                for y in l {
                                    if let E::Str(t) = &y.k {
                                        cmps.push((scope.to_string(), var.clone(), t.clone()));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                },
                None,
            );
        }
    });
    // risposte previste → scelta tra opzioni
    for f in fields.iter_mut() {
        if f.conv != "str" {
            continue;
        }
        let vars: Vec<&(String, String, String)> = var_of.iter().filter(|(_, _, id)| *id == f.id).collect();
        let mut opts: Vec<String> = Vec::new();
        for (sc, v, _) in vars {
            for (sc2, v2, t) in &cmps {
                if sc2 == sc && v2 == v && !opts.contains(t) {
                    opts.push(t.clone());
                }
            }
        }
        if opts.len() >= 2 && !f.repeat {
            f.kind = if opts.len() <= 4 { "radio" } else { "select" }.into();
            f.options = opts;
        }
    }
    sp.fields = fields;
    sp.messages = messages;
    sp.errors = errors;
    sp.calls = calls;
    sp.uses_exit = uses_exit;
    // variabili del programma principale che la libreria non ha (calcolate con funzioni)
    let lib = library(&m);
    let lib_vars: Vec<String> = lib
        .body
        .iter()
        .filter_map(|s| match &s.k {
            S::Assign(Target::Name(n), _, _) => Some(n.clone()),
            _ => None,
        })
        .collect();
    let main_vars: Vec<String> = info
        .scopes
        .get("")
        .map(|s| s.keys().cloned().collect())
        .unwrap_or_default();
    for s in &m.body {
        let S::Def(f) = &s.k else { continue };
        if f.name.starts_with('_') {
            continue;
        }
        let sig = info.funcs.get(&f.name).cloned().unwrap_or_default();
        let mut params = Vec::new();
        let mut problem = None;
        for (i, (pn, dflt, _)) in f.params.iter().enumerate() {
            let ty = sig.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
            let kind = match kind_for_ty(&ty) {
                Some(k) => k,
                None => {
                    problem = Some(format!(
                        "il parametro «{pn}» è di tipo {}: non c'è un controllo adatto; configura a mano questa funzione nel codice dell'interfaccia",
                        ty.name()
                    ));
                    "text"
                }
            };
            params.push(Param {
                name: pn.clone(),
                label: label_of_name(pn),
                kind: kind.into(),
                options: Vec::new(),
                ty,
                default: dflt.as_ref().map(lit).unwrap_or_default(),
            });
        }
        // variabili globali calcolate dal programma principale: la funzione da sola non le ha
        let mut uses: Vec<String> = Vec::new();
        walk_s(&f.body, false, &f.name, &mut |s2, _, _| {
            for e in stmt_exprs(s2) {
                walk_e(
                    e,
                    &mut |x, _| {
                        if let E::Name(n) = &x.k {
                            if main_vars.contains(n)
                                && !lib_vars.contains(n)
                                && !f.params.iter().any(|p| &p.0 == n)
                                && !info.funcs.contains_key(n)
                                && !uses.contains(n)
                                && info
                                    .scopes
                                    .get(&f.name)
                                    .is_none_or(|sc| !sc.contains_key(n) || info.globals_in.get(&f.name).is_some_and(|g| g.contains(n)))
                            {
                                uses.push(n.clone());
                            }
                        }
                    },
                    None,
                );
            }
        });
        if !uses.is_empty() && problem.is_none() && sp.has_program {
            sp.problems.push(format!(
                "la funzione «{}» usa {} calcolat{} dal programma principale: con il suo pulsante, da sola, quei valori non ci sono (meglio usare «{}»)",
                f.name,
                uses.iter().map(|u| format!("«{u}»")).collect::<Vec<_>>().join(", "),
                if uses.len() == 1 { "a" } else { "e" },
                sp.run_label
            ));
        }
        if let Some(p) = &problem {
            sp.problems.push(format!("funzione «{}»: {p}", f.name));
        }
        // la funzione chiamata solo come punto di partenza (main) non serve due volte
        let is_entry = f.params.is_empty()
            && (f.name == "main" || f.name == "principale")
            && sp.has_program;
        sp.funcs.push(FuncUi {
            name: f.name.clone(),
            label: label_of_name(&f.name),
            button: if f.params.is_empty() {
                format!("Esegui {}", f.name)
            } else {
                "Calcola".into()
            },
            doc: f.doc.clone().unwrap_or_default().lines().next().unwrap_or("").trim().to_string(),
            params,
            ret: sig.ret.clone(),
            line: f.line,
            prints: prints_in.contains(&f.name),
            reads_input: inputs_in.contains(&f.name),
            show: problem.is_none() && !is_entry && uses.is_empty(),
            problem,
        });
    }
    if sp.fields.iter().any(|f| f.prompt.is_none()) {
        sp.problems.push("alcune domande di input() sono calcolate (per esempio f-string): i loro campi vengono usati nell'ordine in cui il programma le fa".into());
    }
    if uses_exit {
        sp.problems.push("il programma usa sys.exit: nell'interfaccia ferma il calcolo in corso, non chiude la finestra".into());
    }
    if !sp.has_program && sp.funcs.iter().all(|f| !f.show) {
        sp.problems.push("il programma non fa niente da solo e non ha funzioni da collegare: non c'è niente da mettere nell'interfaccia".into());
    }
    if !sp.has_program {
        sp.run_show = false;
    }
    Ok((sp, m, info))
}

fn jarr(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(","))
}

/// Descrizione dell'interfaccia in JSON (per il progettista e per collegamenti.json).
pub fn spec_json(sp: &Spec) -> String {
    let fields: Vec<String> = sp
        .fields
        .iter()
        .map(|f| {
            format!(
                r#"{{"id":{},"label":{},"kind":{},"options":{},"prompt":{},"repeat":{},"conv":{},"line":{},"scope":{}}}"#,
                json_str(&f.id),
                json_str(&f.label),
                json_str(&f.kind),
                jarr(&f.options),
                f.prompt.as_deref().map(json_str).unwrap_or("null".into()),
                f.repeat,
                json_str(f.conv),
                f.line,
                json_str(&f.scope)
            )
        })
        .collect();
    let funcs: Vec<String> = sp
        .funcs
        .iter()
        .map(|f| {
            let ps: Vec<String> = f
                .params
                .iter()
                .map(|p| {
                    format!(
                        r#"{{"name":{},"label":{},"kind":{},"options":{},"type":{},"default":{}}}"#,
                        json_str(&p.name),
                        json_str(&p.label),
                        json_str(&p.kind),
                        jarr(&p.options),
                        json_str(&p.ty.name()),
                        json_str(&p.default)
                    )
                })
                .collect();
            format!(
                r#"{{"name":{},"label":{},"button":{},"doc":{},"params":[{}],"ret":{},"line":{},"prints":{},"reads_input":{},"show":{},"problem":{}}}"#,
                json_str(&f.name),
                json_str(&f.label),
                json_str(&f.button),
                json_str(&f.doc),
                ps.join(","),
                json_str(&f.ret.name()),
                f.line,
                f.prints,
                f.reads_input,
                f.show,
                f.problem.as_deref().map(json_str).unwrap_or("null".into())
            )
        })
        .collect();
    let calls: Vec<String> = sp
        .calls
        .iter()
        .map(|(a, b)| format!("[{},{}]", json_str(a), json_str(b)))
        .collect();
    format!(
        r#"{{"title":{},"width":{},"height":{},"bg":{},"fg":{},"accent":{},"layout":{},"run_label":{},"has_program":{},"run_show":{},"out_label":{},"fields":[{}],"funcs":[{}],"messages":{},"errors":{},"calls":[{}],"problems":{},"uses_exit":{}}}"#,
        json_str(&sp.title),
        sp.width,
        sp.height,
        json_str(&sp.bg),
        json_str(&sp.fg),
        json_str(&sp.accent),
        json_str(&sp.layout),
        json_str(&sp.run_label),
        sp.has_program,
        sp.run_show,
        json_str(&sp.out_label),
        fields.join(","),
        funcs.join(","),
        jarr(&sp.messages),
        jarr(&sp.errors),
        calls.join(","),
        jarr(&sp.problems),
        sp.uses_exit
    )
}

fn color_ok(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

fn clean_text(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn opts_of(j: &crate::json::Json) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for x in j.as_array().unwrap_or(&[]) {
        if let Some(s) = x.as_str() {
            let s = clean_text(s, 200);
            if !s.is_empty() && !v.contains(&s) && v.len() < 50 {
                v.push(s);
            }
        }
    }
    v
}

/// Applica le scelte dell'utente (dal progettista) alla proposta dell'analisi. Si
/// accettano solo modifiche che lasciano ogni controllo collegato: testi, colori,
/// dimensioni, ordine, visibilità delle funzioni e tipi di controllo compatibili.
pub fn apply_user(sp: &mut Spec, user: &str) -> Result<(), String> {
    let j = crate::json::parse(user).map_err(|e| format!("progetto dell'interfaccia non valido: {e}"))?;
    let s = |k: &str| j.get(k).and_then(|v| v.as_str());
    if let Some(t) = s("title") {
        let t = clean_text(t, 120);
        if !t.is_empty() {
            sp.title = t;
        }
    }
    if let Some(w) = j.get("width").and_then(|v| v.as_f64()) {
        sp.width = (w as u32).clamp(320, 2400);
    }
    if let Some(h) = j.get("height").and_then(|v| v.as_f64()) {
        sp.height = (h as u32).clamp(240, 1600);
    }
    for (k, dst) in [("bg", &mut sp.bg), ("fg", &mut sp.fg), ("accent", &mut sp.accent)] {
        if let Some(c) = s(k) {
            if !color_ok(c) {
                return Err(format!("colore non valido: «{c}» (scrivilo come #RRGGBB)"));
            }
            *dst = c.to_ascii_lowercase();
        }
    }
    if let Some(l) = s("layout") {
        if l != "colonna" && l != "due" {
            return Err(format!("disposizione sconosciuta: «{l}»"));
        }
        sp.layout = l.into();
    }
    for (k, dst) in [("run_label", &mut sp.run_label), ("out_label", &mut sp.out_label)] {
        if let Some(t) = s(k) {
            let t = clean_text(t, 80);
            if !t.is_empty() {
                *dst = t;
            }
        }
    }
    if let Some(b) = j.get("run_show").and_then(|v| v.as_bool()) {
        sp.run_show = b && sp.has_program;
    }
    if let Some(arr) = j.get("fields").and_then(|v| v.as_array()) {
        let mut order: Vec<Field> = Vec::new();
        for x in arr {
            let Some(id) = x.get("id").and_then(|v| v.as_str()) else { continue };
            let Some(f) = sp.fields.iter().find(|f| f.id == id).cloned() else { continue };
            if order.iter().any(|o| o.id == f.id) {
                continue;
            }
            let mut f = f;
            if let Some(t) = x.get("label").and_then(|v| v.as_str()) {
                let t = clean_text(t, 120);
                if !t.is_empty() {
                    f.label = t;
                }
            }
            if let Some(o) = x.get("options") {
                f.options = opts_of(o);
            }
            if let Some(k) = x.get("kind").and_then(|v| v.as_str()) {
                if f.repeat {
                    // un valore per riga: resta un'area di testo
                } else if !FIELD_KINDS.contains(&k) {
                    return Err(format!("tipo di controllo sconosciuto: «{k}»"));
                } else {
                    f.kind = k.into();
                }
            }
            if matches!(f.kind.as_str(), "select" | "radio") && f.options.len() < 2 {
                return Err(format!(
                    "«{}»: per una scelta tra opzioni servono almeno due opzioni",
                    f.label
                ));
            }
            if f.kind == "checkbox" && f.options.len() != 2 {
                return Err(format!(
                    "«{}»: una casella di spunta ha bisogno di due valori (spuntata, non spuntata), per esempio «s» e «n»",
                    f.label
                ));
            }
            order.push(f);
        }
        // nessun ingresso può sparire: il programma ne ha bisogno
        for f in &sp.fields {
            if !order.iter().any(|o| o.id == f.id) {
                order.push(f.clone());
            }
        }
        sp.fields = order;
    }
    if let Some(arr) = j.get("funcs").and_then(|v| v.as_array()) {
        let mut order: Vec<FuncUi> = Vec::new();
        for x in arr {
            let Some(n) = x.get("name").and_then(|v| v.as_str()) else { continue };
            let Some(mut f) = sp.funcs.iter().find(|f| f.name == n).cloned() else { continue };
            if order.iter().any(|o| o.name == f.name) {
                continue;
            }
            for (k, dst) in [("label", &mut f.label), ("button", &mut f.button)] {
                if let Some(t) = x.get(k).and_then(|v| v.as_str()) {
                    let t = clean_text(t, 120);
                    if !t.is_empty() {
                        *dst = t;
                    }
                }
            }
            if let Some(b) = x.get("show").and_then(|v| v.as_bool()) {
                if b && f.problem.is_some() {
                    return Err(format!(
                        "la funzione «{}» non si può collegare da sola: {}",
                        f.name,
                        f.problem.clone().unwrap_or_default()
                    ));
                }
                f.show = b;
            }
            if let Some(ps) = x.get("params").and_then(|v| v.as_array()) {
                for px in ps {
                    let Some(pn) = px.get("name").and_then(|v| v.as_str()) else { continue };
                    let Some(p) = f.params.iter_mut().find(|p| p.name == pn) else { continue };
                    if let Some(t) = px.get("label").and_then(|v| v.as_str()) {
                        let t = clean_text(t, 120);
                        if !t.is_empty() {
                            p.label = t;
                        }
                    }
                    if let Some(o) = px.get("options") {
                        p.options = opts_of(o);
                    }
                    if let Some(k) = px.get("kind").and_then(|v| v.as_str()) {
                        // il controllo deve dare un valore del tipo giusto
                        let ok: &[&str] = match &p.ty {
                            Ty::Str | Ty::Unknown => &["text", "textarea", "select", "radio", "date", "time"],
                            Ty::Int => &["int", "select", "radio"],
                            Ty::Float => &["float", "select", "radio"],
                            Ty::Bool => &["checkbox"],
                            _ => &["list"],
                        };
                        if !ok.contains(&k) {
                            return Err(format!(
                                "«{}»: il parametro è di tipo {}, il controllo «{k}» non può dargli il valore giusto",
                                p.label,
                                p.ty.name()
                            ));
                        }
                        p.kind = k.into();
                    }
                    if matches!(p.kind.as_str(), "select" | "radio") {
                        if p.options.len() < 2 {
                            return Err(format!("«{}»: per una scelta tra opzioni servono almeno due opzioni", p.label));
                        }
                        let bad = p.options.iter().find(|o| match &p.ty {
                            Ty::Int => o.parse::<i64>().is_err(),
                            Ty::Float => o.parse::<f64>().is_err(),
                            _ => false,
                        });
                        if let Some(b) = bad {
                            return Err(format!("«{}»: l'opzione «{b}» non è un numero del tipo {}", p.label, p.ty.name()));
                        }
                    }
                }
            }
            order.push(f);
        }
        for f in &sp.funcs {
            if !order.iter().any(|o| o.name == f.name) {
                order.push(f.clone());
            }
        }
        sp.funcs = order;
    }
    if !sp.run_show && !sp.funcs.iter().any(|f| f.show) {
        return Err("l'interfaccia sarebbe vuota: mostra il pulsante del programma o almeno una funzione".into());
    }
    Ok(())
}

/// Testo per la conversione di un parametro (tipo degli elementi di una lista).
pub fn elem_code(t: &Ty) -> &'static str {
    match t {
        Ty::Int => "int",
        Ty::Float => "float",
        Ty::Bool => "bool",
        Ty::List(e) => elem_code(e),
        _ => "str",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROG: &str = "def area(base: float, altezza: float) -> float:\n    \"\"\"Area del rettangolo.\"\"\"\n    return base * altezza\n\ndef media(voti: list[int]) -> float:\n    if not voti:\n        raise ValueError(\"nessun voto\")\n    return sum(voti) / len(voti)\n\nnome = input(\"Come ti chiami? \")\neta = int(input(\"Quanti anni hai: \"))\nrisp = input(\"Vuoi la media? (s/n) \")\nif risp == \"s\":\n    print(\"Media:\", media([6, 8]))\nelif risp == \"n\":\n    print(\"ok\")\nfor i in range(2):\n    v = float(input(\"Valore: \"))\n    print(area(v, 2.0))\nprint(\"Ciao\", nome, eta)\n";

    #[test]
    fn analysis_finds_inputs_functions_and_options() {
        let (sp, _, _) = analyze(PROG, "Prova").unwrap();
        let k: Vec<(&str, &str, bool)> = sp
            .fields
            .iter()
            .map(|f| (f.label.as_str(), f.kind.as_str(), f.repeat))
            .collect();
        assert_eq!(
            k,
            vec![
                ("Come ti chiami?", "text", false),
                ("Quanti anni hai", "int", false),
                ("Vuoi la media? (s/n)", "radio", false),
                ("Valore", "float", true),
            ]
        );
        assert_eq!(sp.fields[2].options, vec!["s", "n"]);
        assert_eq!(sp.fields[3].conv, "float");
        let f: Vec<(&str, Vec<&str>)> = sp
            .funcs
            .iter()
            .map(|f| (f.name.as_str(), f.params.iter().map(|p| p.kind.as_str()).collect()))
            .collect();
        assert_eq!(f, vec![("area", vec!["float", "float"]), ("media", vec!["list"])]);
        assert_eq!(sp.funcs[0].doc, "Area del rettangolo.");
        assert!(sp.has_program && sp.run_show);
        assert_eq!(sp.errors, vec!["ValueError"]);
        assert!(sp.messages.contains(&"nessun voto".to_string()));
        assert!(sp.problems.is_empty(), "{:?}", sp.problems);
        // il JSON si rilegge
        assert!(crate::json::parse(&spec_json(&sp)).is_ok());
    }

    #[test]
    fn user_changes_are_checked() {
        let (mut sp, _, _) = analyze(PROG, "Prova").unwrap();
        apply_user(&mut sp, r##"{"title":"Calcoli","bg":"#101010","layout":"due","fields":[{"id":"c3","label":"Media?","kind":"select","options":["s","n"]},{"id":"c1","label":"Nome"}],"funcs":[{"name":"media","label":"Media voti","button":"Calcola media"},{"name":"area","show":false}]}"##).unwrap();
        assert_eq!(sp.title, "Calcoli");
        assert_eq!(sp.layout, "due");
        assert_eq!(sp.fields.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["c3", "c1", "c2", "c4"]);
        assert_eq!(sp.fields[0].kind, "select");
        assert_eq!(sp.funcs[0].button, "Calcola media");
        assert!(!sp.funcs[1].show);
        assert!(apply_user(&mut sp.clone(), r#"{"bg":"rosso"}"#).is_err());
        assert!(apply_user(&mut sp.clone(), r#"{"funcs":[{"name":"area","params":[{"name":"base","kind":"checkbox"}]}]}"#).is_err());
        assert!(apply_user(&mut sp.clone(), r#"{"fields":[{"id":"c1","kind":"radio","options":["x"]}]}"#).is_err());
        // un campo dentro un ciclo resta «un valore per riga»
        let mut s2 = sp.clone();
        apply_user(&mut s2, r#"{"fields":[{"id":"c4","kind":"int"}]}"#).unwrap();
        assert!(s2.fields.iter().find(|f| f.id == "c4").unwrap().repeat);
    }

    #[test]
    fn functions_needing_main_values_and_unsupported_params_are_reported() {
        let src = "dati = list(range(3))\n\ndef totale():\n    return sum(dati)\n\ndef conta(d: dict[str, int]) -> int:\n    return len(d)\n\nprint(totale(), conta({\"a\": 1}))\n";
        let (sp, _, _) = analyze(src, "x").unwrap();
        assert!(!sp.funcs[0].show && !sp.funcs[1].show);
        assert!(sp.funcs[1].problem.is_some());
        assert_eq!(sp.problems.len(), 2, "{:?}", sp.problems);
    }
}
