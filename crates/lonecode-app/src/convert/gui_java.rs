//! Interfaccia grafica Java (Swing, incluso nel JDK) per il programma convertito in Java.
//!
//! Un solo file `<Classe>Gui.java` (così Esegui lo avvia con `java File.java`): la classe
//! dell'interfaccia, il programma convertito (classe `<Classe>`, eseguito tutto da
//! «Esegui il programma») e la sua libreria (classe `<Classe>Libreria`: solo funzioni e
//! variabili semplici, per i pulsanti). input() prende il valore dai campi, print
//! scrive nel riquadro, sys.exit ferma il calcolo senza chiudere la finestra.
//! `java <Classe>Gui.java --prova casi.txt` riempie i controlli, preme i pulsanti e
//! stampa quello che compare nella finestra (serve uno schermo, anche virtuale).

use super::gui::{self, Spec};
use super::infer::Info;
use super::ir::*;
use super::{gen_java, Options};

/// testo Java tra virgolette
pub fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 => o.push_str(&format!("\\{:03o}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn jarr(v: &[String]) -> String {
    format!(
        "new String[] {{{}}}",
        v.iter().map(|x| js(x)).collect::<Vec<_>>().join(", ")
    )
}

/// codice Java del modulo con la classe `class`, adattato all'interfaccia
fn java_of(info: &Info, m: &Module, class: &str, gui: &str) -> Result<(Vec<String>, String, bool), String> {
    let opt = Options {
        adapt_names: false,
        keep_comments: true,
        main_class: class.to_string(),
        ..Options::default()
    };
    let (code, diags, _, _) = gen_java::Gen::new(info, &opt, class).module(m);
    if let Some(d) = diags.iter().find(|d| d.error) {
        return Err(format!(
            "il programma non si converte in Java (riga {}): {}",
            d.line, d.msg
        ));
    }
    let mut imports = Vec::new();
    let mut body = Vec::new();
    let mut has_input = false;
    for l in code.lines() {
        if l.starts_with("import ") {
            imports.push(l.to_string());
            continue;
        }
        if body.is_empty() && l.trim().is_empty() {
            continue;
        }
        let t = l.trim_start();
        let ind = &l[..l.len() - t.len()];
        if t.starts_with("public class ") {
            body.push(format!("{ind}{}", &t[7..]));
        } else if t.starts_with("static final java.io.BufferedReader IN = ") {
            has_input = true;
            body.push(format!("{ind}/** l'interfaccia dà qui i valori dei campi */"));
            body.push(format!("{ind}static java.util.function.UnaryOperator<String> HOOK = null;"));
            body.push(l.to_string());
        } else if t == "String l = IN.readLine();" {
            body.push(format!("{ind}if (HOOK != null) return HOOK.apply(prompt);"));
            body.push(l.to_string());
        } else if t.starts_with("System.setOut(new java.io.PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out)") {
            body.push(format!("{ind}// (nell'interfaccia quello che il programma scrive va nel riquadro dei risultati)"));
        } else {
            body.push(l.replace("System.exit(", &format!("{gui}.esci(")));
        }
    }
    Ok((imports, body.join("\n"), has_input))
}

fn jty(t: &Ty) -> String {
    match t {
        Ty::Int => "Long".into(),
        Ty::Float => "Double".into(),
        Ty::Bool => "Boolean".into(),
        Ty::List(e) => format!("ArrayList<{}>", jty(e)),
        _ => "String".into(),
    }
}

const RUNTIME: &str = r##"
    /** sys.exit nel programma: ferma il calcolo, non la finestra */
    static final class Uscita extends RuntimeException {
        final int codice;
        Uscita(int c) { super("exit"); codice = c; }
    }
    static void esci(int codice) { throw new Uscita(codice); }
    static void esci(long codice) { throw new Uscita((int) codice); }
    /** un campo non ha (più) il valore che il programma chiede */
    static final class ValoreMancante extends Error {
        ValoreMancante(String m) { super(m); }
    }
    static final class ErroreCampo extends Exception {
        ErroreCampo(String m) { super(m); }
    }

    /** input() del programma: il valore arriva dal campo con la stessa domanda */
    static java.util.function.UnaryOperator<String> ingressi(Map<String, Object> valori) {
        Map<String, ArrayDeque<String>> code = new HashMap<>();
        for (Campo c : CAMPI) {
            Object v = valori.getOrDefault(c.id, "");
            ArrayDeque<String> q = new ArrayDeque<>();
            if (c.ripeti) {
                List<String> righe = new ArrayList<>(Arrays.asList(String.valueOf(v).replace("\r\n", "\n").split("\n", -1)));
                while (!righe.isEmpty() && righe.get(righe.size() - 1).isEmpty()) righe.remove(righe.size() - 1);
                q.addAll(righe);
            } else if (c.tipo.equals("checkbox")) {
                q.add(Boolean.TRUE.equals(v) ? c.opzioni[0] : c.opzioni[1]);
            } else {
                q.add(String.valueOf(v));
            }
            code.put(c.id, q);
        }
        return domanda -> {
            Campo campo = null;
            for (Campo c : CAMPI) if (c.domanda != null && !domanda.isEmpty() && c.domanda.equals(domanda)) { campo = c; break; }
            if (campo == null) for (Campo c : CAMPI) if ((c.domanda == null || c.domanda.isEmpty()) && !code.get(c.id).isEmpty()) { campo = c; break; }
            if (campo == null) for (Campo c : CAMPI) if (c.domanda == null || c.domanda.isEmpty()) { campo = c; break; }
            if (campo == null) throw new ValoreMancante("il programma chiede «" + domanda + "» ma nell'interfaccia non c'è un campo per questa domanda");
            String v = code.get(campo.id).poll();
            if (v == null) throw new ValoreMancante("il programma chiede ancora un valore per «" + campo.etichetta + "»: " + (campo.ripeti ? "aggiungi un'altra riga nel campo" : "il campo è già stato usato"));
            System.out.print(v + "\n");
            return v;
        };
    }

    static String testoErrore(Throwable e) {
        if (e instanceof ValoreMancante) return "Manca un valore: " + e.getMessage();
        if (e instanceof Uscita) return "Il programma è terminato con il codice " + ((Uscita) e).codice;
        if (e instanceof StackOverflowError) return "RecursionError: maximum recursion depth exceeded";
        String tipo = e.getClass().getSimpleName();
        for (Class<?> k = e.getClass(); k != null; k = k.getSuperclass()) {
            try {
                java.lang.reflect.Field f = k.getDeclaredField("type");
                f.setAccessible(true);
                Object t = f.get(e);
                if (t != null && tipo.equals("Exc")) tipo = String.valueOf(t);
                break;
            } catch (ReflectiveOperationException | RuntimeException x) { /* campo non presente: si sale */ }
        }
        return tipo + ": " + e.getMessage();
    }

    /** Esegue tutto il programma: {testo scritto, errore o null} */
    static String[] eseguiProgramma(Map<String, Object> valori) {
        java.io.ByteArrayOutputStream buf = new java.io.ByteArrayOutputStream();
        java.io.PrintStream prima = System.out;
        System.setOut(new java.io.PrintStream(buf, true, java.nio.charset.StandardCharsets.UTF_8));
        String errore = null;
        try {
            preparaIngressi(ingressi(valori), true);
            PROGRAMMA.run();
        } catch (Uscita u) {
            if (u.codice != 0) errore = testoErrore(u);
        } catch (RuntimeException | Error e) {
            errore = testoErrore(e);
        } finally {
            System.out.flush();
            System.setOut(prima);
        }
        return new String[] {buf.toString(java.nio.charset.StandardCharsets.UTF_8), errore};
    }

    static boolean libreriaPronta = false;

    /** Chiama una funzione con i testi dei controlli: {risultato o null, testo scritto, errore o null} */
    static String[] chiama(String nome, Map<String, Object> testi, Map<String, Object> valori) {
        Funzione f = null;
        for (Funzione x : FUNZIONI) if (x.nome.equals(nome)) f = x;
        Object[] a = new Object[f.parametri.length];
        try {
            for (int i = 0; i < a.length; i++) a[i] = converti(f.parametri[i], testi.getOrDefault(f.parametri[i].nome, ""));
        } catch (ErroreCampo e) {
            return new String[] {null, "", e.getMessage()};
        }
        java.io.ByteArrayOutputStream buf = new java.io.ByteArrayOutputStream();
        java.io.PrintStream prima = System.out;
        System.setOut(new java.io.PrintStream(buf, true, java.nio.charset.StandardCharsets.UTF_8));
        try {
            preparaIngressi(ingressi(valori), false);
            if (!libreriaPronta) { LIBRERIA.run(); libreriaPronta = true; }
            Object r = invoca(nome, a);
            System.out.flush();
            return new String[] {f.restituisce ? "Risultato: " + testo(r, false) : "Fatto.", buf.toString(java.nio.charset.StandardCharsets.UTF_8), null};
        } catch (RuntimeException | Error e) {
            System.out.flush();
            return new String[] {null, buf.toString(java.nio.charset.StandardCharsets.UTF_8), testoErrore(e)};
        } finally {
            System.setOut(prima);
        }
    }

    /** testo del controllo → valore del tipo del parametro */
    static Object converti(Parametro p, Object v) throws ErroreCampo {
        if (p.tipo.equals("checkbox")) return Boolean.TRUE.equals(v);
        if (p.tipo.equals("list")) {
            ArrayList<Object> r = new ArrayList<>();
            for (String x : String.valueOf(v).replace("\r\n", "\n").split("\n")) if (!x.trim().isEmpty()) r.add(uno(p, p.elem, x));
            return r;
        }
        return uno(p, p.elem, v);
    }

    static Object uno(Parametro p, String t, Object x) throws ErroreCampo {
        String s = String.valueOf(x).trim(), nome = "«" + p.etichetta + "»";
        switch (t) {
            case "int":
                if (!s.matches("[+-]?\\d+")) throw new ErroreCampo(nome + ": serve un numero intero (es. 42)");
                try { return Long.parseLong(s.startsWith("+") ? s.substring(1) : s); }
                catch (NumberFormatException e) { throw new ErroreCampo(nome + ": numero troppo grande"); }
            case "float":
                if (!s.matches("[+-]?(\\d+\\.?\\d*|\\.\\d+)([eE][+-]?\\d+)?")) throw new ErroreCampo(nome + ": serve un numero (es. 3.5)");
                return Double.parseDouble(s);
            case "bool":
                if (s.matches("(?i)true|1|s[iì]|vero")) return true;
                if (s.matches("(?i)false|0|no|falso")) return false;
                throw new ErroreCampo(nome + ": scrivi True o False");
            default:
                return String.valueOf(x);
        }
    }

    /** valore → testo come str() di Python */
    static String testo(Object x, boolean dentro) {
        if (x == null) return "None";
        if (x instanceof Boolean) return ((Boolean) x) ? "True" : "False";
        if (x instanceof Double) {
            double d = (Double) x;
            if (Double.isNaN(d)) return "nan";
            if (Double.isInfinite(d)) return d > 0 ? "inf" : "-inf";
            double a = Math.abs(d);
            if (d == Math.rint(d) && a < 1e16) return String.valueOf((long) d) + ".0";
            String s = Double.toString(d);
            int e = s.indexOf('E');
            if (e < 0) return s;
            String m = s.substring(0, e), ex = s.substring(e + 1);
            if (m.endsWith(".0")) m = m.substring(0, m.length() - 2);
            int n = Integer.parseInt(ex);
            return m + "e" + (n < 0 ? "-" : "+") + (Math.abs(n) < 10 ? "0" : "") + Math.abs(n);
        }
        if (x instanceof String) {
            if (!dentro) return (String) x;
            String v = (String) x;
            String q = v.contains("'") && !v.contains("\"") ? "\"" : "'";
            String r = v.replace("\\", "\\\\").replace("\n", "\\n").replace("\t", "\\t");
            if (q.equals("'")) r = r.replace("'", "\\'");
            return q + r + q;
        }
        if (x instanceof List) {
            StringBuilder b = new StringBuilder("[");
            for (Object y : (List<?>) x) { if (b.length() > 1) b.append(", "); b.append(testo(y, true)); }
            return b.append("]").toString();
        }
        if (x instanceof Map) {
            StringBuilder b = new StringBuilder("{");
            for (Map.Entry<?, ?> y : ((Map<?, ?>) x).entrySet()) { if (b.length() > 1) b.append(", "); b.append(testo(y.getKey(), true)).append(": ").append(testo(y.getValue(), true)); }
            return b.append("}").toString();
        }
        return String.valueOf(x);
    }

    // ------------------------------------------------------------------ finestra
    static final Map<String, java.util.function.Supplier<Object>> LEGGI = new HashMap<>();
    static final Map<String, java.util.function.Consumer<String>> METTI = new HashMap<>();
    static final Map<String, JButton> PULSANTI = new HashMap<>();
    static final Map<String, JLabel> RISULTATI = new HashMap<>();
    static JTextArea uscita;
    static JLabel labErrore;

    static Map<String, Object> valoriCampi() {
        Map<String, Object> m = new HashMap<>();
        for (Campo c : CAMPI) if (LEGGI.containsKey(c.id)) m.put(c.id, LEGGI.get(c.id).get());
        return m;
    }

    static JButton primario(String t) {
        JButton b = new JButton(t);
        b.setBackground(ACCENTO);
        b.setForeground(java.awt.Color.WHITE);
        b.setOpaque(true);
        b.setFocusPainted(true);
        return b;
    }

    static JPanel scheda(String titolo) {
        JPanel p = new JPanel(new java.awt.GridBagLayout());
        p.setBackground(SFONDO);
        javax.swing.border.TitledBorder tb = BorderFactory.createTitledBorder(BorderFactory.createLineBorder(TESTO.brighter()), titolo);
        tb.setTitleColor(TESTO);
        p.setBorder(BorderFactory.createCompoundBorder(tb, BorderFactory.createEmptyBorder(6, 8, 8, 8)));
        return p;
    }

    static java.awt.GridBagConstraints riga(int y) {
        java.awt.GridBagConstraints g = new java.awt.GridBagConstraints();
        g.gridx = 0; g.gridy = y; g.weightx = 1; g.anchor = java.awt.GridBagConstraints.WEST;
        g.fill = java.awt.GridBagConstraints.HORIZONTAL; g.insets = new java.awt.Insets(2, 0, 2, 0);
        return g;
    }

    static JLabel etichetta(String t, boolean forte) {
        JLabel l = new JLabel(t);
        l.setForeground(TESTO);
        if (forte) l.setFont(l.getFont().deriveFont(java.awt.Font.BOLD));
        return l;
    }

    /** aggiunge un controllo al pannello; restituisce la riga successiva */
    static int controllo(JPanel p, int y, String chiave, String et, String tipo, String[] opzioni, String iniziale, String nota) {
        JComponent vista;
        if (!tipo.equals("checkbox")) p.add(etichetta(et, true), riga(y++));
        switch (tipo) {
            case "textarea": case "lines": case "list": {
                JTextArea t = new JTextArea(iniziale, 4, 24);
                t.getAccessibleContext().setAccessibleName(et);
                LEGGI.put(chiave, t::getText);
                METTI.put(chiave, t::setText);
                vista = new JScrollPane(t);
                break;
            }
            case "select": {
                JComboBox<String> c = new JComboBox<>(opzioni);
                if (Arrays.asList(opzioni).contains(iniziale)) c.setSelectedItem(iniziale);
                c.getAccessibleContext().setAccessibleName(et);
                LEGGI.put(chiave, () -> String.valueOf(c.getSelectedItem()));
                METTI.put(chiave, c::setSelectedItem);
                vista = c;
                break;
            }
            case "radio": {
                JPanel r = new JPanel(new java.awt.FlowLayout(java.awt.FlowLayout.LEFT, 8, 0));
                r.setBackground(SFONDO);
                ButtonGroup g = new ButtonGroup();
                List<JRadioButton> bs = new ArrayList<>();
                for (int i = 0; i < opzioni.length; i++) {
                    JRadioButton b = new JRadioButton(opzioni[i], opzioni[i].equals(iniziale) || (i == 0 && !Arrays.asList(opzioni).contains(iniziale)));
                    b.setActionCommand(opzioni[i]);
                    b.setBackground(SFONDO);
                    b.setForeground(TESTO);
                    g.add(b);
                    r.add(b);
                    bs.add(b);
                }
                LEGGI.put(chiave, () -> g.getSelection() == null ? "" : g.getSelection().getActionCommand());
                METTI.put(chiave, v -> { for (JRadioButton b : bs) if (b.getActionCommand().equals(v)) b.setSelected(true); });
                vista = r;
                break;
            }
            case "checkbox": {
                JCheckBox c = new JCheckBox(et, !iniziale.isEmpty() && !iniziale.equals("False"));
                c.setBackground(SFONDO);
                c.setForeground(TESTO);
                LEGGI.put(chiave, c::isSelected);
                METTI.put(chiave, v -> c.setSelected(v.equals("1") || v.equalsIgnoreCase("true")));
                vista = c;
                break;
            }
            default: {
                JTextField t = new JTextField(iniziale, 20);
                t.getAccessibleContext().setAccessibleName(et);
                LEGGI.put(chiave, t::getText);
                METTI.put(chiave, t::setText);
                vista = t;
            }
        }
        p.add(vista, riga(y++));
        if (!nota.isEmpty()) {
            JLabel n = etichetta("<html>" + nota.replace("&", "&amp;").replace("<", "&lt;") + "</html>", false);
            n.setFont(n.getFont().deriveFont(11f));
            p.add(n, riga(y++));
        }
        return y;
    }

    static void scriviUscita(String t, String errore) {
        uscita.setText(t + (errore == null ? "" : errore + "\n"));
        uscita.setCaretPosition(uscita.getDocument().getLength());
        labErrore.setText(errore == null ? " " : errore);
    }

    static JFrame costruisci() {
        JFrame fr = new JFrame(TITOLO);
        fr.setDefaultCloseOperation(JFrame.DISPOSE_ON_CLOSE);
        JPanel corpo = new JPanel(new java.awt.GridBagLayout());
        corpo.setBackground(SFONDO);
        corpo.setBorder(BorderFactory.createEmptyBorder(12, 12, 12, 12));
        int colonne = DUE_COLONNE ? 2 : 1, posto = 0;
        JLabel tit = etichetta(TITOLO, true);
        tit.setFont(tit.getFont().deriveFont(18f));
        java.awt.GridBagConstraints gt = new java.awt.GridBagConstraints();
        gt.gridx = 0; gt.gridy = 0; gt.gridwidth = colonne; gt.anchor = java.awt.GridBagConstraints.WEST; gt.insets = new java.awt.Insets(0, 4, 8, 4);
        corpo.add(tit, gt);
        List<JPanel> schede = new ArrayList<>();
        if (MOSTRA_PROGRAMMA) {
            JPanel p = scheda("Programma");
            int y = 0;
            for (Campo c : CAMPI) y = controllo(p, y, c.id, c.etichetta, c.ripeti ? "lines" : c.tipo, c.opzioni, "", c.nota);
            JButton b = primario(TESTO_ESEGUI);
            b.addActionListener(e -> { String[] r = eseguiProgramma(valoriCampi()); scriviUscita(r[0], r[1]); });
            java.awt.GridBagConstraints g = riga(y);
            g.fill = java.awt.GridBagConstraints.NONE;
            g.insets = new java.awt.Insets(8, 0, 0, 0);
            p.add(b, g);
            PULSANTI.put("programma", b);
            schede.add(p);
        }
        for (Funzione f : FUNZIONI) {
            JPanel p = scheda(f.etichetta);
            int y = 0;
            if (!f.doc.isEmpty()) p.add(etichetta(f.doc, false), riga(y++));
            for (Parametro q : f.parametri) y = controllo(p, y, f.nome + "." + q.nome, q.etichetta, q.tipo, q.opzioni, q.iniziale, q.nota);
            JButton b = primario(f.pulsante);
            JLabel ris = etichetta(" ", true);
            b.addActionListener(e -> {
                Map<String, Object> testi = new HashMap<>();
                for (Parametro q : f.parametri) testi.put(q.nome, LEGGI.get(f.nome + "." + q.nome).get());
                String[] r = chiama(f.nome, testi, valoriCampi());
                if (!r[1].isEmpty()) scriviUscita(r[1], null);
                ris.setText(r[2] != null ? r[2] : r[0]);
                ris.setForeground(r[2] != null ? ROSSO : TESTO);
            });
            java.awt.GridBagConstraints g = riga(y++);
            g.fill = java.awt.GridBagConstraints.NONE;
            g.insets = new java.awt.Insets(8, 0, 0, 0);
            p.add(b, g);
            p.add(ris, riga(y));
            PULSANTI.put("f:" + f.nome, b);
            RISULTATI.put(f.nome, ris);
            schede.add(p);
        }
        for (JPanel p : schede) {
            java.awt.GridBagConstraints g = new java.awt.GridBagConstraints();
            g.gridx = posto % colonne; g.gridy = 1 + posto / colonne; g.weightx = 1; g.fill = java.awt.GridBagConstraints.BOTH;
            g.anchor = java.awt.GridBagConstraints.NORTH; g.insets = new java.awt.Insets(4, 4, 4, 4);
            corpo.add(p, g);
            posto++;
        }
        JPanel pu = scheda(TESTO_USCITA);
        uscita = new JTextArea(10, 40);
        uscita.setEditable(false);
        uscita.setFont(new java.awt.Font(java.awt.Font.MONOSPACED, java.awt.Font.PLAIN, 13));
        uscita.getAccessibleContext().setAccessibleName(TESTO_USCITA);
        java.awt.GridBagConstraints gu = riga(0);
        gu.fill = java.awt.GridBagConstraints.BOTH; gu.weighty = 1;
        pu.add(new JScrollPane(uscita), gu);
        labErrore = etichetta(" ", true);
        labErrore.setForeground(ROSSO);
        pu.add(labErrore, riga(1));
        java.awt.GridBagConstraints g = new java.awt.GridBagConstraints();
        g.gridx = 0; g.gridy = 2 + (posto - 1 + colonne) / colonne; g.gridwidth = colonne; g.weightx = 1; g.weighty = 1;
        g.fill = java.awt.GridBagConstraints.BOTH; g.insets = new java.awt.Insets(4, 4, 4, 4);
        corpo.add(pu, g);
        JScrollPane sc = new JScrollPane(corpo);
        sc.getVerticalScrollBar().setUnitIncrement(16);
        fr.setContentPane(sc);
        fr.setSize(LARGHEZZA, ALTEZZA);
        fr.setLocationRelativeTo(null);
        return fr;
    }

    public static void main(String[] args) throws Exception {
        if (java.awt.GraphicsEnvironment.isHeadless()) {
            System.err.println("Per aprire la finestra serve uno schermo (questo computer è senza interfaccia grafica).");
            System.exit(1);
        }
        if (args.length == 2 && args[0].equals("--prova")) {
            prova(java.nio.file.Files.readAllLines(java.nio.file.Path.of(args[1]), java.nio.charset.StandardCharsets.UTF_8));
            return;
        }
        SwingUtilities.invokeLater(() -> costruisci().setVisible(true));
    }

    static String jsonStr(String s) {
        if (s == null) return "null";
        StringBuilder b = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\') b.append('\\').append(c);
            else if (c == '\n') b.append("\\n");
            else if (c < 32) b.append(String.format("\\u%04x", (int) c));
            else b.append(c);
        }
        return b.append('"').toString();
    }

    /** prova della finestra vera: «metti<TAB>controllo<TAB>valore» e «premi<TAB>pulsante», un'azione per riga */
    static void prova(List<String> righe) throws Exception {
        StringBuilder out = new StringBuilder("{");
        SwingUtilities.invokeAndWait(() -> costruisci().setVisible(true));
        for (String r : righe) {
            String[] p = r.split("\t", 3);
            if (p.length == 3 && p[0].equals("metti")) {
                SwingUtilities.invokeAndWait(() -> METTI.get(p[1]).accept(p[2].replace("\\n", "\n")));
            } else if (p.length >= 2 && p[0].equals("premi")) {
                SwingUtilities.invokeAndWait(() -> {
                    PULSANTI.get(p[1]).doClick();
                    if (out.length() > 1) out.append(",");
                    JLabel ris = p[1].startsWith("f:") ? RISULTATI.get(p[1].substring(2)) : null;
                    out.append(jsonStr(p[1])).append(":{\"uscita\":").append(jsonStr(uscita.getText()))
                        .append(",\"errore\":").append(jsonStr(labErrore.getText().trim()))
                        .append(",\"risultato\":").append(ris == null ? "null" : jsonStr(ris.getText())).append("}");
                });
            }
        }
        new java.io.PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), true, java.nio.charset.StandardCharsets.UTF_8).println(out.append("}"));
        System.exit(0);
    }
