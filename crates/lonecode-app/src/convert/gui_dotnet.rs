//! Interfaccia grafica Windows Forms (inclusa in .NET) per il programma convertito in C# o
//! in Visual Basic.
//!
//! Un solo file `<Nome>Gui.cs` / `<Nome>Gui.vb` (Esegui crea da solo il progetto Windows):
//! il programma convertito (classe/modulo `Programma`, eseguito tutto da «Esegui il
//! programma»), la sua libreria (`Libreria`: solo funzioni e variabili semplici, per i
//! pulsanti), la finestra (`Finestra`) con etichette, caselle di testo, caselle di
//! spunta, elenchi, date e pulsanti costruiti dalla descrizione dell'interfaccia, e il
//! supporto. input() prende il valore dai campi, print scrive nel riquadro dei risultati,
//! sys.exit ferma il calcolo senza chiudere la finestra.

use super::gui::Spec;
use super::infer::Info;
use super::ir::*;
use super::Options;

/// testo C# tra virgolette
fn cs(s: &str) -> String {
    super::gen_cs::cs_str(s)
}
/// testo Visual Basic tra virgolette
fn vb(s: &str) -> String {
    super::gen_vb::vb_str(s)
}

/// tipo degli elementi per la conversione dei testi: int, float, bool, str
fn elem_of(t: &Ty) -> &'static str {
    match t {
        Ty::Int => "int",
        Ty::Float => "float",
        Ty::Bool => "bool",
        Ty::List(e) => elem_of(e),
        _ => "str",
    }
}

/// codice convertito senza intestazione né supporto, con Main rinominato
fn converted(m: &Module, info: &Info, to: &str, class: &str) -> Result<String, String> {
    let opt = Options {
        adapt_names: false,
        keep_comments: true,
        main_class: class.to_string(),
        ..Options::default()
    };
    let (code, diags, _) = if to == "cs" {
        super::gen_cs::Gen::new(info, &opt).module(m)
    } else {
        super::gen_vb::Gen::new(info, &opt).module(m)
    };
    if let Some(d) = diags.iter().find(|d| d.error) {
        let lang = if to == "cs" { "C#" } else { "Visual Basic" };
        return Err(format!("il programma non si converte in {lang} (riga {}): {}", d.line, d.msg));
    }
    let cut = if to == "cs" { "// ---- supporto aggiunto da KlyvCode" } else { "' ---- supporto aggiunto da KlyvCode" };
    let body = code.split(cut).next().unwrap_or("");
    let mut out = Vec::new();
    for l in body.lines() {
        let t = l.trim_start();
        if t.starts_with("using ") || t.starts_with("#nullable") || t.starts_with("Option ") || t.starts_with("Imports ") {
            continue;
        }
        if t == "public static void Main()" {
            out.push(l.replace("Main()", "Avvia()"));
        } else if t == "Sub Main()" {
            out.push(l.replace("Sub Main()", "Sub Avvia()"));
        } else {
            out.push(l.to_string());
        }
    }
    while out.first().is_some_and(|l| l.trim().is_empty()) {
        out.remove(0);
    }
    Ok(out.join("\n"))
}

fn runtime(to: &str) -> &'static str {
    if to == "cs" {
        super::gen_cs::RUNTIME
    } else {
        super::gen_vb::RUNTIME
    }
}

