// ---- supporto aggiunto da KlyvCode: riproduce il comportamento di Python in C# ----
// (stampa dei valori come Python, liste con indici negativi, dizionari con l'ordine di
// inserimento, errori con i nomi di Python). Serve .NET 8 o più recente (con .NET 10: «dotnet run nome.cs»).

/// Errore di Python (ValueError, IndexError…) con il nome del tipo e la sua famiglia.
public class PyExc : Exception
{
    public readonly string Type;
    public PyExc(string type, string msg) : base(msg) { Type = type; }
    public static readonly Dictionary<string, string> Parents = new()
    {
        ["ValueError"] = "Exception", ["ZeroDivisionError"] = "ArithmeticError", ["OverflowError"] = "ArithmeticError",
        ["ArithmeticError"] = "Exception", ["IndexError"] = "LookupError", ["KeyError"] = "LookupError",
        ["LookupError"] = "Exception", ["TypeError"] = "Exception", ["RuntimeError"] = "Exception",
        ["EOFError"] = "Exception", ["AssertionError"] = "Exception", ["AttributeError"] = "Exception",
    };
    public bool Is(string name)
    {
        for (string? t = Type; t != null; t = Parents.TryGetValue(t, out var b) ? b : null)
            if (t == name) return true;
        return name == "Exception";
    }
    public override string ToString() => Message;
}

/// sys.exit nell'interfaccia grafica: ferma il calcolo, non la finestra
public class PyQuit : Exception
{
    public readonly int Code;
    public PyQuit(int code) : base("exit") { Code = code; }
}

/// Dizionario con l'ordine di inserimento, come in Python.
public class PyDict<K, V> : IPyDict where K : notnull
{
    readonly List<K> keys = new();
    readonly Dictionary<K, V> map = new();
    public int Count => keys.Count;
    public V this[K k]
    {
        get => map.TryGetValue(k, out var v) ? v : throw new PyExc("KeyError", Py.Repr(k));
        set { if (!map.ContainsKey(k)) keys.Add(k); map[k] = value; }
    }
    public PyDict<K, V> With(K k, V v) { this[k] = v; return this; }
    public V Get(K k, V def) => map.TryGetValue(k, out var v) ? v : def;
    public bool ContainsKey(K k) => map.ContainsKey(k);
    public List<K> Keys() => new(keys);
    public List<V> Values() => keys.Select(k => map[k]).ToList();
    public List<(K, V)> Items() => keys.Select(k => (k, map[k])).ToList();
    public V Pop(K k) { var v = this[k]; map.Remove(k); keys.Remove(k); return v; }
    public void Clear() { keys.Clear(); map.Clear(); }
    public void Update(PyDict<K, V> o) { foreach (var (k, v) in o.Items()) this[k] = v; }
    public IEnumerable<(object?, object?)> Pairs() => keys.Select(k => ((object?)k, (object?)map[k]));
    public override string ToString() => Py.Repr(this);
}
public interface IPyDict { int Count { get; } IEnumerable<(object?, object?)> Pairs(); }

