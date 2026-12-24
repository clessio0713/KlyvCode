//! Test di equivalenza: ogni programma Python viene eseguito con Python e, convertito,
//! con il linguaggio di destinazione, con lo stesso input. L'output deve essere identico
//! (e anche l'esito: un programma che finisce con un errore deve finire con un errore).

use super::*;
use std::path::Path;

pub const PROGRAMS: &[(&str, &str, &str)] = &[
    (
        "None per gli oggetti: lista collegata (riferimenti vuoti, is None, return None)",
        "class Nodo:\n    def __init__(self, valore: int):\n        self.valore = valore\n        self.prossimo = None\n\nclass Lista:\n    def __init__(self):\n        self.testa = None\n        self.n = 0\n\n    def aggiungi(self, v: int):\n        nuovo = Nodo(v)\n        if self.testa is None:\n            self.testa = nuovo\n        else:\n            cur = self.testa\n            while cur.prossimo is not None:\n                cur = cur.prossimo\n            cur.prossimo = nuovo\n        self.n += 1\n\n    def cerca(self, v: int):\n        cur = self.testa\n        while cur is not None:\n            if cur.valore == v:\n                return cur\n            cur = cur.prossimo\n        return None\n\n    def somma(self) -> int:\n        t = 0\n        cur = self.testa\n        while cur is not None:\n            t += cur.valore\n            cur = cur.prossimo\n        return t\n\nl = Lista()\nfor x in [5, 3, 8]:\n    l.aggiungi(x)\nprint(l.n, l.somma())\ntrovato = l.cerca(3)\nif trovato is not None:\n    print(\"trovato\", trovato.valore)\nprint(l.cerca(42) is None, l.cerca(8) is not None)\nvuota = Lista()\nprint(vuota.testa is None, vuota.somma())\nprint(\"ora un errore\")\nprint(vuota.testa.valore)\n",
        "",
    ),
    (
        "conteggio di parole, albero di oggetti, ricerca con try in un ciclo",
        "def conta_parole(testo: str) -> dict[str, int]:\n    conteggi: dict[str, int] = {}\n    for p in testo.lower().split():\n        p = p.strip(\".,!\")\n        if p in conteggi:\n            conteggi[p] += 1\n        else:\n            conteggi[p] = 1\n    return conteggi\n\nclass Nodo:\n    def __init__(self, valore: int):\n        self.valore = valore\n        self.figli = [Nodo(0)] if valore < 0 else []\n\n    def aggiungi(self, n):\n        self.figli.append(n)\n\n    def somma(self) -> int:\n        t = self.valore\n        for f in self.figli:\n            t += f.somma()\n        return t\n\ndef cerca(v: list[int], x: int) -> int:\n    i = 0\n    while i < len(v):\n        try:\n            if v[i] == x:\n                return i\n        except IndexError:\n            return -2\n        i += 1\n    return -1\n\nc = conta_parole(\"Il gatto e il cane. Il gatto!\")\nfor k, n in c.items():\n    print(k, n)\nprint(sorted(c.keys()), max(c.values()))\nr = Nodo(1)\na = Nodo(2)\na.aggiungi(Nodo(5))\nr.aggiungi(a)\nr.aggiungi(Nodo(3))\nprint(r.somma(), len(r.figli), r.figli[0].figli[0].valore)\nprint(cerca([3, 1, 4], 4), cerca([3], 9))\ntotale = 0.0\nfor x in [1.5, 2.5]:\n    totale += x\nprint(totale, f\"{totale:8.3f}|\", round(totale / 3, 2))\nparole = [\"pera\", \"Mela\", \"kiwi\"]\nparole.sort()\nprint(parole, \"-\".join(reversed(parole)), [len(p) for p in parole if len(p) > 3])\n",
        "",
    ),
    (
        "try con return, break, continue e finally; metodo ridefinito chiamato dalla classe base",
        "class Forma:\n    def __init__(self, nome: str):\n        self.nome = nome\n\n    def area(self) -> float:\n        return 0.0\n\n    def descrivi(self) -> str:\n        return self.nome + \" con area \" + str(self.area())\n\nclass Quadrato(Forma):\n    def __init__(self, lato: float):\n        super().__init__(\"quadrato\")\n        self.lato = lato\n\n    def area(self) -> float:\n        return self.lato * self.lato\n\ndef primo_negativo(v: list[int]) -> int:\n    for i in range(len(v)):\n        try:\n            if v[i] < 0:\n                return i\n        finally:\n            print(\"controllato\", i)\n    return -1\n\ndef dividi(a: int, b: int) -> float:\n    try:\n        return a / b\n    except ZeroDivisionError:\n        print(\"diviso zero\")\n        raise\n\nforme = [Forma(\"punto\"), Quadrato(3.0)]\nfor f in forme:\n    print(f.descrivi())\nprint(primo_negativo([4, 7, -1, 5]))\nn = 0\nwhile True:\n    n += 1\n    try:\n        if n == 3:\n            break\n        if n == 1:\n            continue\n        print(\"giro\", n)\n    except ValueError:\n        pass\nprint(\"fine ciclo\", n)\ntry:\n    print(dividi(7, 2))\n    print(dividi(1, 0))\nexcept Exception as e:\n    print(\"preso:\", e)\n",
        "",
    ),
    (
        "variabili del programma lette e modificate dalle funzioni",
        "LIMITE = 3\nnomi = [\"a\", \"b\"]\n\ndef mostra():\n    for n in nomi:\n        print(n * LIMITE)\n\ndef aggiungi(x):\n    nomi.append(x)\n\naggiungi(\"c\")\nmostra()\nprint(len(nomi), nomi[-1])\n",
        "",
    ),
    (
        "variabili assegnate dentro try, if e cicli e usate fuori (indovina il numero)",
        "segreto = 6\ntentativi = 0\nwhile True:\n    risposta = input(\"Numero: \")\n    try:\n        numero = int(risposta)\n    except ValueError:\n        print(\"non valido\")\n        continue\n    tentativi += 1\n    if numero < segreto:\n        print(\"troppo piccolo\")\n    elif numero > segreto:\n        print(\"troppo grande\")\n    else:\n        print(\"indovinato in\", tentativi)\n        break\nprint(\"ultimo:\", numero)\ni = 0\nwhile i < 3:\n    if i == 0:\n        primo = \"a\"\n    else:\n        print(\"primo era\", primo)\n    i += 1\nk = 0\nwhile k < 2:\n    k += 1\n    if k == 1:\n        stato = \"pronto\"\n    else:\n        stato = stato + \"!\"\nprint(stato)\n",
        "x\n3\n9\n6\n",
    ),
    (
        "variabili, tipi e operatori",
        "a = 7\nb = 2\nprint(a + b, a - b, a * b, a / b, a // b, a % b, a ** b)\nprint(-7 // 2, -7 % 2, 7 % -2, 7.5 // 2)\nx = 3.0\nprint(x, x * 2, 1 / 4, 10 / 5, 1e20, 0.00001, 2.5e-7)\nprint(True, False, None, True and False, not True)\nprint(1 < 2 < 3, 3 > 2 > 2, 1 == 1.0)\nc = 10\nc += 5\nc -= 1\nc *= 2\nc //= 3\nprint(c)\n",
        "",
    ),
    (
        "stringhe e f-string",
        "s = \"Ciao Mondo\"\nprint(s.upper(), s.lower(), len(s), s[0], s[-1], s[1:4], s[:4], s[5:])\nprint(s.replace(\"o\", \"0\"), s.split(), \"a,b,,c\".split(\",\"), \"-\".join([\"x\", \"y\"]))\nprint(s.find(\"Mondo\"), s.startswith(\"Ci\"), s.endswith(\"x\"), \"  pad \".strip() + \"|\")\nn = 3\nv = 2.0 / 3\nprint(f\"n={n} v={v:.3f} {n * 2} {'ok'} {v} [{n:5}] [{n:<5}] [{n:05}] [{'ab':>4}]\")\nprint(\"ab\" * 3, str(12) + \"!\", \"x\" in s, \"o\" in s, s.count(\"o\"), \"42\".isdigit(), \"abc\".title())\nprint(repr(\"it's\"), f\"{s!r}\")\n",
        "",
    ),
    (
        "liste, dizionari, cicli e comprensioni",
        "l = [5, 3, 8, 1]\nl.append(7)\nl.insert(0, 9)\nprint(l, len(l), l[-2], sum(l), min(l), max(l), sorted(l), sorted(l, reverse=True))\nl.sort()\nprint(l, l.pop(), l.pop(0), l, 3 in l, 4 not in l, l.index(5))\nq = [x * x for x in range(6) if x % 2 == 0]\nprint(q, [c for c in \"abc\"], list(range(2, 10, 3)), list(range(5, 0, -2)))\nd = {\"uno\": 1, \"due\": 2}\nd[\"tre\"] = 3\nd[\"uno\"] += 10\nprint(d, len(d), \"due\" in d, d.get(\"zero\", 0), d.get(\"tre\"), list(d.keys()), list(d.values()))\nfor k, v in d.items():\n    print(k, v)\nfor i, x in enumerate([\"a\", \"b\"]):\n    print(i, x)\ntot = 0\nfor i in range(10):\n    if i == 7:\n        break\n    if i % 2:\n        continue\n    tot += i\nprint(tot, i)\nm = [[1, 2], [3, 4]]\nprint(m, m[1][0], [[0] * 2] * 2, m == [[1, 2], [3, 4]])\nw = 0\nwhile w < 3:\n    w += 1\nprint(w)\na, b = 1, 2\na, b = b, a\nprint(a, b)\n",
        "",
    ),
    (
        "funzioni e ricorsione",
        "def fatt(n):\n    \"\"\"Fattoriale.\"\"\"\n    if n <= 1:\n        return 1\n    return n * fatt(n - 1)\n\ndef saluta(nome, saluto=\"Ciao\"):\n    return saluto + \", \" + nome\n\ndef media(v: list[float]) -> float:\n    return sum(v) / len(v)\n\ncont = 0\ndef conta():\n    global cont\n    cont += 1\n\nprint(fatt(10), saluta(\"Ada\"), saluta(\"Bob\", saluto=\"Salve\"), media([1.0, 2.0, 4.0]))\nconta()\nconta()\nprint(cont)\nprint(round(2.5), round(3.5), round(2.675, 2), abs(-3), abs(-2.5), max(3, 9, 4), min(2.5, 1.5))\n",
        "",
    ),
    (
        "classi ed ereditarietà",
        "class Animale:\n    def __init__(self, nome):\n        self.nome = nome\n        self.versi = []\n\n    def parla(self):\n        return self.nome + \" fa un verso\"\n\n    def __str__(self):\n        return \"Animale(\" + self.nome + \")\"\n\nclass Cane(Animale):\n    def __init__(self, nome, razza):\n        super().__init__(nome)\n        self.razza = razza\n\n    def parla(self):\n        self.versi.append(\"bau\")\n        return self.nome + \" abbaia\"\n\nc = Cane(\"Rex\", \"pastore\")\na = Animale(\"Gatto\")\nprint(c.parla(), a.parla(), c.razza, c.versi, len(c.versi))\nprint(a)\nprint(str(c))\nzoo = [a, c]\nfor x in zoo:\n    print(x.parla())\n",
        "",
    ),
    (
        "eccezioni",
        "class SaldoErrore(Exception):\n    pass\n\ndef preleva(saldo, x):\n    if x > saldo:\n        raise SaldoErrore(\"saldo insufficiente\")\n    return saldo - x\n\ntry:\n    print(preleva(100, 30))\n    print(preleva(10, 30))\nexcept SaldoErrore as e:\n    print(\"errore:\", e)\nfinally:\n    print(\"fine\")\nfor s in [\"12\", \"x\", \" 7 \"]:\n    try:\n        print(int(s) * 2)\n    except ValueError:\n        print(\"non è un numero:\", s)\ntry:\n    print(1 / 0)\nexcept ZeroDivisionError as e:\n    print(\"divisione:\", e)\ntry:\n    [1, 2][5]\nexcept IndexError:\n    print(\"indice\")\ntry:\n    {\"a\": 1}[\"b\"]\nexcept KeyError as e:\n    print(\"chiave\", e)\ntry:\n    raise ValueError(\"brutto\")\nexcept Exception as e:\n    print(\"generica:\", e)\n",
        "",
    ),
    (
        "input e output",
        "nome = input(\"Come ti chiami? \")\neta = int(input())\naltezza = float(input(\"Altezza: \"))\nprint(\"Ciao\", nome + \"!\", \"tra 10 anni avrai\", eta + 10, \"anni\")\nprint(f\"{altezza:.2f} m\", altezza * 2)\nprint(\"a\", \"b\", sep=\"-\", end=\"|\\n\")\nnumeri = [int(x) for x in input().split()]\nprint(sum(numeri), numeri)\n",
        "Ada\n36\n1.7\n3 4 5\n",
    ),
    (
        "librerie math e programma completo",
        "import math\nfrom math import sqrt\n\ndef primo(n):\n    if n < 2:\n        return False\n    for d in range(2, math.isqrt(n) + 1):\n        if n % d == 0:\n            return False\n    return True\n\ndef main():\n    primi = [n for n in range(30) if primo(n)]\n    print(\"primi:\", primi)\n    print(math.sqrt(16), sqrt(2), math.floor(-2.5), math.ceil(2.1), math.pi, math.gcd(12, 18))\n    voti = {}\n    for nome, voto in [[\"ada\", \"8\"], [\"bob\", \"6\"], [\"ada\", \"10\"]]:\n        voti[nome] = voti.get(nome, 0) + int(voto)\n    print(voti)\n\nif __name__ == \"__main__\":\n    main()\n",
        "",
    ),
    (
        "algoritmi: ordinamento e ricerca binaria",
        "def bubble(v):\n    n = len(v)\n    for i in range(n):\n        for j in range(n - 1 - i):\n            if v[j] > v[j + 1]:\n                v[j], v[j + 1] = v[j + 1], v[j]\n    return v\n\ndef cerca(v, x):\n    lo, hi = 0, len(v) - 1\n    while lo <= hi:\n        mid = (lo + hi) // 2\n        if v[mid] == x:\n            return mid\n        if v[mid] < x:\n            lo = mid + 1\n        else:\n            hi = mid - 1\n    return -1\n\ndef fib(n):\n    a, b = 0, 1\n    for _ in range(n):\n        a, b = b, a + b\n    return a\n\nnumeri = bubble([9, -2, 7, 0, 5, 3])\nprint(numeri, cerca(numeri, 7), cerca(numeri, 4))\nprint([fib(i) for i in range(12)], fib(70))\n",
        "",
    ),
    (
        "conteggio delle parole da input",
        "testo = input().lower()\nconta = {}\nfor p in testo.split():\n    p = p.strip(\".,!?\")\n    if p == \"\":\n        continue\n    conta[p] = conta.get(p, 0) + 1\nparole = sorted(conta.keys())\nfor p in parole:\n    print(p.ljust(8) + str(conta[p]))\nmassimo = max(conta.values())\nprint(\"più frequente:\", [p for p in parole if conta[p] == massimo])\n",
        "Il gatto e il cane, il topo. E poi?\n",
    ),
    (
        "oggetti in una lista e eccezione in un metodo",
        "class Conto:\n    def __init__(self, titolare: str, saldo: float = 0.0):\n        self.titolare = titolare\n        self.saldo = saldo\n        self.movimenti = []\n\n    def versa(self, x: float):\n        if x <= 0:\n            raise ValueError(\"importo non valido\")\n        self.saldo += x\n        self.movimenti.append(x)\n\n    def __str__(self):\n        return f\"{self.titolare}: {self.saldo:.2f} euro ({len(self.movimenti)} movimenti)\"\n\nconti = [Conto(\"Ada\"), Conto(\"Bob\", 10.0)]\nfor c in conti:\n    c.versa(25.5)\ntry:\n    conti[1].versa(-3)\nexcept ValueError as e:\n    print(\"rifiutato:\", e)\nfor c in conti:\n    print(c)\ntotale = 0.0\nfor c in conti:\n    totale += c.saldo\nprint(\"totale\", totale, round(totale / len(conti), 1))\n",
        "",
    ),
    (
        "errore non gestito: esce con un errore come Python",
        "print(\"prima\")\nx = int(\"abc\")\nprint(\"mai\")\n",
        "",
    ),
];