"##;

/// Il file `<classe>Gui.java` con l'interfaccia, il programma e la sua libreria.
pub fn file(sp: &Spec, m: &Module, info: &Info, class: &str, src_name: &str) -> Result<String, String> {
    let gui = format!("{class}Gui");
    let lib_class = format!("{class}Libreria");
    let (mut imports, prog, prog_in) = java_of(info, m, class, &gui)?;
    let lib_m = gui::library(m);
    let (imp2, lib, lib_in) = java_of(info, &lib_m, &lib_class, &gui)?;
    for i in imp2 {
        if !imports.contains(&i) {
            imports.push(i);
        }
    }
    if !imports.contains(&"import java.util.*;".to_string()) {
        imports.insert(0, "import java.util.*;".into());
    }
    imports.push("import javax.swing.*;".into());
    let opt = Options::default();
    let mut g = gen_java::Gen::new(info, &opt, &lib_class);
    let campi: Vec<String> = sp
        .fields
        .iter()
        .map(|f| {
            let nota = if f.repeat {
                "Il programma chiede questo valore più volte: scrivine uno per riga.".to_string()
            } else {
                match f.kind.as_str() {
                    "checkbox" => format!(
                        "Spuntata: «{}», non spuntata: «{}»",
                        f.options.first().cloned().unwrap_or_default(),
                        f.options.get(1).cloned().unwrap_or_default()
                    ),
                    "date" => "Formato: AAAA-MM-GG".into(),
                    "time" => "Formato: HH:MM".into(),
                    _ => String::new(),
                }
            };
            format!(
                "        new Campo({}, {}, {}, {}, {}, {}, {}),",
                js(&f.id),
                js(&f.label),
                js(&f.kind),
                f.prompt.as_deref().map(js).unwrap_or("null".into()),
                f.repeat,
                jarr(&f.options),
                js(&nota)
            )
        })
        .collect();
    let mut funzioni = Vec::new();
    let mut casi = Vec::new();
    for f in sp.funcs.iter().filter(|f| f.show) {
        let pars: Vec<String> = f
            .params
            .iter()
            .map(|p| {
                format!(
                    "new Parametro({}, {}, {}, {}, {}, {}, {})",
                    js(&p.name),
                    js(&p.label),
                    js(&p.kind),
                    js(gui::elem_code(&p.ty)),
                    jarr(&p.options),
                    js(&p.default),
                    js(if p.kind == "list" { "Lista: un elemento per riga" } else { "" })
                )
            })
            .collect();
        funzioni.push(format!(
            "        new Funzione({}, {}, {}, {}, {}, new Parametro[] {{\n            {}}}),",
            js(&f.name),
            js(&f.label),
            js(&f.button),
            js(&f.doc),
            !matches!(f.ret, Ty::None),
            pars.join(",\n            ")
        ));
        let args: Vec<String> = f
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| format!("({}) a[{i}]", jty(&p.ty)))
            .collect();
        let call = format!("{lib_class}.{}({})", g.id(&f.name), args.join(", "));
        casi.push(if matches!(f.ret, Ty::None) {
            format!("            case {}: {call}; return null;", js(&f.name))
        } else {
            format!("            case {}: return {call};", js(&f.name))
        });
    }
    let hooks = format!(
        "    /** collega input() del programma e della libreria ai campi */\n    static void preparaIngressi(java.util.function.UnaryOperator<String> h, boolean programma) {{\n{}{}    }}\n",
        if prog_in { format!("        if (programma) {class}.Py.HOOK = h;\n") } else { String::new() },
        if lib_in { format!("        if (!programma) {lib_class}.Py.HOOK = h;\n") } else { String::new() }
    );
    Ok(format!(
        "{imports}\n\n/**\n * Interfaccia grafica di «{src}», convertito in Java, generata da LoneCode.\n * Contiene: l'interfaccia (questa classe), il programma convertito ({class}) e la sua\n * libreria ({lib_class}: solo funzioni e variabili semplici, per i pulsanti).\n * Avvio: java {gui}.java (serve Java 17 o più recente).\n */\npublic class {gui} {{\n    // ---- aspetto (scelto nel progettista di LoneCode) ----\n    static final String TITOLO = {title};\n    static final int LARGHEZZA = {w}, ALTEZZA = {h};\n    static final java.awt.Color SFONDO = java.awt.Color.decode({bg}), TESTO = java.awt.Color.decode({fg}), ACCENTO = java.awt.Color.decode({ac});\n    static final java.awt.Color ROSSO = new java.awt.Color(0xc6, 0x28, 0x28);\n    static final boolean DUE_COLONNE = {due}, MOSTRA_PROGRAMMA = {mostra};\n    static final String TESTO_ESEGUI = {run}, TESTO_USCITA = {out};\n\n    static final class Campo {{\n        final String id, etichetta, tipo, domanda, nota;\n        final boolean ripeti;\n        final String[] opzioni;\n        Campo(String id, String etichetta, String tipo, String domanda, boolean ripeti, String[] opzioni, String nota) {{\n            this.id = id; this.etichetta = etichetta; this.tipo = tipo; this.domanda = domanda; this.ripeti = ripeti; this.opzioni = opzioni; this.nota = nota;\n        }}\n    }}\n    static final class Parametro {{\n        final String nome, etichetta, tipo, elem, iniziale, nota;\n        final String[] opzioni;\n        Parametro(String nome, String etichetta, String tipo, String elem, String[] opzioni, String iniziale, String nota) {{\n            this.nome = nome; this.etichetta = etichetta; this.tipo = tipo; this.elem = elem; this.opzioni = opzioni; this.iniziale = iniziale; this.nota = nota;\n        }}\n    }}\n    static final class Funzione {{\n        final String nome, etichetta, pulsante, doc;\n        final boolean restituisce;\n        final Parametro[] parametri;\n        Funzione(String nome, String etichetta, String pulsante, String doc, boolean restituisce, Parametro[] parametri) {{\n            this.nome = nome; this.etichetta = etichetta; this.pulsante = pulsante; this.doc = doc; this.restituisce = restituisce; this.parametri = parametri;\n        }}\n    }}\n\n    // ---- collegamenti: un campo per ogni input() (si riconosce dalla domanda) ----\n    static final Campo[] CAMPI = {{\n{campi}\n    }};\n\n    // ---- funzioni del programma collegate ai pulsanti ----\n    static final Funzione[] FUNZIONI = {{\n{funzioni}\n    }};\n\n    static final Runnable PROGRAMMA = () -> {class}.main(new String[0]);\n    static final Runnable LIBRERIA = () -> {lib_class}.main(new String[0]);\n\n{hooks}\n    @SuppressWarnings(\"unchecked\")\n    static Object invoca(String nome, Object[] a) {{\n        switch (nome) {{\n{casi}\n            default: throw new IllegalArgumentException(\"funzione sconosciuta: \" + nome);\n        }}\n    }}\n{RUNTIME}}}\n\n// ======== programma convertito (lo stesso di {class}.java) ========\n{prog}\n\n// ======== libreria: le funzioni del programma senza la parte principale ========\n{lib}\n",
        imports = imports.join("\n"),
        src = src_name.replace("*/", "* /"),
        title = js(&sp.title),
        w = sp.width,
        h = sp.height,
        bg = js(&sp.bg),
        fg = js(&sp.fg),
        ac = js(&sp.accent),
        due = sp.layout == "due",
        mostra = sp.run_show,
        run = js(&sp.run_label),
        out = js(&sp.out_label),
        campi = campi.join("\n"),
        funzioni = funzioni.join("\n"),
        casi = casi.join("\n"),
    ))
}