/// Il file dell'interfaccia (C# se `to` è "cs", Visual Basic se è "vb").
pub fn file(sp: &Spec, m: &Module, info: &Info, name: &str, to: &str) -> Result<String, String> {
    let prog = converted(m, info, to, "Programma")?;
    let lib = converted(&super::gui::library(m), info, to, "Libreria")?;
    let funcs: Vec<&super::gui::FuncUi> = sp.funcs.iter().filter(|f| f.show && f.problem.is_none()).collect();
    let run_label = if sp.has_program && sp.run_show { Some(sp.run_label.clone()) } else { None };
    let mut o = String::new();
    if to == "cs" {
        o.push_str(&format!("// Interfaccia grafica (Windows Forms) di {name}, creata da KlyvCode.\n// Esegui crea il progetto Windows; oppure: dotnet new winforms, poi copia questo file.\n"));
        for u in ["System", "System.Collections.Generic", "System.Drawing", "System.IO", "System.Linq", "System.Windows.Forms"] {
            o.push_str(&format!("using {u};\n"));
        }
        o.push_str("\n#nullable disable\n");
        o.push_str(&prog);
        o.push_str("\n\n");
        o.push_str(&lib);
        o.push_str("\n\n/// La finestra: i controlli vengono dalla descrizione dell'interfaccia.\npublic partial class Finestra : Form\n{\n");
        o.push_str(&format!("    const string TITOLO = {};\n", cs(&sp.title)));
        o.push_str(&format!("    const int LARGHEZZA = {}, ALTEZZA = {};\n", sp.width, sp.height));
        o.push_str(&format!("    const string SFONDO = {}, TESTO = {}, ACCENTO = {};\n", cs(&sp.bg), cs(&sp.fg), cs(&sp.accent)));
        o.push_str(&format!("    static readonly bool DUE_COLONNE = {};\n", sp.layout == "due"));
        o.push_str(&format!("    const string ESEGUI = {};\n", run_label.as_deref().map(cs).unwrap_or_else(|| "null".into())));
        o.push_str(&format!("    const string USCITA = {};\n\n", cs(&sp.out_label)));
        o.push_str("    static readonly Campo[] CAMPI =\n    {\n");
        for f in &sp.fields {
            let opts: Vec<String> = f.options.iter().map(|x| cs(x)).collect();
            o.push_str(&format!(
                "        new Campo({}, {}, {}, new string[] {{ {} }}, {}, {}),\n",
                cs(&f.id),
                cs(&f.label),
                cs(&f.kind),
                opts.join(", "),
                f.prompt.as_deref().map(cs).unwrap_or_else(|| "null".into()),
                f.repeat
            ));
        }
        o.push_str("    };\n\n    static readonly Funzione[] FUNZIONI =\n    {\n");
        for f in &funcs {
            let ps: Vec<String> = f
                .params
                .iter()
                .map(|p| {
                    let opts: Vec<String> = p.options.iter().map(|x| cs(x)).collect();
                    format!("new Parametro({}, {}, {}, new string[] {{ {} }}, {}, {})", cs(&p.name), cs(&p.label), cs(&p.kind), opts.join(", "), cs(elem_of(&p.ty)), cs(&p.default))
                })
                .collect();
            o.push_str(&format!(
                "        new Funzione({}, {}, {}, {}, {}, new Parametro[] {{ {} }}),\n",
                cs(&f.name),
                cs(&f.label),
                cs(&f.button),
                cs(&f.doc),
                f.ret != Ty::None,
                ps.join(", ")
            ));
        }
        o.push_str("    };\n\n    /// chiama la funzione vera del programma con i valori già convertiti\n    static object Invoca(string nome, object[] a)\n    {\n        switch (nome)\n        {\n");
        for f in &funcs {
            let dopt = Options::default();
            let mut gen = super::gen_cs::Gen::new(info, &dopt);
            let args: Vec<String> = f
                .params
                .iter()
                .enumerate()
                .map(|(i, p)| match &p.ty {
                    Ty::List(e) => format!("((List<object>)a[{i}]).Cast<{}>().ToList()", gen.cty(e, 0, "")),
                    t => format!("({})a[{i}]", gen.cty(t, 0, "")),
                })
                .collect();
            let call = format!("Libreria.{}({})", gen.id(&f.name), args.join(", "));
            if f.ret == Ty::None {
                o.push_str(&format!("            case {}: {call}; return null;\n", cs(&f.name)));
            } else {
                o.push_str(&format!("            case {}: return {call};\n", cs(&f.name)));
            }
        }
        o.push_str("        }\n        return null;\n    }\n");
        o.push_str(CS_WINDOW);
        o.push_str("\n#nullable enable\n");
        o.push_str(runtime("cs"));
    } else {
        o.push_str("Option Strict Off\nOption Explicit On\nOption Infer On\n");
        o.push_str(&format!("' Interfaccia grafica (Windows Forms) di {name}, creata da KlyvCode.\n' Esegui crea il progetto Windows; oppure: dotnet new winforms -lang VB, poi copia questo file.\n"));
        for u in ["System", "System.Collections.Generic", "System.Drawing", "System.IO", "System.Linq", "System.Windows.Forms"] {
            o.push_str(&format!("Imports {u}\n"));
        }
        o.push('\n');
        o.push_str(&prog);
        o.push_str("\n\n");
        o.push_str(&lib);
        o.push_str("\n\n' La finestra: i controlli vengono dalla descrizione dell'interfaccia.\nPublic Class Finestra\n    Inherits Form\n\n");
        o.push_str(&format!("    Const TITOLO As String = {}\n", vb(&sp.title)));
        o.push_str(&format!("    Const LARGHEZZA As Integer = {}, ALTEZZA As Integer = {}\n", sp.width, sp.height));
        o.push_str(&format!("    Const SFONDO As String = {}, TESTO As String = {}, ACCENTO As String = {}\n", vb(&sp.bg), vb(&sp.fg), vb(&sp.accent)));
        o.push_str(&format!("    Const DUE_COLONNE As Boolean = {}\n", if sp.layout == "due" { "True" } else { "False" }));
        o.push_str(&format!("    Const ESEGUI As String = {}\n", run_label.as_deref().map(vb).unwrap_or_else(|| "Nothing".into())));
        o.push_str(&format!("    Const USCITA As String = {}\n\n", vb(&sp.out_label)));
        let fl: Vec<String> = sp
            .fields
            .iter()
            .map(|f| {
                let opts: Vec<String> = f.options.iter().map(|x| vb(x)).collect();
                format!(
                    "        New Campo({}, {}, {}, New String() {{{}}}, {}, {})",
                    vb(&f.id),
                    vb(&f.label),
                    vb(&f.kind),
                    opts.join(", "),
                    f.prompt.as_deref().map(vb).unwrap_or_else(|| "Nothing".into()),
                    if f.repeat { "True" } else { "False" }
                )
            })
            .collect();
        o.push_str(&format!("    Shared ReadOnly CAMPI As Campo() = {}\n\n", vb_list(&fl)));
        let fs: Vec<String> = funcs
            .iter()
            .map(|f| {
                let ps: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| {
                        let opts: Vec<String> = p.options.iter().map(|x| vb(x)).collect();
                        format!("New Parametro({}, {}, {}, New String() {{{}}}, {}, {})", vb(&p.name), vb(&p.label), vb(&p.kind), opts.join(", "), vb(elem_of(&p.ty)), vb(&p.default))
                    })
                    .collect();
                format!(
                    "        New Funzione({}, {}, {}, {}, {}, New Parametro() {{{}}})",
                    vb(&f.name),
                    vb(&f.label),
                    vb(&f.button),
                    vb(&f.doc),
                    if f.ret != Ty::None { "True" } else { "False" },
                    ps.join(", ")
                )
            })
            .collect();
        o.push_str(&format!("    Shared ReadOnly FUNZIONI As Funzione() = {}\n\n    ' chiama la funzione vera del programma con i valori già convertiti\n    Shared Function Invoca(nome As String, a As Object()) As Object\n        Select Case nome\n", vb_list(&fs)));
        for f in &funcs {
            let dopt = Options::default();
            let mut gen = super::gen_vb::Gen::new(info, &dopt);
            let args: Vec<String> = f
                .params
                .iter()
                .enumerate()
                .map(|(i, p)| match &p.ty {
                    Ty::List(e) => format!("DirectCast(a({i}), List(Of Object)).Cast(Of {})().ToList()", gen.vty(e, 0, "")),
                    t => format!("CType(a({i}), {})", gen.vty(t, 0, "")),
                })
                .collect();
            let call = format!("Libreria.{}({})", gen.id(&f.name), args.join(", "));
            o.push_str(&format!("            Case {}\n", vb(&f.name)));
            if f.ret == Ty::None {
                o.push_str(&format!("                {call}\n                Return Nothing\n"));
            } else {
                o.push_str(&format!("                Return {call}\n"));
            }
        }
        o.push_str("        End Select\n        Return Nothing\n    End Function\n");
        o.push_str(VB_WINDOW);
        o.push_str("End Class\n\n");
        o.push_str(VB_TYPES);
        o.push('\n');
        o.push_str(runtime("vb"));
    }
    Ok(o)
}