pub fn run(cmd: &str, args: &[&str], dir: &Path, input: &str) -> (String, bool) {
    let o = klyvcode_run::run(cmd, args, &crate::runner::cfg(dir, 30, Some(input))).expect("avvio");
    (o.stdout.replace("\r\n", "\n"), o.exit_code == Some(0))
}

#[test]
fn python_to_javascript_programs_behave_the_same() {
    let (Some(py), Some(node)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("node"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_js_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "js", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join(format!("p{i}.py"));
        let jf = dir.join(format!("p{i}.js"));
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&jf, &c.code).unwrap();
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (jo, jok) = run(node.to_str().unwrap(), &[jf.to_str().unwrap()], &dir, input);
        if po != jo || pok != jok {
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- JavaScript ({jok})\n{jo}\n--- codice\n{}",
                c.code
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn python_to_java_programs_behave_the_same() {
    if super::verify::javac_major().is_none_or(|v| v < 11) {
        eprintln!("JDK 11 o più recente assente: test saltato");
        return;
    }
    let (Some(py), Some(javac), Some(java)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("javac"),
        klyvcode_run::find_working("java"),
    ) else {
        return;
    };
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let dir = std::env::temp_dir().join(format!("lc_conv_java_{}_{i}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = convert(src, "py", "java", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join("p.py");
        let jf = dir.join("Main.java");
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&jf, &c.code).unwrap();
        let o = klyvcode_run::run(
            javac.to_str().unwrap(),
            &["-encoding", "UTF-8", "Main.java"],
            &crate::runner::cfg(&dir, 120, None),
        )
        .unwrap();
        if o.exit_code != Some(0) {
            failures.push(format!(
                "{name}: javac:\n{}\n{}\n--- codice\n{}",
                o.stdout,
                o.stderr,
                numbered(&c.code)
            ));
            continue;
        }
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (jo, jok) = run(
            java.to_str().unwrap(),
            &["-cp", dir.to_str().unwrap(), "Main"],
            &dir,
            input,
        );
        if po != jo || pok != jok {
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- Java ({jok})\n{jo}\n--- codice\n{}",
                numbered(&c.code)
            ));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

fn numbered(s: &str) -> String {
    s.lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with("        "))
        .map(|(i, l)| format!("{:4} {l}", i + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn unsupported_programs_are_refused_with_the_line() {
    for (src, line, why) in [
        ("import numpy\nprint(1)\n", 1, "numpy"),
        ("x = 1\nwith open('a') as f:\n    pass\n", 2, "with"),
        ("print(eval('1+1'))\n", 1, "eval"),
        ("x = {1: 2}\ny = x.setdefault(1, 3)\n", 2, "setdefault"),
    ] {
        let c = convert(src, "py", "js", &Options::default());
        assert!(c.code.is_empty(), "{src}");
        let d = c.diags.iter().find(|d| d.error).expect("errore");
        assert_eq!(d.line, line, "{src}: {d:?}");
        assert!(d.msg.contains(why), "{src}: {}", d.msg);
    }
    // Java ha i tipi fissi: liste con valori di tipi diversi e min() tra int e float no
    for (src, why) in [
        ("v = [[\"a\", 1], [\"b\", 2]]\nprint(v)\n", "tipi diversi"),
        ("print(min(2.5, 1))\n", "min()"),
    ] {
        let c = convert(src, "py", "java", &Options::default());
        assert!(c.code.is_empty(), "{src}");
        assert!(
            c.diags.iter().any(|d| d.error && d.msg.contains(why)),
            "{src}: {:?}",
            c.diags
        );
    }
    // un linguaggio non supportato come destinazione
    let c = convert("print(1)\n", "py", "cobol", &Options::default());
    assert!(c.code.is_empty() && c.errors() == 1);
}

#[test]
#[ignore]
fn show_js() {
    let i: usize = std::env::var("N")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    let c = convert(PROGRAMS[i].1, "py", "js", &Options::default());
    let body = c
        .code
        .split("// ---- fine delle funzioni di supporto ----")
        .last()
        .unwrap();
    println!("{body}\nDIAG {:?}\nCHANGES {:?}", c.diags, c.changes);
}

#[test]
#[ignore]
fn show_file() {
    let src = std::fs::read_to_string(std::env::var("F").unwrap()).unwrap();
    let to = std::env::var("TO").unwrap_or("java".into());
    let c = convert(&src, "py", &to, &Options::default());
    let body = if std::env::var("FULL").is_ok() {
        c.code.as_str()
    } else {
        c.code.split("// ---- funzioni di supporto").next().unwrap()
    };
    println!("{body}\nDIAG {:?}\nCHANGES {:?}", c.diags, c.changes);
}

fn params(kv: &[(&str, &str)]) -> crate::actions::Params {
    kv.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn api_lists_targets_from_the_catalog_and_converts_verifies_and_compares() {
    let t = crate::json::parse(
        &api_targets(&params(&[("path", "/x/conti banca.py")]))
            .unwrap()
            .text,
    )
    .unwrap();
    assert_eq!(t.get("lang").unwrap().as_str(), Some("Python"));
    let names: Vec<&str> = t
        .get("targets")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.get("name").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(names, ["JavaScript", "TypeScript", "HTML", "PHP", "Java", "Go", "Rust", "C", "C#", "Visual Basic"]);
    let file = |i: usize| {
        t.get("targets")
            .unwrap()
            .idx(i)
            .unwrap()
            .get("file")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(file(1), "conti banca.ts");
    assert_eq!(file(2), "conti banca.html");
    assert_eq!(file(3), "conti banca.php");
    // Java: la classe deve avere lo stesso nome del file
    assert_eq!(
        t.get("targets")
            .unwrap()
            .idx(4)
            .unwrap()
            .get("file")
            .unwrap()
            .as_str(),
        Some("ContiBanca.java")
    );
    let none =
        crate::json::parse(&api_targets(&params(&[("path", "a.cob")])).unwrap().text).unwrap();
    assert!(none.get("targets").unwrap().as_array().unwrap().is_empty());
    if klyvcode_run::find_working("python3").is_none() {
        return;
    }
    let src = "n = int(input())\nprint(n * 2, n / 4)\n";
    for to in ["js", "java"] {
        let tool = if to == "js" { "node" } else { "javac" };
        if klyvcode_run::find_working(tool).is_none()
            || (to == "java" && super::verify::javac_major().is_none_or(|v| v < 11))
        {
            continue;
        }
        let r = api_run(&params(&[
            ("path", "/x/doppio.py"),
            ("text", src),
            ("to", to),
            ("compare", "1"),
            ("input", "5\n"),
            ("doc_changes", "1"),
        ]))
        .unwrap()
        .text;
        let j = crate::json::parse(&r).unwrap();
        assert_eq!(j.get("status").unwrap().as_str(), Some("ok"), "{r}");
        let c = j.get("compile").unwrap();
        assert_eq!(c.get("done").unwrap().as_bool(), Some(true));
        assert_eq!(c.get("ok").unwrap().as_bool(), Some(true), "{r}");
        let cmp = j.get("compare").unwrap();
        assert_eq!(cmp.get("same").unwrap().as_bool(), Some(true), "{r}");
        assert_eq!(cmp.get("new").unwrap().as_str(), Some("10 1.25\n"));
        assert!(j
            .get("code")
            .unwrap()
            .as_str()
            .unwrap()
            .contains("Convertito da KlyvCode da «doppio.py»"));
    }
    // programma non convertibile: stato «non completata» e nessun codice
    let r = crate::json::parse(
        &api_run(&params(&[
            ("path", "/x/a.py"),
            ("text", "import numpy\n"),
            ("to", "js"),
        ]))
        .unwrap()
        .text,
    )
    .unwrap();
    assert_eq!(r.get("status").unwrap().as_str(), Some("fail"));
    assert_eq!(r.get("code").unwrap().as_str(), Some(""));
    assert!(api_run(&params(&[
        ("path", "/x/a.py"),
        ("text", "  \n"),
        ("to", "js")
    ]))
    .is_err());
}

#[test]
fn python_to_typescript_programs_compile_and_behave_the_same() {
    let (Some(py), Some(tsc), Some(node)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("tsc"),
        klyvcode_run::find_working("node"),
    ) else {
        return;
    };
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let dir = std::env::temp_dir().join(format!("lc_conv_ts_{}_{i}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = convert(src, "py", "ts", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        std::fs::write(dir.join("p.py"), src).unwrap();
        std::fs::write(dir.join("p.ts"), &c.code).unwrap();
        let args = super::verify::TSC_ARGS;
        let mut a: Vec<&str> = args.to_vec();
        a.push("p.ts");
        let o = klyvcode_run::run(
            tsc.to_str().unwrap(),
            &a,
            &crate::runner::cfg(&dir, 120, None),
        )
        .unwrap();
        if o.exit_code != Some(0) {
            failures.push(format!(
                "{name}: tsc:\n{}{}\n--- codice\n{}",
                o.stdout,
                o.stderr,
                numbered(&c.code)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }
        let (po, pok) = run(py.to_str().unwrap(), &["p.py"], &dir, input);
        let (jo, jok) = run(node.to_str().unwrap(), &["p.js"], &dir, input);
        if po != jo || pok != jok {
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- TypeScript ({jok})\n{jo}"
            ));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// esegue la pagina in Node.js con un documento finto: input() riceve le righe di `input`,
/// l'output è il testo scritto nel riquadro (senza le risposte e senza gli errori)
const PAGE_HARNESS: &str = r#"
const fs = require("fs"), vm = require("vm");
const page = fs.readFileSync(process.argv[2], "utf8");
const lines = fs.readFileSync(process.argv[3], "utf8").split("\n");
const code = page.slice(page.indexOf("<script>\n") + 9, page.lastIndexOf("</script>"));
const spans = [];
const out = { appendChild: (s) => spans.push(s) };
const ctx = {
  document: { getElementById: () => out, createElement: () => ({ className: "", textContent: "" }) },
  window: { prompt: () => (lines.length > 1 || lines[0] !== "" ? lines.shift() : null) },
};
vm.runInNewContext(code, ctx);
process.stdout.write(spans.filter((s) => !s.className).map((s) => s.textContent).join(""));
if (spans.some((s) => s.className === "err")) process.exitCode = 1;
"#;

#[test]
fn python_to_html_pages_behave_the_same() {
    let (Some(py), Some(node)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("node"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_html_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("h.js"), PAGE_HARNESS).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "html", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        assert!(c.code.starts_with("<!DOCTYPE html>"), "{name}");
        let chk = super::verify::compile(&c.code, "html", "p.html", &dir);
        if !chk.ok {
            failures.push(format!("{name}: sintassi: {}", chk.output));
            continue;
        }
        std::fs::write(dir.join(format!("p{i}.py")), src).unwrap();
        std::fs::write(dir.join(format!("p{i}.html")), &c.code).unwrap();
        std::fs::write(dir.join(format!("in{i}.txt")), input).unwrap();
        let (po, pok) = run(py.to_str().unwrap(), &[&format!("p{i}.py")], &dir, input);
        let (jo, jok) = run(
            node.to_str().unwrap(),
            &["h.js", &format!("p{i}.html"), &format!("in{i}.txt")],
            &dir,
            "",
        );
        if po != jo || pok != jok {
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- pagina ({jok})\n{jo}"
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn python_to_php_programs_behave_the_same() {
    let (Some(py), Some(php)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("php"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_php_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "php", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let chk = super::verify::compile(&c.code, "php", &format!("p{i}.php"), &dir);
        if !chk.ok {
            failures.push(format!(
                "{name}: php -l: {}\n{}",
                chk.output,
                numbered(&c.code)
            ));
            continue;
        }
        std::fs::write(dir.join(format!("p{i}.py")), src).unwrap();
        let (po, pok) = run(py.to_str().unwrap(), &[&format!("p{i}.py")], &dir, input);
        let (jo, jok) = run(php.to_str().unwrap(), &[&format!("p{i}.php")], &dir, input);
        if po != jo || pok != jok {
            let body = c.code.split("namespace Programma {").nth(1).unwrap_or("");
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- PHP ({jok})\n{jo}\n--- programma\n{}",
                numbered(body)
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn python_to_go_programs_behave_the_same() {
    let (Some(py), Some(go)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("go"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_go_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "go", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join(format!("p{i}.py"));
        let gf = dir.join(format!("p{i}.go"));
        let bin = dir.join(format!("p{i}.bin"));
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&gf, &c.code).unwrap();
        let b = klyvcode_run::run(
            go.to_str().unwrap(),
            &["build", "-o", bin.to_str().unwrap(), gf.to_str().unwrap()],
            &crate::runner::cfg(&dir, 120, None),
        )
        .expect("go build");
        if b.exit_code != Some(0) {
            failures.push(format!("{name}: non compila:\n{}{}\n--- codice\n{}", b.stdout, b.stderr, c.code.split("// ---- supporto aggiunto da KlyvCode").next().unwrap_or("")));
            continue;
        }
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (go_out, gok) = run(bin.to_str().unwrap(), &[], &dir, input);
        if po != go_out || pok != gok {
            failures.push(format!(
                "{name}:\n--- Python ({pok})\n{po}\n--- Go ({gok})\n{go_out}\n--- codice\n{}",
                c.code.split("// ---- supporto aggiunto da KlyvCode").next().unwrap_or("")
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{} programmi diversi:\n\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn python_to_rust_programs_behave_the_same() {
    let (Some(py), Some(rustc)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("rustc"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_rs_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "rs", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join(format!("p{i}.py"));
        let rf = dir.join(format!("p{i}.rs"));
        let bin = dir.join(format!("p{i}.bin"));
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&rf, &c.code).unwrap();
        let b = klyvcode_run::run(
            rustc.to_str().unwrap(),
            &["--edition", "2021", "-o", bin.to_str().unwrap(), rf.to_str().unwrap()],
            &crate::runner::cfg(&dir, 180, None),
        )
        .expect("rustc");
        let body = c.code.split("// ---- supporto aggiunto da KlyvCode").next().unwrap_or("").to_string();
        if b.exit_code != Some(0) {
            failures.push(format!("{name}: non compila:\n{}{}\n--- codice\n{}", b.stdout, b.stderr, numbered(&body)));
            continue;
        }
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (ro, rok) = run(bin.to_str().unwrap(), &[], &dir, input);
        if po != ro || pok != rok {
            failures.push(format!("{name}:\n--- Python ({pok})\n{po}\n--- Rust ({rok})\n{ro}\n--- codice\n{}", numbered(&body)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{} programmi diversi:\n\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn python_to_c_programs_behave_the_same() {
    let (Some(py), Some(gcc)) = (
        klyvcode_run::find_working("python3"),
        klyvcode_run::find_working("gcc"),
    ) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_c_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", "c", &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join(format!("p{i}.py"));
        let rf = dir.join(format!("p{i}.c"));
        let bin = dir.join(format!("p{i}.bin"));
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&rf, &c.code).unwrap();
        let b = klyvcode_run::run(
            gcc.to_str().unwrap(),
            &["-std=gnu11", "-o", bin.to_str().unwrap(), rf.to_str().unwrap(), "-lm"],
            &crate::runner::cfg(&dir, 180, None),
        )
        .expect("gcc");
        let body = c.code.split("// ---- fine delle dichiarazioni del supporto").nth(1).unwrap_or("").split("// ---- supporto aggiunto da KlyvCode (continua)").next().unwrap_or("").to_string();
        if b.exit_code != Some(0) {
            failures.push(format!("{name}: non compila:\n{}{}\n--- codice\n{}", b.stdout, b.stderr, numbered(&body)));
            continue;
        }
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (ro, rok) = run(bin.to_str().unwrap(), &[], &dir, input);
        if po != ro || pok != rok {
            failures.push(format!("{name}:\n--- Python ({pok})\n{po}\n--- C ({rok})\n{ro}\n--- codice\n{}", numbered(&body)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{} programmi diversi:\n\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn python_to_csharp_programs_behave_the_same() {
    // la conversione si prova sempre; compilare ed eseguire serve .NET 10 (dotnet run su un file .cs)
    for (name, src, _) in PROGRAMS {
        let c = convert(src, "py", "cs", &Options::default());
        assert_eq!(c.errors(), 0, "{name}: non convertito: {:?}", c.diags);
        if let Ok(d) = std::env::var("LC_SHOW_CS") {
            let i = PROGRAMS.iter().position(|p| p.0 == *name).unwrap_or(0);
            std::fs::write(format!("{d}/p{i}.cs"), &c.code).ok();
        }
    }
    let (Some(py), Some(dotnet)) = (klyvcode_run::find_working("python3").or_else(|| klyvcode_run::find_working("python")), klyvcode_run::find_working("dotnet")) else {
        return;
    };
    dotnet_programs(&py, &dotnet, "cs", "C#", crate::runner::csproj_for);
}

/// Prova i programmi convertiti in un linguaggio .NET (progetto minimo come quello di Esegui).
fn dotnet_programs(py: &std::path::Path, dotnet: &std::path::Path, ext: &str, label: &str, proj: fn(&str, u32) -> String) {
    let ver = klyvcode_run::run(dotnet.to_str().unwrap(), &["--version"], &crate::runner::cfg(&std::env::temp_dir(), 60, None)).map(|o| o.stdout).unwrap_or_default();
    let Some(major) = ver.trim().split('.').next().and_then(|m| m.parse::<u32>().ok()) else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("lc_conv_{ext}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (i, (name, src, input)) in PROGRAMS.iter().enumerate() {
        let c = convert(src, "py", ext, &Options::default());
        if c.errors() > 0 {
            failures.push(format!("{name}: non convertito: {:?}", c.diags));
            continue;
        }
        let pf = dir.join(format!("p{i}.py"));
        let sub = dir.join(format!("p{i}"));
        std::fs::create_dir_all(&sub).unwrap();
        let cf = sub.join(format!("programma.{ext}"));
        std::fs::write(&pf, src).unwrap();
        std::fs::write(&cf, &c.code).unwrap();
        let pj = sub.join(format!("programma.{ext}proj"));
        std::fs::write(&pj, proj(cf.to_str().unwrap(), major)).unwrap();
        let b = klyvcode_run::run(dotnet.to_str().unwrap(), &["build", pj.to_str().unwrap(), "-o", sub.join("bin").to_str().unwrap(), "-v", "q"], &crate::runner::cfg(&sub, 300, None)).expect("dotnet build");
        let body = c.code.split("supporto aggiunto da KlyvCode").next().unwrap_or("").to_string();
        if b.exit_code != Some(0) {
            failures.push(format!("{name}: non compila:\n{}{}\n--- codice\n{}", b.stdout, b.stderr, numbered(&body)));
            continue;
        }
        let dll = sub.join("bin").join("programma.dll");
        let (po, pok) = run(py.to_str().unwrap(), &[pf.to_str().unwrap()], &dir, input);
        let (co, cok) = run(dotnet.to_str().unwrap(), &[dll.to_str().unwrap()], &sub, input);
        if po != co || pok != cok {
            failures.push(format!("{name}:\n--- Python ({pok})\n{po}\n--- {label} ({cok})\n{co}\n--- codice\n{}", numbered(&body)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{} programmi diversi:\n\n{}", failures.len(), failures.join("\n\n"));
}

#[test]
fn python_to_visual_basic_programs_behave_the_same() {
    // la conversione si prova sempre; compilare ed eseguire serve l'SDK .NET
    for (name, src, _) in PROGRAMS {
        let c = convert(src, "py", "vb", &Options::default());
        assert_eq!(c.errors(), 0, "{name}: non convertito: {:?}", c.diags);
        if let Ok(d) = std::env::var("LC_SHOW_VB") {
            let i = PROGRAMS.iter().position(|p| p.0 == *name).unwrap_or(0);
            std::fs::write(format!("{d}/p{i}.vb"), &c.code).ok();
        }
    }
    let (Some(py), Some(dotnet)) = (klyvcode_run::find_working("python3").or_else(|| klyvcode_run::find_working("python")), klyvcode_run::find_working("dotnet")) else {
        return;
    };
    dotnet_programs(&py, &dotnet, "vb", "Visual Basic", crate::runner::vbproj_for);
}