public static class Py
{
    public static void Init()
    {
        // i numeri decimali si scrivono con il punto, come in Python, su ogni PC
        System.Globalization.CultureInfo.DefaultThreadCurrentCulture = System.Globalization.CultureInfo.InvariantCulture;
        System.Globalization.CultureInfo.CurrentCulture = System.Globalization.CultureInfo.InvariantCulture;
        Console.OutputEncoding = new System.Text.UTF8Encoding(false);
        Console.SetOut(new StreamWriter(Console.OpenStandardOutput(), new System.Text.UTF8Encoding(false)) { AutoFlush = false });
    }
    public static void AddExc(string c, string b) => PyExc.Parents[c] = b;
    /// errori di .NET → errori come quelli di Python
    public static PyExc Exc(Exception e) => e switch
    {
        PyExc p => p,
        DivideByZeroException => new PyExc("ZeroDivisionError", "integer division or modulo by zero"),
        OverflowException => new PyExc("OverflowError", "risultato troppo grande per un intero di C# (64 bit)"),
        ArgumentOutOfRangeException or IndexOutOfRangeException => new PyExc("IndexError", "list index out of range"),
        KeyNotFoundException => new PyExc("KeyError", e.Message),
        NullReferenceException => new PyExc("AttributeError", "'NoneType' object has no attribute"),
        FormatException => new PyExc("ValueError", e.Message),
        _ => new PyExc("RuntimeError", e.Message),
    };
    /// errore non gestito: si scrive come Python e il programma esce con 1
    public static void Top(Exception e)
    {
        var p = Exc(e);
        Console.Out.Flush();
        Console.Error.WriteLine("Traceback (most recent call last):");
        Console.Error.WriteLine(p.Type + ": " + p.Message);
        Environment.Exit(1);
    }
    /// nell'interfaccia grafica: input() prende il valore dai campi, sys.exit ferma solo il calcolo
    public static Func<string, string>? InputHook;
    public static bool Gui;
    public static void Exit(long code)
    {
        if (Gui) throw new PyQuit((int)code);
        Console.Out.Flush();
        Environment.Exit((int)code);
    }
    public static void Print(string s) => Console.Out.Write(s);
    public static string Input(string prompt)
    {
        Console.Out.Write(prompt);
        if (InputHook != null)
        {
            string v = InputHook(prompt);
            Console.Out.Write(v + "\n");
            return v;
        }
        Console.Out.Flush();
        return Console.ReadLine() ?? throw new PyExc("EOFError", "EOF when reading a line");
    }

    // ------------------------------------------------------------ testo dei valori

    /// numero decimale scritto come in Python (2.0, 1e+16, 1.5e-05)
    public static string Fstr(double x)
    {
        if (double.IsNaN(x)) return "nan";
        if (double.IsInfinity(x)) return x > 0 ? "inf" : "-inf";
        if (x == 0) return double.IsNegative(x) ? "-0.0" : "0.0";
        string r = x.ToString("E16", System.Globalization.CultureInfo.InvariantCulture);
        // le cifre più brevi che ridanno lo stesso numero
        for (int p = 0; p <= 16; p++)
        {
            string t = x.ToString("E" + p, System.Globalization.CultureInfo.InvariantCulture);
            if (double.Parse(t, System.Globalization.CultureInfo.InvariantCulture) == x) { r = t; break; }
        }
        bool neg = r[0] == '-';
        if (neg) r = r.Substring(1);
        int ei = r.IndexOf('E');
        string dig = r.Substring(0, ei).Replace(".", "").TrimEnd('0');
        if (dig == "") dig = "0";
        int e = int.Parse(r.Substring(ei + 1), System.Globalization.CultureInfo.InvariantCulture);
        string o;
        if (e >= 16 || e < -4)
            o = dig.Substring(0, 1) + (dig.Length > 1 ? "." + dig.Substring(1) : "") + "e" + (e < 0 ? "-" : "+") + Math.Abs(e).ToString("00");
        else if (e < 0)
            o = "0." + new string('0', -e - 1) + dig;
        else if (dig.Length > e + 1)
            o = dig.Substring(0, e + 1) + "." + dig.Substring(e + 1);
        else
            o = dig + new string('0', e + 1 - dig.Length) + ".0";
        return (neg ? "-" : "") + o;
    }
    static string ReprStr(string v)
    {
        char q = v.Contains('\'') && !v.Contains('"') ? '"' : '\'';
        var b = new System.Text.StringBuilder().Append(q);
        foreach (char c in v)
            b.Append(c switch { '\\' => "\\\\", '\n' => "\\n", '\t' => "\\t", '\r' => "\\r", '\'' when q == '\'' => "\\'", _ => c.ToString() });
        return b.Append(q).ToString();
    }
    public static string Repr(object? x) => x switch
    {
        null => "None",
        bool b => b ? "True" : "False",
        double d => Fstr(d),
        string s => ReprStr(s),
        PyExc e => e.Type + "(" + ReprStr(e.Message) + ")",
        IPyDict d => "{" + string.Join(", ", d.Pairs().Select(p => Repr(p.Item1) + ": " + Repr(p.Item2))) + "}",
        System.Collections.IList l => "[" + string.Join(", ", l.Cast<object?>().Select(Repr)) + "]",
        _ => x.ToString() ?? "",
    };
    public static string Str(object? x) => x switch
    {
        string s => s,
        PyExc e => e.Message,
        _ => Repr(x),
    };
    public static bool Eq(object? a, object? b)
    {
        if (a is System.Collections.IList x && b is System.Collections.IList y)
        {
            if (x.Count != y.Count) return false;
            for (int j = 0; j < x.Count; j++) if (!Eq(x[j], y[j])) return false;
            return true;
        }
        if (a is IPyDict p && b is IPyDict q)
        {
            if (p.Count != q.Count) return false;
            var m = q.Pairs().ToList();
            foreach (var (k, v) in p.Pairs())
                if (!m.Any(t => Eq(t.Item1, k) && Eq(t.Item2, v))) return false;
            return true;
        }
        if (a is long i && b is double d) return i == d;
        if (a is double d2 && b is long i2) return d2 == i2;
        return Equals(a, b);
    }
    public static int Cmp(object? a, object? b)
    {
        switch (a, b)
        {
            case (long x, long y): return x.CompareTo(y);
            case (double x, double y): return x < y ? -1 : x > y ? 1 : 0;
            case (long x, double y): return ((double)x).CompareTo(y);
            case (double x, long y): return x.CompareTo((double)y);
            case (bool x, bool y): return x.CompareTo(y);
            case (string x, string y): return string.CompareOrdinal(x, y) switch { < 0 => -1, > 0 => 1, _ => 0 };
            case (System.Collections.IList x, System.Collections.IList y):
                for (int i = 0; i < x.Count && i < y.Count; i++) { int c = Cmp(x[i], y[i]); if (c != 0) return c; }
                return x.Count.CompareTo(y.Count);
        }
        throw new PyExc("TypeError", "'<' not supported between instances");
    }