/// La parte fissa della finestra in C#: costruisce i controlli dalle descrizioni.
const CS_WINDOW: &str = r##"
    readonly Dictionary<string, Func<object>> leggi = new();
    TextBox uscita;
    Label errore;
    bool libreriaPronta;

    [STAThread]
    public static void Main()
    {
        System.Globalization.CultureInfo.DefaultThreadCurrentCulture = System.Globalization.CultureInfo.InvariantCulture;
        System.Globalization.CultureInfo.CurrentCulture = System.Globalization.CultureInfo.InvariantCulture;
        Py.Gui = true;
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Finestra());
    }

    public Finestra()
    {
        Text = TITOLO;
        ClientSize = new Size(LARGHEZZA, ALTEZZA);
        BackColor = ColorTranslator.FromHtml(SFONDO);
        ForeColor = ColorTranslator.FromHtml(TESTO);
        Font = new Font("Segoe UI", 10f);
        StartPosition = FormStartPosition.CenterScreen;
        var radice = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = DUE_COLONNE ? 2 : 1, RowCount = DUE_COLONNE ? 1 : 2, Padding = new Padding(6) };
        if (DUE_COLONNE)
        {
            radice.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
            radice.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        }
        else
        {
            radice.RowStyles.Add(new RowStyle(SizeType.Percent, 60));
            radice.RowStyles.Add(new RowStyle(SizeType.Percent, 40));
        }
        var colonna = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoScroll = true };
        colonna.Resize += (s, e) => { foreach (Control c in colonna.Controls) c.Width = Math.Max(200, colonna.ClientSize.Width - 24); };
        if (CAMPI.Length > 0)
        {
            var (g, dentro) = Gruppo("Dati del programma");
            foreach (var c in CAMPI) Controllo(dentro, c.Id, c.Etichetta, c.Ripeti ? "lines" : c.Tipo, c.Opzioni, "");
            colonna.Controls.Add(g);
        }
        if (ESEGUI != null)
        {
            var b = Pulsante(ESEGUI);
            b.Click += (s, e) => EseguiProgramma();
            colonna.Controls.Add(b);
        }
        foreach (var f in FUNZIONI)
        {
            var (g, dentro) = Gruppo(f.Etichetta);
            if (f.Doc != "") dentro.Controls.Add(new Label { Text = f.Doc, AutoSize = true, MaximumSize = new Size(LARGHEZZA - 60, 0), ForeColor = Color.Gray });
            foreach (var p in f.Parametri) Controllo(dentro, f.Nome + "." + p.Nome, p.Etichetta, p.Tipo, p.Opzioni, p.Iniziale);
            var b = Pulsante(f.Pulsante);
            var r = new Label { AutoSize = true, MaximumSize = new Size(LARGHEZZA - 60, 0) };
            b.Click += (s, e) => Chiama(f, r);
            dentro.Controls.Add(b);
            dentro.Controls.Add(r);
            colonna.Controls.Add(g);
        }
        var destra = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 3 };
        destra.RowStyles.Add(new RowStyle(SizeType.AutoSize));
        destra.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        destra.RowStyles.Add(new RowStyle(SizeType.AutoSize));
        destra.Controls.Add(new Label { Text = USCITA, AutoSize = true, Font = new Font(Font, FontStyle.Bold) });
        uscita = new TextBox { Multiline = true, ReadOnly = true, ScrollBars = ScrollBars.Both, WordWrap = false, Dock = DockStyle.Fill, Font = new Font("Consolas", 10f), BackColor = Color.White };
        destra.Controls.Add(uscita);
        errore = new Label { AutoSize = true, ForeColor = Color.Firebrick, MaximumSize = new Size(LARGHEZZA - 40, 0) };
        destra.Controls.Add(errore);
        radice.Controls.Add(colonna);
        radice.Controls.Add(destra);
        Controls.Add(radice);
    }

    (GroupBox, FlowLayoutPanel) Gruppo(string titolo)
    {
        var g = new GroupBox { Text = titolo, AutoSize = true, AutoSizeMode = AutoSizeMode.GrowAndShrink, ForeColor = ColorTranslator.FromHtml(TESTO), Padding = new Padding(8) };
        var dentro = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoSize = true, Dock = DockStyle.Fill };
        g.Controls.Add(dentro);
        return (g, dentro);
    }

    Button Pulsante(string testo)
    {
        return new Button { Text = testo, AutoSize = true, BackColor = ColorTranslator.FromHtml(ACCENTO), ForeColor = Color.White, FlatStyle = FlatStyle.Flat, Padding = new Padding(6, 2, 6, 2), Margin = new Padding(3, 6, 3, 6) };
    }

    /// etichetta e controllo per un valore; leggi[chiave] dà il valore attuale
    void Controllo(FlowLayoutPanel p, string chiave, string etichetta, string tipo, string[] opzioni, string iniziale)
    {
        if (tipo == "checkbox")
        {
            var cb = new CheckBox { Text = etichetta, AutoSize = true, Checked = iniziale == "True" };
            p.Controls.Add(cb);
            leggi[chiave] = () => cb.Checked;
            return;
        }
        p.Controls.Add(new Label { Text = etichetta, AutoSize = true, Font = new Font(Font, FontStyle.Bold), Margin = new Padding(3, 6, 3, 0) });
        switch (tipo)
        {
            case "select":
            {
                var c = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Width = 260 };
                c.Items.AddRange(opzioni);
                if (opzioni.Length > 0) c.SelectedIndex = Math.Max(0, Array.IndexOf(opzioni, iniziale));
                p.Controls.Add(c);
                leggi[chiave] = () => c.SelectedItem?.ToString() ?? "";
                break;
            }
            case "radio":
            {
                var riga = new FlowLayoutPanel { AutoSize = true, WrapContents = true };
                var bottoni = new List<RadioButton>();
                foreach (var x in opzioni)
                {
                    var rb = new RadioButton { Text = x, AutoSize = true, Checked = bottoni.Count == 0 || x == iniziale };
                    bottoni.Add(rb);
                    riga.Controls.Add(rb);
                }
                p.Controls.Add(riga);
                leggi[chiave] = () => bottoni.FirstOrDefault(b => b.Checked)?.Text ?? "";
                break;
            }
            case "date":
            {
                var d = new DateTimePicker { Format = DateTimePickerFormat.Custom, CustomFormat = "yyyy-MM-dd", Width = 160 };
                p.Controls.Add(d);
                leggi[chiave] = () => d.Value.ToString("yyyy-MM-dd");
                break;
            }
            case "time":
            {
                var d = new DateTimePicker { Format = DateTimePickerFormat.Custom, CustomFormat = "HH:mm", ShowUpDown = true, Width = 100 };
                p.Controls.Add(d);
                leggi[chiave] = () => d.Value.ToString("HH:mm");
                break;
            }
            default:
            {
                bool molte = tipo == "textarea" || tipo == "lines" || tipo == "list";
                var t = new TextBox { Width = 300, Text = iniziale, Multiline = molte, Height = molte ? 80 : 26, ScrollBars = molte ? ScrollBars.Vertical : ScrollBars.None, AcceptsReturn = molte };
                p.Controls.Add(t);
                if (tipo == "list" || tipo == "lines") p.Controls.Add(new Label { Text = "(un valore per riga)", AutoSize = true, ForeColor = Color.Gray });
                leggi[chiave] = () => t.Text;
                break;
            }
        }
    }

    /// un campo non ha (più) il valore che il programma chiede
    class ValoreMancante : Exception { public ValoreMancante(string m) : base(m) { } }
    class ErroreCampo : Exception { public ErroreCampo(string m) : base(m) { } }

    /// input() del programma: il valore arriva dal campo con la stessa domanda
    Func<string, string> Ingressi()
    {
        var code = new Dictionary<string, Queue<string>>();
        foreach (var c in CAMPI)
        {
            var q = new Queue<string>();
            object v = leggi.TryGetValue(c.Id, out var g) ? g() : "";
            if (c.Ripeti)
            {
                var righe = Convert.ToString(v).Replace("\r\n", "\n").Split('\n').ToList();
                while (righe.Count > 0 && righe[^1] == "") righe.RemoveAt(righe.Count - 1);
                foreach (var r in righe) q.Enqueue(r);
            }
            else if (c.Tipo == "checkbox")
                q.Enqueue((bool)v ? (c.Opzioni.Length > 0 ? c.Opzioni[0] : "True") : (c.Opzioni.Length > 1 ? c.Opzioni[1] : "False"));
            else
                q.Enqueue(Convert.ToString(v));
            code[c.Id] = q;
        }
        return domanda =>
        {
            var campo = CAMPI.FirstOrDefault(c => c.Domanda != null && domanda != "" && c.Domanda == domanda)
                ?? CAMPI.FirstOrDefault(c => string.IsNullOrEmpty(c.Domanda) && code[c.Id].Count > 0)
                ?? CAMPI.FirstOrDefault(c => string.IsNullOrEmpty(c.Domanda));
            if (campo == null) throw new ValoreMancante("il programma chiede «" + domanda + "» ma nell'interfaccia non c'è un campo per questa domanda");
            if (code[campo.Id].Count == 0) throw new ValoreMancante("il programma chiede ancora un valore per «" + campo.Etichetta + "»: " + (campo.Ripeti ? "aggiungi un'altra riga nel campo" : "il campo è già stato usato"));
            return code[campo.Id].Dequeue();
        };
    }

    static string TestoErrore(Exception e)
    {
        if (e is ValoreMancante) return "Manca un valore: " + e.Message;
        if (e is PyQuit q) return q.Code == 0 ? null : "Il programma è terminato con il codice " + q.Code;
        var p = Py.Exc(e);
        return p.Type + ": " + p.Message;
    }

    /// Esegue tutto il programma con i valori dei campi
    void EseguiProgramma()
    {
        var buf = new StringWriter();
        var prima = Console.Out;
        Console.SetOut(buf);
        string err = null;
        try
        {
            Py.InputHook = Ingressi();
            Programma.Run();
        }
        catch (Exception e)
        {
            err = TestoErrore(e);
        }
        finally
        {
            Console.SetOut(prima);
            Py.InputHook = null;
        }
        uscita.Text = buf.ToString().Replace("\r\n", "\n").Replace("\n", "\r\n");
        errore.Text = err ?? "";
    }

    /// Chiama una funzione con i valori dei suoi controlli
    void Chiama(Funzione f, Label risultato)
    {
        var a = new object[f.Parametri.Length];
        try
        {
            for (int i = 0; i < a.Length; i++) a[i] = Converti(f.Parametri[i], leggi[f.Nome + "." + f.Parametri[i].Nome]());
        }
        catch (ErroreCampo e)
        {
            risultato.ForeColor = Color.Firebrick;
            risultato.Text = e.Message;
            return;
        }
        var buf = new StringWriter();
        var prima = Console.Out;
        Console.SetOut(buf);
        try
        {
            Py.InputHook = Ingressi();
            if (!libreriaPronta) { Libreria.Run(); libreriaPronta = true; }
            object r = Invoca(f.Nome, a);
            risultato.ForeColor = ColorTranslator.FromHtml(TESTO);
            risultato.Text = f.Restituisce ? "Risultato: " + Py.Str(r) : "Fatto.";
            errore.Text = "";
        }
        catch (Exception e)
        {
            risultato.ForeColor = Color.Firebrick;
            risultato.Text = TestoErrore(e) ?? "Fatto.";
        }
        finally
        {
            Console.SetOut(prima);
            Py.InputHook = null;
        }
        var scritto = buf.ToString();
        if (scritto != "") uscita.AppendText(scritto.Replace("\r\n", "\n").Replace("\n", "\r\n"));
    }

    /// testo del controllo → valore del tipo del parametro
    static object Converti(Parametro p, object v)
    {
        if (p.Tipo == "checkbox") return v is bool b && b;
        if (p.Tipo == "list")
            return Convert.ToString(v).Replace("\r\n", "\n").Split('\n').Where(x => x.Trim() != "").Select(x => Uno(p, x)).ToList();
        return Uno(p, v);
    }

    static object Uno(Parametro p, object x)
    {
        string s = Convert.ToString(x).Trim(), nome = "«" + p.Etichetta + "»";
        switch (p.Elem)
        {
            case "int":
                if (!System.Text.RegularExpressions.Regex.IsMatch(s, @"^[+-]?\d+$")) throw new ErroreCampo(nome + ": serve un numero intero (es. 42)");
                if (!long.TryParse(s.TrimStart('+'), out long n)) throw new ErroreCampo(nome + ": numero troppo grande");
                return n;
            case "float":
                if (!double.TryParse(s, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out double d)) throw new ErroreCampo(nome + ": serve un numero (es. 3.5, con il punto)");
                return d;
            case "bool":
                var t = s.ToLowerInvariant();
                if (t == "true" || t == "1" || t == "sì" || t == "si" || t == "vero") return true;
                if (t == "false" || t == "0" || t == "no" || t == "falso") return false;
                throw new ErroreCampo(nome + ": scrivi True o False");
            default:
                return Convert.ToString(x);
        }
    }
}