    /// formato delle f-string: [allineamento][0][larghezza][.decimali][f|d|s]
    public static string Fmt(object? x, string spec)
    {
        char al = '\0', kind = '\0';
        bool zero = false;
        int w = 0, prec = -1, i = 0;
        if (i < spec.Length && "<>^".Contains(spec[i])) al = spec[i++];
        if (i < spec.Length && spec[i] == '0') { zero = true; i++; }
        while (i < spec.Length && char.IsDigit(spec[i])) w = w * 10 + (spec[i++] - '0');
        if (i < spec.Length && spec[i] == '.') { i++; prec = 0; while (i < spec.Length && char.IsDigit(spec[i])) prec = prec * 10 + (spec[i++] - '0'); }
        if (i < spec.Length) kind = spec[i];
        bool num = x is long || x is double;
        string s;
        if (prec >= 0 || kind == 'f')
        {
            double f = x is long l ? l : (double)x!;
            s = Fixed(f, prec < 0 ? 6 : prec);
        }
        else s = Str(x);
        int n = (int)Len(s);
        if (n >= w) return s;
        if (zero && num && al == '\0')
            return s.StartsWith("-") ? "-" + new string('0', w - n) + s.Substring(1) : new string('0', w - n) + s;
        if (al == '\0') al = num ? '>' : '<';
        if (al == '>') return new string(' ', w - n) + s;
        if (al == '<') return s + new string(' ', w - n);
        int left = (w - n) / 2;
        return new string(' ', left) + s + new string(' ', w - n - left);
    }
    /// decimali fissi arrotondati come Python (sul valore esatto del numero)
    static string Fixed(double f, int prec)
    {
        if (double.IsNaN(f)) return "nan";
        if (double.IsInfinity(f)) return f > 0 ? "inf" : "-inf";
        var d = new System.Numerics.BigInteger(0);
        // valore esatto del double come frazione m / 2^k
        long bits = BitConverter.DoubleToInt64Bits(f);
        bool neg = bits < 0;
        int exp = (int)((bits >> 52) & 0x7FF);
        long man = bits & 0xFFFFFFFFFFFFFL;
        if (exp == 0) exp++; else man |= 1L << 52;
        exp -= 1075;
        var num = new System.Numerics.BigInteger(man) * System.Numerics.BigInteger.Pow(10, prec);
        System.Numerics.BigInteger q;
        if (exp >= 0) q = num << exp;
        else
        {
            var den = System.Numerics.BigInteger.One << -exp;
            q = System.Numerics.BigInteger.DivRem(num, den, out var rem);
            var twice = rem * 2;
            if (twice > den || (twice == den && !q.IsEven)) q += 1;
        }
        d = q;
        string s = d.ToString().PadLeft(prec + 1, '0');
        string r = prec > 0 ? s.Substring(0, s.Length - prec) + "." + s.Substring(s.Length - prec) : s;
        return (neg && d != 0 ? "-" : neg ? "-" : "") + r;
    }

    // ------------------------------------------------------------ liste

    static int Pos(int n, long i, string what)
    {
        long j = i < 0 ? i + n : i;
        if (j < 0 || j >= n) throw new PyExc("IndexError", what);
        return (int)j;
    }
    public static T Idx<T>(List<T> l, long i) => l[Pos(l.Count, i, "list index out of range")];
    public static void SetIdx<T>(List<T> l, long i, T v) => l[Pos(l.Count, i, "list assignment index out of range")] = v;
    public static List<T> L<T>(params T[] v) => new(v);
    public static T Pop<T>(List<T> l, long i = -1)
    {
        if (l.Count == 0) throw new PyExc("IndexError", "pop from empty list");
        int j = Pos(l.Count, i, "pop index out of range");
        T v = l[j];
        l.RemoveAt(j);
        return v;
    }
    public static void Insert<T>(List<T> l, long i, T v)
    {
        long j = i < 0 ? Math.Max(0, i + l.Count) : Math.Min(i, l.Count);
        l.Insert((int)j, v);
    }
    public static long Index<T>(List<T> l, T x)
    {
        for (int i = 0; i < l.Count; i++) if (Eq(l[i], x)) return i;
        throw new PyExc("ValueError", Repr(x) + " is not in list");
    }
    public static long Count<T>(List<T> l, T x) => Enumerable.Count(l, y => Eq(y, x));
    public static bool In<T>(List<T> l, T x) => l.Any(y => Eq(y, x));
    public static void Remove<T>(List<T> l, T x)
    {
        for (int i = 0; i < l.Count; i++) if (Eq(l[i], x)) { l.RemoveAt(i); return; }
        throw new PyExc("ValueError", "list.remove(x): x not in list");
    }
    public static void Extend<T>(List<T> l, List<T> o) => l.AddRange(o.ToList());
    static (int, int) SliceIdx(long a, long b, int n)
    {
        if (a < 0) a += n;
        if (b < 0) b += n;
        a = Math.Clamp(a, 0, n);
        b = Math.Clamp(b, 0, n);
        return ((int)a, (int)Math.Max(a, b));
    }
    public static List<T> Slice<T>(List<T> l, long a, long b) { var (i, j) = SliceIdx(a, b, l.Count); return l.GetRange(i, j - i); }
    public static List<T> Concat<T>(List<T> a, List<T> b) => a.Concat(b).ToList();
    public static List<T> Repeat<T>(List<T> a, long n) => Enumerable.Range(0, (int)Math.Max(0, n)).SelectMany(_ => a).ToList();
    public static IEnumerable<long> RangeIt(long a, long b, long s)
    {
        if (s == 0) throw new PyExc("ValueError", "range() arg 3 must not be zero");
        for (long i = a; s > 0 ? i < b : i > b; i += s) yield return i;
    }
    public static List<long> Range(long a, long b, long s = 1) => RangeIt(a, b, s).ToList();
    public static List<long> Range(long b) => RangeIt(0, b, 1).ToList();
    /// ordinamento stabile, come Python
    public static void Sort<T>(List<T> l, bool rev = false)
    {
        var s = rev ? l.OrderByDescending(x => x, Comparer<T>.Create((a, b) => Cmp(a, b))).ToList() : l.OrderBy(x => x, Comparer<T>.Create((a, b) => Cmp(a, b))).ToList();
        l.Clear();
        l.AddRange(s);
    }
    public static List<T> Sorted<T>(List<T> l, bool rev = false) { var r = new List<T>(l); Sort(r, rev); return r; }
    public static List<T> Reversed<T>(List<T> l) { var r = new List<T>(l); r.Reverse(); return r; }
    public static T Min<T>(List<T> l)
    {
        if (l.Count == 0) throw new PyExc("ValueError", "min() arg is an empty sequence");
        T m = l[0];
        foreach (var x in l) if (Cmp(x, m) < 0) m = x;
        return m;
    }
    public static T Max<T>(List<T> l)
    {
        if (l.Count == 0) throw new PyExc("ValueError", "max() arg is an empty sequence");
        T m = l[0];
        foreach (var x in l) if (Cmp(x, m) > 0) m = x;
        return m;
    }
    static System.Random rnd = new System.Random();
    public static void Seed(long x) => rnd = new System.Random((int)x);
    public static double Random() => rnd.NextDouble();
    public static long Randint(long a, long b)
    {
        if (b < a) throw new PyExc("ValueError", "empty range for randint()");
        return rnd.NextInt64(a, b + 1);
    }
    public static T Choice<T>(List<T> l)
    {
        if (l.Count == 0) throw new PyExc("IndexError", "Cannot choose from an empty sequence");
        return l[rnd.Next(l.Count)];
    }