/// descrizione di un campo (un input() del programma)
public record Campo(string Id, string Etichetta, string Tipo, string[] Opzioni, string Domanda, bool Ripeti);
/// descrizione di un parametro di una funzione
public record Parametro(string Nome, string Etichetta, string Tipo, string[] Opzioni, string Elem, string Iniziale);
/// descrizione di una funzione (un pulsante)
public record Funzione(string Nome, string Etichetta, string Pulsante, string Doc, bool Restituisce, Parametro[] Parametri);
"##;

/// La parte fissa della finestra in Visual Basic.
const VB_WINDOW: &str = r##"
    Private ReadOnly leggi As New Dictionary(Of String, Func(Of Object))
    Private casellaUscita As TextBox
    Private errore As Label
    Private libreriaPronta As Boolean

    <STAThread>
    Public Shared Sub Main()
        System.Globalization.CultureInfo.DefaultThreadCurrentCulture = System.Globalization.CultureInfo.InvariantCulture
        System.Globalization.CultureInfo.CurrentCulture = System.Globalization.CultureInfo.InvariantCulture
        Py.Gui = True
        Application.EnableVisualStyles()
        Application.SetCompatibleTextRenderingDefault(False)
        Application.Run(New Finestra())
    End Sub

    Public Sub New()
        Text = TITOLO
        ClientSize = New Size(LARGHEZZA, ALTEZZA)
        BackColor = ColorTranslator.FromHtml(SFONDO)
        ForeColor = ColorTranslator.FromHtml(TESTO)
        Font = New Font("Segoe UI", 10.0F)
        StartPosition = FormStartPosition.CenterScreen
        Dim radice As New TableLayoutPanel With {.Dock = DockStyle.Fill, .ColumnCount = If(DUE_COLONNE, 2, 1), .RowCount = If(DUE_COLONNE, 1, 2), .Padding = New Padding(6)}
        If DUE_COLONNE Then
            radice.ColumnStyles.Add(New ColumnStyle(SizeType.Percent, 50))
            radice.ColumnStyles.Add(New ColumnStyle(SizeType.Percent, 50))
        Else
            radice.RowStyles.Add(New RowStyle(SizeType.Percent, 60))
            radice.RowStyles.Add(New RowStyle(SizeType.Percent, 40))
        End If
        Dim colonna As New FlowLayoutPanel With {.Dock = DockStyle.Fill, .FlowDirection = FlowDirection.TopDown, .WrapContents = False, .AutoScroll = True}
        AddHandler colonna.Resize, Sub(s, e)
                                       For Each c As Control In colonna.Controls
                                           c.Width = Math.Max(200, colonna.ClientSize.Width - 24)
                                       Next
                                   End Sub
        If CAMPI.Length > 0 Then
            Dim dentro As FlowLayoutPanel = Nothing
            Dim g = Gruppo("Dati del programma", dentro)
            For Each c As Campo In CAMPI
                Controllo(dentro, c.Id, c.Etichetta, If(c.Ripeti, "lines", c.Tipo), c.Opzioni, "")
            Next
            colonna.Controls.Add(g)
        End If
        If ESEGUI IsNot Nothing Then
            Dim b = Pulsante(ESEGUI)
            AddHandler b.Click, Sub(s, e) EseguiProgramma()
            colonna.Controls.Add(b)
        End If
        For Each f As Funzione In FUNZIONI
            Dim dentro As FlowLayoutPanel = Nothing
            Dim g = Gruppo(f.Etichetta, dentro)
            If f.Doc <> "" Then dentro.Controls.Add(New Label With {.Text = f.Doc, .AutoSize = True, .MaximumSize = New Size(LARGHEZZA - 60, 0), .ForeColor = Color.Gray})
            For Each p As Parametro In f.Parametri
                Controllo(dentro, f.Nome & "." & p.Nome, p.Etichetta, p.Tipo, p.Opzioni, p.Iniziale)
            Next
            Dim b = Pulsante(f.Pulsante)
            Dim r As New Label With {.AutoSize = True, .MaximumSize = New Size(LARGHEZZA - 60, 0)}
            Dim fn = f
            AddHandler b.Click, Sub(s, e) Chiama(fn, r)
            dentro.Controls.Add(b)
            dentro.Controls.Add(r)
            colonna.Controls.Add(g)
        Next
        Dim destra As New TableLayoutPanel With {.Dock = DockStyle.Fill, .ColumnCount = 1, .RowCount = 3}
        destra.RowStyles.Add(New RowStyle(SizeType.AutoSize))
        destra.RowStyles.Add(New RowStyle(SizeType.Percent, 100))
        destra.RowStyles.Add(New RowStyle(SizeType.AutoSize))
        destra.Controls.Add(New Label With {.Text = USCITA, .AutoSize = True, .Font = New Font(Font, FontStyle.Bold)})
        casellaUscita = New TextBox With {.Multiline = True, .ReadOnly = True, .ScrollBars = ScrollBars.Both, .WordWrap = False, .Dock = DockStyle.Fill, .Font = New Font("Consolas", 10.0F), .BackColor = Color.White}
        destra.Controls.Add(casellaUscita)
        errore = New Label With {.AutoSize = True, .ForeColor = Color.Firebrick, .MaximumSize = New Size(LARGHEZZA - 40, 0)}
        destra.Controls.Add(errore)
        radice.Controls.Add(colonna)
        radice.Controls.Add(destra)
        Controls.Add(radice)
    End Sub

    Function Gruppo(titolo As String, ByRef dentro As FlowLayoutPanel) As GroupBox
        Dim g As New GroupBox With {.Text = titolo, .AutoSize = True, .AutoSizeMode = AutoSizeMode.GrowAndShrink, .ForeColor = ColorTranslator.FromHtml(TESTO), .Padding = New Padding(8)}
        dentro = New FlowLayoutPanel With {.FlowDirection = FlowDirection.TopDown, .WrapContents = False, .AutoSize = True, .Dock = DockStyle.Fill}
        g.Controls.Add(dentro)
        Return g
    End Function

    Function Pulsante(testo As String) As Button
        Return New Button With {.Text = testo, .AutoSize = True, .BackColor = ColorTranslator.FromHtml(ACCENTO), .ForeColor = Color.White, .FlatStyle = FlatStyle.Flat, .Padding = New Padding(6, 2, 6, 2), .Margin = New Padding(3, 6, 3, 6)}
    End Function

    ' etichetta e controllo per un valore; leggi(chiave) dà il valore attuale
    Sub Controllo(p As FlowLayoutPanel, chiave As String, etichetta As String, tipo As String, opzioni As String(), iniziale As String)
        If tipo = "checkbox" Then
            Dim cb As New CheckBox With {.Text = etichetta, .AutoSize = True, .Checked = (iniziale = "True")}
            p.Controls.Add(cb)
            leggi(chiave) = Function() CObj(cb.Checked)
            Return
        End If
        p.Controls.Add(New Label With {.Text = etichetta, .AutoSize = True, .Font = New Font(Font, FontStyle.Bold), .Margin = New Padding(3, 6, 3, 0)})
        Select Case tipo
            Case "select"
                Dim c As New ComboBox With {.DropDownStyle = ComboBoxStyle.DropDownList, .Width = 260}
                c.Items.AddRange(opzioni)
                If opzioni.Length > 0 Then c.SelectedIndex = Math.Max(0, Array.IndexOf(opzioni, iniziale))
                p.Controls.Add(c)
                leggi(chiave) = Function() CObj(If(c.SelectedItem Is Nothing, "", c.SelectedItem.ToString()))
            Case "radio"
                Dim riga As New FlowLayoutPanel With {.AutoSize = True, .WrapContents = True}
                Dim bottoni As New List(Of RadioButton)
                For Each x As String In opzioni
                    Dim rb As New RadioButton With {.Text = x, .AutoSize = True, .Checked = (bottoni.Count = 0 OrElse x = iniziale)}
                    bottoni.Add(rb)
                    riga.Controls.Add(rb)
                Next
                p.Controls.Add(riga)
                leggi(chiave) = Function()
                                    Dim sel = bottoni.FirstOrDefault(Function(b) b.Checked)
                                    Return CObj(If(sel Is Nothing, "", sel.Text))
                                End Function
            Case "date"
                Dim d As New DateTimePicker With {.Format = DateTimePickerFormat.Custom, .CustomFormat = "yyyy-MM-dd", .Width = 160}
                p.Controls.Add(d)
                leggi(chiave) = Function() CObj(d.Value.ToString("yyyy-MM-dd"))
            Case "time"
                Dim d As New DateTimePicker With {.Format = DateTimePickerFormat.Custom, .CustomFormat = "HH:mm", .ShowUpDown = True, .Width = 100}
                p.Controls.Add(d)
                leggi(chiave) = Function() CObj(d.Value.ToString("HH:mm"))
            Case Else
                Dim molte As Boolean = (tipo = "textarea" OrElse tipo = "lines" OrElse tipo = "list")
                Dim t As New TextBox With {.Width = 300, .Text = iniziale, .Multiline = molte, .Height = If(molte, 80, 26), .ScrollBars = If(molte, ScrollBars.Vertical, ScrollBars.None), .AcceptsReturn = molte}
                p.Controls.Add(t)
                If tipo = "list" OrElse tipo = "lines" Then p.Controls.Add(New Label With {.Text = "(un valore per riga)", .AutoSize = True, .ForeColor = Color.Gray})
                leggi(chiave) = Function() CObj(t.Text)
        End Select
    End Sub

    ' input() del programma: il valore arriva dal campo con la stessa domanda
    Function Ingressi() As Func(Of String, String)
        Dim code As New Dictionary(Of String, Queue(Of String))
        For Each c As Campo In CAMPI
            Dim q As New Queue(Of String)
            Dim v As Object = If(leggi.ContainsKey(c.Id), leggi(c.Id)(), CObj(""))
            If c.Ripeti Then
                Dim righe = Convert.ToString(v).Replace(vbCrLf, vbLf).Split(ChrW(10)).ToList()
                While righe.Count > 0 AndAlso righe(righe.Count - 1) = ""
                    righe.RemoveAt(righe.Count - 1)
                End While
                For Each r As String In righe
                    q.Enqueue(r)
                Next
            ElseIf c.Tipo = "checkbox" Then
                q.Enqueue(If(CBool(v), If(c.Opzioni.Length > 0, c.Opzioni(0), "True"), If(c.Opzioni.Length > 1, c.Opzioni(1), "False")))
            Else
                q.Enqueue(Convert.ToString(v))
            End If
            code(c.Id) = q
        Next
        Return Function(domanda As String) As String
                   Dim campo = CAMPI.FirstOrDefault(Function(c) c.Domanda IsNot Nothing AndAlso domanda <> "" AndAlso c.Domanda = domanda)
                   If campo Is Nothing Then campo = CAMPI.FirstOrDefault(Function(c) String.IsNullOrEmpty(c.Domanda) AndAlso code(c.Id).Count > 0)
                   If campo Is Nothing Then campo = CAMPI.FirstOrDefault(Function(c) String.IsNullOrEmpty(c.Domanda))
                   If campo Is Nothing Then Throw New ValoreMancante("il programma chiede «" & domanda & "» ma nell'interfaccia non c'è un campo per questa domanda")
                   If code(campo.Id).Count = 0 Then Throw New ValoreMancante("il programma chiede ancora un valore per «" & campo.Etichetta & "»: " & If(campo.Ripeti, "aggiungi un'altra riga nel campo", "il campo è già stato usato"))
                   Return code(campo.Id).Dequeue()
               End Function
    End Function

    Shared Function TestoErrore(e As Exception) As String
        If TypeOf e Is ValoreMancante Then Return "Manca un valore: " & e.Message
        If TypeOf e Is PyQuit Then
            Dim q = DirectCast(e, PyQuit)
            Return If(q.Code = 0, Nothing, "Il programma è terminato con il codice " & q.Code)
        End If
        Dim p = Py.Exc(e)
        Return p.Kind & ": " & p.Message
    End Function

    ' Esegue tutto il programma con i valori dei campi
    Sub EseguiProgramma()
        Dim buf As New StringWriter()
        Dim prima = Console.Out
        Console.SetOut(buf)
        Dim err As String = Nothing
        Try
            Py.InputHook = Ingressi()
            Programma.Run()
        Catch e As Exception
            err = TestoErrore(e)
        Finally
            Console.SetOut(prima)
            Py.InputHook = Nothing
        End Try
        casellaUscita.Text = buf.ToString().Replace(vbCrLf, vbLf).Replace(vbLf, vbCrLf)
        errore.Text = If(err, "")
    End Sub

    ' Chiama una funzione con i valori dei suoi controlli
    Sub Chiama(f As Funzione, risultato As Label)
        Dim a(f.Parametri.Length - 1) As Object
        Try
            For i As Integer = 0 To a.Length - 1
                a(i) = Converti(f.Parametri(i), leggi(f.Nome & "." & f.Parametri(i).Nome)())
            Next
        Catch e As ErroreCampo
            risultato.ForeColor = Color.Firebrick
            risultato.Text = e.Message
            Return
        End Try
        Dim buf As New StringWriter()
        Dim prima = Console.Out
        Console.SetOut(buf)
        Try
            Py.InputHook = Ingressi()
            If Not libreriaPronta Then
                Libreria.Run()
                libreriaPronta = True
            End If
            Dim r As Object = Invoca(f.Nome, a)
            risultato.ForeColor = ColorTranslator.FromHtml(TESTO)
            risultato.Text = If(f.Restituisce, "Risultato: " & Py.Str(r), "Fatto.")
            errore.Text = ""
        Catch e As Exception
            risultato.ForeColor = Color.Firebrick
            risultato.Text = If(TestoErrore(e), "Fatto.")
        Finally
            Console.SetOut(prima)
            Py.InputHook = Nothing
        End Try
        Dim scritto = buf.ToString()
        If scritto <> "" Then casellaUscita.AppendText(scritto.Replace(vbCrLf, vbLf).Replace(vbLf, vbCrLf))
    End Sub

    ' testo del controllo → valore del tipo del parametro
    Shared Function Converti(p As Parametro, v As Object) As Object
        If p.Tipo = "checkbox" Then Return TypeOf v Is Boolean AndAlso CBool(v)
        If p.Tipo = "list" Then
            Return Convert.ToString(v).Replace(vbCrLf, vbLf).Split(ChrW(10)).Where(Function(x) x.Trim() <> "").Select(Function(x) Uno(p, x)).ToList()
        End If
        Return Uno(p, v)
    End Function

    Shared Function Uno(p As Parametro, x As Object) As Object
        Dim s As String = Convert.ToString(x).Trim()
        Dim nome As String = "«" & p.Etichetta & "»"
        Select Case p.Elem
            Case "int"
                If Not System.Text.RegularExpressions.Regex.IsMatch(s, "^[+-]?\d+$") Then Throw New ErroreCampo(nome & ": serve un numero intero (es. 42)")
                Dim n As Long
                If Not Long.TryParse(s.TrimStart("+"c), n) Then Throw New ErroreCampo(nome & ": numero troppo grande")
                Return n
            Case "float"
                Dim d As Double
                If Not Double.TryParse(s, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, d) Then Throw New ErroreCampo(nome & ": serve un numero (es. 3.5, con il punto)")
                Return d
            Case "bool"
                Dim t = s.ToLowerInvariant()
                If t = "true" OrElse t = "1" OrElse t = "sì" OrElse t = "si" OrElse t = "vero" Then Return True
                If t = "false" OrElse t = "0" OrElse t = "no" OrElse t = "falso" Then Return False
                Throw New ErroreCampo(nome & ": scrivi True o False")
            Case Else
                Return Convert.ToString(x)
        End Select
    End Function
"##;

/// Le descrizioni (campi, parametri, funzioni) e l'avvio in Visual Basic.
const VB_TYPES: &str = r##"' un campo non ha (più) il valore che il programma chiede
Public Class ValoreMancante
    Inherits Exception
    Public Sub New(m As String)
        MyBase.New(m)
    End Sub
End Class

Public Class ErroreCampo
    Inherits Exception
    Public Sub New(m As String)
        MyBase.New(m)
    End Sub
End Class

' descrizione di un campo (un input() del programma)
Public Class Campo
    Public ReadOnly Id, Etichetta, Tipo As String, Opzioni As String(), Domanda As String, Ripeti As Boolean
    Public Sub New(id As String, etichetta As String, tipo As String, opzioni As String(), domanda As String, ripeti As Boolean)
        Me.Id = id : Me.Etichetta = etichetta : Me.Tipo = tipo : Me.Opzioni = opzioni : Me.Domanda = domanda : Me.Ripeti = ripeti
    End Sub
End Class

' descrizione di un parametro di una funzione
Public Class Parametro
    Public ReadOnly Nome, Etichetta, Tipo As String, Opzioni As String(), Elem, Iniziale As String
    Public Sub New(nome As String, etichetta As String, tipo As String, opzioni As String(), elem As String, iniziale As String)
        Me.Nome = nome : Me.Etichetta = etichetta : Me.Tipo = tipo : Me.Opzioni = opzioni : Me.Elem = elem : Me.Iniziale = iniziale
    End Sub
End Class

' descrizione di una funzione (un pulsante)
Public Class Funzione
    Public ReadOnly Nome, Etichetta, Pulsante, Doc As String, Restituisce As Boolean, Parametri As Parametro()
    Public Sub New(nome As String, etichetta As String, pulsante As String, doc As String, restituisce As Boolean, parametri As Parametro())
        Me.Nome = nome : Me.Etichetta = etichetta : Me.Pulsante = pulsante : Me.Doc = doc : Me.Restituisce = restituisce : Me.Parametri = parametri
    End Sub
End Class
"##;

/// Array di VB: vuoto «{}» sulla stessa riga; una riga vuota dentro «{ }» chiude l'istruzione e non compila
fn vb_list(items: &[String]) -> String {
    if items.is_empty() {
        "{}".into()
    } else {
        format!("{{\n{}\n    }}", items.join(",\n"))
    }
}