    // ------------------------------------------------------------ testo (gli indici contano i caratteri)

    static int[] Cps(string s)
    {
        var v = new List<int>();
        for (int i = 0; i < s.Length; i += char.IsSurrogatePair(s, i) ? 2 : 1) v.Add(char.ConvertToUtf32(s, i));
        return v.ToArray();
    }
    static string FromCps(IEnumerable<int> v) => string.Concat(v.Select(char.ConvertFromUtf32));
    public static long Len(string s) => Cps(s).Length;
    public static string CharAt(string s, long i) { var v = Cps(s); return char.ConvertFromUtf32(v[Pos(v.Length, i, "string index out of range")]); }
    public static string StrSlice(string s, long a, long b) { var v = Cps(s); var (i, j) = SliceIdx(a, b, v.Length); return FromCps(v.Skip(i).Take(j - i)); }
    public static List<string> Chars(string s) => Cps(s).Select(char.ConvertFromUtf32).ToList();
    public static long Find(string s, string x) { int i = s.IndexOf(x, StringComparison.Ordinal); return i < 0 ? -1 : Len(s.Substring(0, i)); }
    public static long SIndex(string s, string x) { long i = Find(s, x); if (i < 0) throw new PyExc("ValueError", "substring not found"); return i; }
    public static long SCount(string s, string x)
    {
        if (x.Length == 0) return Len(s) + 1;
        long n = 0;
        for (int i = s.IndexOf(x, StringComparison.Ordinal); i >= 0; i = s.IndexOf(x, i + x.Length, StringComparison.Ordinal)) n++;
        return n;
    }
    public static List<string> Split(string s) => s.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries).ToList();
    public static List<string> Split(string s, string sep)
    {
        if (sep.Length == 0) throw new PyExc("ValueError", "empty separator");
        return s.Split(sep).ToList();
    }
    public static string Replace(string s, string a, string b) => a.Length == 0 ? b + string.Join(b, Chars(s)) + (s.Length > 0 ? b : "") : s.Replace(a, b, StringComparison.Ordinal);
    public static string Repeat(string s, long n) => n <= 0 ? "" : string.Concat(Enumerable.Repeat(s, (int)n));
    public static string Strip(string s, string? chars, int how)
    {
        char[]? c = chars?.ToCharArray();
        return how == 1 ? (c == null ? s.TrimStart() : s.TrimStart(c)) : how == 2 ? (c == null ? s.TrimEnd() : s.TrimEnd(c)) : (c == null ? s.Trim() : s.Trim(c));
    }
    public static bool IsDigit(string s) => s.Length > 0 && s.All(char.IsDigit);
    public static bool IsAlpha(string s) => s.Length > 0 && s.All(char.IsLetter);
    public static bool IsSpace(string s) => s.Length > 0 && s.All(char.IsWhiteSpace);
    public static bool IsUpper(string s) => s != s.ToLowerInvariant() && s == s.ToUpperInvariant();
    public static bool IsLower(string s) => s != s.ToUpperInvariant() && s == s.ToLowerInvariant();
    public static string Title(string s)
    {
        var b = new System.Text.StringBuilder();
        bool prev = false;
        foreach (char c in s) { b.Append(char.IsLetter(c) ? (prev ? char.ToLowerInvariant(c) : char.ToUpperInvariant(c)) : c); prev = char.IsLetter(c); }
        return b.ToString();
    }
    public static string Capitalize(string s) => s.Length == 0 ? s : char.ToUpperInvariant(s[0]) + s.Substring(1).ToLowerInvariant();
    public static string Ljust(string s, long w) => s + new string(' ', (int)Math.Max(0, w - Len(s)));
    public static string Rjust(string s, long w) => new string(' ', (int)Math.Max(0, w - Len(s))) + s;
    public static string Center(string s, long w)
    {
        long n = Len(s);
        if (n >= w) return s;
        long t = w - n, l = t / 2;
        if (t % 2 == 1 && w % 2 == 1) l++;
        return new string(' ', (int)l) + s + new string(' ', (int)(t - l));
    }
    public static string Zfill(string s, long w)
    {
        long n = Len(s);
        if (n >= w) return s;
        string z = new string('0', (int)(w - n));
        return s.StartsWith("-") || s.StartsWith("+") ? s.Substring(0, 1) + z + s.Substring(1) : z + s;
    }
    public static long Ord(string s) => char.ConvertToUtf32(s, 0);
    public static string Chr(long c) => char.ConvertFromUtf32((int)c);

    // ------------------------------------------------------------ numeri

    public static long Int(string s)
    {
        string t = s.Trim().Replace("_", "");
        if (t.StartsWith("+")) t = t.Substring(1);
        if (t.Length == 0 || !(t.TrimStart('-').All(char.IsAsciiDigit)) || t.TrimStart('-').Length == 0)
            throw new PyExc("ValueError", "invalid literal for int() with base 10: " + ReprStr(s));
        try { return long.Parse(t, System.Globalization.CultureInfo.InvariantCulture); }
        catch (OverflowException) { throw new PyExc("OverflowError", "numero intero troppo grande per C#: " + s); }
    }
    public static double Float(string s)
    {
        string t = s.Trim().Replace("_", "").ToLowerInvariant();
        string u = t.TrimStart('+', '-');
        if (u == "inf" || u == "infinity") return t.StartsWith("-") ? double.NegativeInfinity : double.PositiveInfinity;
        if (u == "nan") return double.NaN;
        if (t.Length > 0 && t.All(c => char.IsAsciiDigit(c) || ".+-e".Contains(c))
            && double.TryParse(t, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out double v)) return v;
        throw new PyExc("ValueError", "could not convert string to float: " + ReprStr(s));
    }
    public static double Div(double a, double b) => b == 0 ? throw new PyExc("ZeroDivisionError", "division by zero") : a / b;
    public static long FloorDiv(long a, long b)
    {
        if (b == 0) throw new PyExc("ZeroDivisionError", "integer division or modulo by zero");
        long q = a / b;
        return a % b != 0 && (a < 0) != (b < 0) ? q - 1 : q;
    }
    public static double FloorDiv(double a, double b) => b == 0 ? throw new PyExc("ZeroDivisionError", "float floor division by zero") : Math.Floor(a / b);
    public static long Mod(long a, long b)
    {
        if (b == 0) throw new PyExc("ZeroDivisionError", "integer modulo by zero");
        long r = a % b;
        return r != 0 && (r < 0) != (b < 0) ? r + b : r;
    }
    public static double Mod(double a, double b)
    {
        if (b == 0) throw new PyExc("ZeroDivisionError", "float modulo");
        double r = a % b;
        return r != 0 && (r < 0) != (b < 0) ? r + b : r;
    }
    public static long Ipow(long b, long e)
    {
        if (e < 0) throw new PyExc("ValueError", "esponente negativo tra interi: usa un decimale (2.0 ** -1)");
        long r = 1;
        for (long i = 0; i < e; i++) r = checked(r * b);
        return r;
    }
    public static long Round(double x) => (long)Math.Round(x, MidpointRounding.ToEven);
    public static double Round(double x, long n) => n > 15 || double.IsNaN(x) || double.IsInfinity(x) ? x : double.Parse(Fixed(x, (int)Math.Max(0, n)), System.Globalization.CultureInfo.InvariantCulture);
    public static double Sqrt(double x) => x < 0 ? throw new PyExc("ValueError", "math domain error") : Math.Sqrt(x);
    public static double Log(double x) => x <= 0 ? throw new PyExc("ValueError", "math domain error") : Math.Log(x);
    public static long Gcd(long a, long b) { a = Math.Abs(a); b = Math.Abs(b); while (b != 0) (a, b) = (b, a % b); return a; }
}
