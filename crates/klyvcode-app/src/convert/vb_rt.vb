' ---- supporto aggiunto da KlyvCode: riproduce il comportamento di Python in Visual Basic ----
' (stampa dei valori come Python, liste con indici negativi, dizionari con l'ordine di
' inserimento, errori con i nomi di Python). Serve .NET 8 o più recente.

''' <summary>Errore di Python (ValueError, IndexError…) con il nome del tipo e la sua famiglia.</summary>
Public Class PyExc
    Inherits Exception
    Public ReadOnly Kind As String
    Public Sub New(kind As String, msg As String)
        MyBase.New(msg)
        Me.Kind = kind
    End Sub
    Public Shared ReadOnly Parents As New Dictionary(Of String, String) From {
        {"ValueError", "Exception"}, {"ZeroDivisionError", "ArithmeticError"}, {"OverflowError", "ArithmeticError"},
        {"ArithmeticError", "Exception"}, {"IndexError", "LookupError"}, {"KeyError", "LookupError"},
        {"LookupError", "Exception"}, {"TypeError", "Exception"}, {"RuntimeError", "Exception"},
        {"EOFError", "Exception"}, {"AssertionError", "Exception"}, {"AttributeError", "Exception"}}
    Public Function IsA(name As String) As Boolean
        Dim t As String = Kind
        While t IsNot Nothing
            If t = name Then Return True
            Dim b As String = Nothing
            t = If(Parents.TryGetValue(t, b), b, Nothing)
        End While
        Return name = "Exception"
    End Function
    Public Overrides Function ToString() As String
        Return Message
    End Function
End Class

''' <summary>sys.exit nell'interfaccia grafica: ferma il calcolo, non la finestra</summary>
Public Class PyQuit
    Inherits Exception
    Public ReadOnly Code As Integer
    Public Sub New(code As Integer)
        MyBase.New("exit")
        Me.Code = code
    End Sub
End Class

Public Interface IPyDict
    ReadOnly Property Count As Integer
    Function Pairs() As List(Of KeyValuePair(Of Object, Object))
End Interface

''' <summary>Dizionario con l'ordine di inserimento, come in Python.</summary>
Public Class PyDict(Of K, V)
    Implements IPyDict
    Private ReadOnly ks As New List(Of K)
    Private ReadOnly map As New Dictionary(Of K, V)
    Public ReadOnly Property Count As Integer Implements IPyDict.Count
        Get
            Return ks.Count
        End Get
    End Property
    Default Public Property Item(key As K) As V
        Get
            Dim v As V = Nothing
            If map.TryGetValue(key, v) Then Return v
            Throw New PyExc("KeyError", Py.Repr(key))
        End Get
        Set(value As V)
            If Not map.ContainsKey(key) Then ks.Add(key)
            map(key) = value
        End Set
    End Property
    Public Function WithKV(key As K, value As V) As PyDict(Of K, V)
        Me(key) = value
        Return Me
    End Function
    Public Function GetOr(key As K, def As V) As V
        Dim v As V = Nothing
        Return If(map.TryGetValue(key, v), v, def)
    End Function
    Public Function ContainsKey(key As K) As Boolean
        Return map.ContainsKey(key)
    End Function
    Public Function Keys() As List(Of K)
        Return New List(Of K)(ks)
    End Function
    Public Function Values() As List(Of V)
        Return ks.Select(Function(x) map(x)).ToList()
    End Function
    Public Function Items() As List(Of KeyValuePair(Of K, V))
        Return ks.Select(Function(x) New KeyValuePair(Of K, V)(x, map(x))).ToList()
    End Function
    Public Function Pop(key As K) As V
        Dim v As V = Me(key)
        map.Remove(key)
        ks.Remove(key)
        Return v
    End Function
    Public Sub Clear()
        ks.Clear()
        map.Clear()
    End Sub
    Public Sub Update(o As PyDict(Of K, V))
        For Each p As KeyValuePair(Of K, V) In o.Items()
            Me(p.Key) = p.Value
        Next
    End Sub
    Public Function Pairs() As List(Of KeyValuePair(Of Object, Object)) Implements IPyDict.Pairs
        Return ks.Select(Function(x) New KeyValuePair(Of Object, Object)(x, map(x))).ToList()
    End Function
    Public Overrides Function ToString() As String
        Return Py.Repr(Me)
    End Function
End Class

Public Module Py
    Private ReadOnly Inv As System.Globalization.CultureInfo = System.Globalization.CultureInfo.InvariantCulture

    Public Sub Init()
        ' i numeri decimali si scrivono con il punto, come in Python, su ogni PC
        System.Globalization.CultureInfo.DefaultThreadCurrentCulture = Inv
        System.Globalization.CultureInfo.CurrentCulture = Inv
        Console.OutputEncoding = New System.Text.UTF8Encoding(False)
        Console.SetOut(New IO.StreamWriter(Console.OpenStandardOutput(), New System.Text.UTF8Encoding(False)) With {.AutoFlush = False})
    End Sub
    Public Sub AddExc(c As String, b As String)
        PyExc.Parents(c) = b
    End Sub
    ''' <summary>errori di .NET → errori come quelli di Python</summary>
    Public Function Exc(e As Exception) As PyExc
        If TypeOf e Is PyExc Then Return DirectCast(e, PyExc)
        If TypeOf e Is DivideByZeroException Then Return New PyExc("ZeroDivisionError", "integer division or modulo by zero")
        If TypeOf e Is OverflowException Then Return New PyExc("OverflowError", "risultato troppo grande per un intero di Visual Basic (64 bit)")
        If TypeOf e Is ArgumentOutOfRangeException OrElse TypeOf e Is IndexOutOfRangeException Then Return New PyExc("IndexError", "list index out of range")
        If TypeOf e Is KeyNotFoundException Then Return New PyExc("KeyError", e.Message)
        If TypeOf e Is NullReferenceException Then Return New PyExc("AttributeError", "'NoneType' object has no attribute")
        If TypeOf e Is InvalidCastException OrElse TypeOf e Is FormatException Then Return New PyExc("ValueError", e.Message)
        Return New PyExc("RuntimeError", e.Message)
    End Function
    ''' <summary>errore non gestito: si scrive come Python e il programma esce con 1</summary>
    Public Sub Top(e As Exception)
        Dim p = Exc(e)
        Console.Out.Flush()
        Console.Error.WriteLine("Traceback (most recent call last):")
        Console.Error.WriteLine(p.Kind & ": " & p.Message)
        Environment.Exit(1)
    End Sub
    ''' <summary>nell'interfaccia grafica: input() prende il valore dai campi, sys.exit ferma solo il calcolo</summary>
    Public InputHook As Func(Of String, String)
    Public Gui As Boolean
    Public Sub Quit(code As Long)
        If Gui Then Throw New PyQuit(CInt(code))
        Console.Out.Flush()
        Environment.Exit(CInt(code))
    End Sub
    Public Sub Print(s As String)
        Console.Out.Write(s)
    End Sub
    Public Sub Discard(x As Object)
    End Sub
    Public Function Input(prompt As String) As String
        Console.Out.Write(prompt)
        If InputHook IsNot Nothing Then
            Dim v As String = InputHook(prompt)
            Console.Out.Write(v & vbLf)
            Return v
        End If
        Console.Out.Flush()
        Dim l = Console.ReadLine()
        If l Is Nothing Then Throw New PyExc("EOFError", "EOF when reading a line")
        Return l
    End Function

    ' ------------------------------------------------------------ testo dei valori

    ''' <summary>numero decimale scritto come in Python (2.0, 1e+16, 1.5e-05)</summary>
    Public Function Fstr(x As Double) As String
        If Double.IsNaN(x) Then Return "nan"
        If Double.IsInfinity(x) Then Return If(x > 0, "inf", "-inf")
        If x = 0 Then Return If(Double.IsNegative(x), "-0.0", "0.0")
        Dim r As String = x.ToString("E16", Inv)
        For p As Integer = 0 To 16
            Dim t As String = x.ToString("E" & p, Inv)
            If Double.Parse(t, Inv) = x Then
                r = t
                Exit For
            End If
        Next
        Dim neg As Boolean = r(0) = "-"c
        If neg Then r = r.Substring(1)
        Dim ei As Integer = r.IndexOf("E"c)
        Dim dig As String = r.Substring(0, ei).Replace(".", "").TrimEnd("0"c)
        If dig = "" Then dig = "0"
        Dim e As Integer = Integer.Parse(r.Substring(ei + 1), Inv)
        Dim o As String
        If e >= 16 OrElse e < -4 Then
            o = dig.Substring(0, 1) & If(dig.Length > 1, "." & dig.Substring(1), "") & "e" & If(e < 0, "-", "+") & Math.Abs(e).ToString("00", Inv)
        ElseIf e < 0 Then
            o = "0." & New String("0"c, -e - 1) & dig
        ElseIf dig.Length > e + 1 Then
            o = dig.Substring(0, e + 1) & "." & dig.Substring(e + 1)
        Else
            o = dig & New String("0"c, e + 1 - dig.Length) & ".0"
        End If
        Return If(neg, "-", "") & o
    End Function
    Private Function ReprStr(v As String) As String
        Dim q As Char = If(v.Contains("'"c) AndAlso Not v.Contains(""""c), """"c, "'"c)
        Dim b As New System.Text.StringBuilder()
        b.Append(q)
        For Each c As Char In v
            Select Case c
                Case "\"c : b.Append("\\")
                Case ChrW(10) : b.Append("\n")
                Case ChrW(9) : b.Append("\t")
                Case ChrW(13) : b.Append("\r")
                Case "'"c
                    If q = "'"c Then b.Append("\'") Else b.Append(c)
                Case Else : b.Append(c)
            End Select
        Next
        Return b.Append(q).ToString()
    End Function
    Public Function Repr(x As Object) As String
        If x Is Nothing Then Return "None"
        If TypeOf x Is Boolean Then Return If(CBool(x), "True", "False")
        If TypeOf x Is Double Then Return Fstr(CDbl(x))
        If TypeOf x Is String Then Return ReprStr(CStr(x))
        If TypeOf x Is PyExc Then
            Dim e = DirectCast(x, PyExc)
            Return e.Kind & "(" & ReprStr(e.Message) & ")"
        End If
        If TypeOf x Is IPyDict Then
            Return "{" & String.Join(", ", DirectCast(x, IPyDict).Pairs().Select(Function(p) Repr(p.Key) & ": " & Repr(p.Value))) & "}"
        End If
        If TypeOf x Is System.Collections.IList Then
            Return "[" & String.Join(", ", DirectCast(x, System.Collections.IList).Cast(Of Object)().Select(Function(y) Repr(y))) & "]"
        End If
        Return x.ToString()
    End Function
    Public Function Str(x As Object) As String
        If TypeOf x Is String Then Return CStr(x)
        If TypeOf x Is PyExc Then Return DirectCast(x, PyExc).Message
        Return Repr(x)
    End Function
    Public Function Eq(a As Object, b As Object) As Boolean
        If TypeOf a Is System.Collections.IList AndAlso TypeOf b Is System.Collections.IList Then
            Dim x = DirectCast(a, System.Collections.IList), y = DirectCast(b, System.Collections.IList)
            If x.Count <> y.Count Then Return False
            For i As Integer = 0 To x.Count - 1
                If Not Eq(x(i), y(i)) Then Return False
            Next
            Return True
        End If
        If TypeOf a Is IPyDict AndAlso TypeOf b Is IPyDict Then
            Dim p = DirectCast(a, IPyDict), q = DirectCast(b, IPyDict)
            If p.Count <> q.Count Then Return False
            Dim m = q.Pairs()
            For Each kv As KeyValuePair(Of Object, Object) In p.Pairs()
                If Not m.Any(Function(t) Eq(t.Key, kv.Key) AndAlso Eq(t.Value, kv.Value)) Then Return False
            Next
            Return True
        End If
        If TypeOf a Is Long AndAlso TypeOf b Is Double Then Return CLng(a) = CDbl(b)
        If TypeOf a Is Double AndAlso TypeOf b Is Long Then Return CDbl(a) = CLng(b)
        Return Object.Equals(a, b)
    End Function
    Public Function Cmp(a As Object, b As Object) As Integer
        If (TypeOf a Is Long OrElse TypeOf a Is Double) AndAlso (TypeOf b Is Long OrElse TypeOf b Is Double) Then
            Dim x = Convert.ToDouble(a), y = Convert.ToDouble(b)
            If TypeOf a Is Long AndAlso TypeOf b Is Long Then Return CLng(a).CompareTo(CLng(b))
            Return If(x < y, -1, If(x > y, 1, 0))
        End If
        If TypeOf a Is Boolean AndAlso TypeOf b Is Boolean Then Return CBool(a).CompareTo(CBool(b))
        If TypeOf a Is String AndAlso TypeOf b Is String Then Return Math.Sign(String.CompareOrdinal(CStr(a), CStr(b)))
        If TypeOf a Is System.Collections.IList AndAlso TypeOf b Is System.Collections.IList Then
            Dim x = DirectCast(a, System.Collections.IList), y = DirectCast(b, System.Collections.IList)
            For i As Integer = 0 To Math.Min(x.Count, y.Count) - 1
                Dim c = Cmp(x(i), y(i))
                If c <> 0 Then Return c
            Next
            Return x.Count.CompareTo(y.Count)
        End If
        Throw New PyExc("TypeError", "'<' not supported between instances")
    End Function

    ''' <summary>formato delle f-string: [allineamento][0][larghezza][.decimali][f|d|s]</summary>
    Public Function Fmt(x As Object, spec As String) As String
        Dim al As Char = ChrW(0), kind As Char = ChrW(0)
        Dim zero As Boolean = False
        Dim w As Integer = 0, prec As Integer = -1, i As Integer = 0
        If i < spec.Length AndAlso "<>^".Contains(spec(i)) Then al = spec(i) : i += 1
        If i < spec.Length AndAlso spec(i) = "0"c Then zero = True : i += 1
        While i < spec.Length AndAlso Char.IsDigit(spec(i))
            w = w * 10 + AscW(spec(i)) - 48 : i += 1
        End While
        If i < spec.Length AndAlso spec(i) = "."c Then
            i += 1 : prec = 0
            While i < spec.Length AndAlso Char.IsDigit(spec(i))
                prec = prec * 10 + AscW(spec(i)) - 48 : i += 1
            End While
        End If
        If i < spec.Length Then kind = spec(i)
        Dim num As Boolean = TypeOf x Is Long OrElse TypeOf x Is Double
        Dim s As String
        If prec >= 0 OrElse kind = "f"c Then
            s = Fixed(Convert.ToDouble(x), If(prec < 0, 6, prec))
        Else
            s = Str(x)
        End If
        Dim n As Integer = CInt(Len(s))
        If n >= w Then Return s
        If zero AndAlso num AndAlso al = ChrW(0) Then
            If s.StartsWith("-") Then Return "-" & New String("0"c, w - n) & s.Substring(1)
            Return New String("0"c, w - n) & s
        End If
        If al = ChrW(0) Then al = If(num, ">"c, "<"c)
        If al = ">"c Then Return New String(" "c, w - n) & s
        If al = "<"c Then Return s & New String(" "c, w - n)
        Dim left As Integer = (w - n) \ 2
        Return New String(" "c, left) & s & New String(" "c, w - n - left)
    End Function
    ''' <summary>decimali fissi arrotondati come Python (sul valore esatto del numero)</summary>
    Private Function Fixed(f As Double, prec As Integer) As String
        If Double.IsNaN(f) Then Return "nan"
        If Double.IsInfinity(f) Then Return If(f > 0, "inf", "-inf")
        Dim bits As Long = BitConverter.DoubleToInt64Bits(f)
        Dim neg As Boolean = bits < 0
        Dim ex As Integer = CInt((bits >> 52) And &H7FFL)
        Dim man As Long = bits And &HFFFFFFFFFFFFFL
        If ex = 0 Then ex += 1 Else man = man Or (1L << 52)
        ex -= 1075
        Dim num = New System.Numerics.BigInteger(man) * System.Numerics.BigInteger.Pow(10, prec)
        Dim q As System.Numerics.BigInteger
        If ex >= 0 Then
            q = num << ex
        Else
            Dim den = System.Numerics.BigInteger.One << -ex
            Dim r As System.Numerics.BigInteger
            q = System.Numerics.BigInteger.DivRem(num, den, r)
            Dim twice = r * 2
            If twice > den OrElse (twice = den AndAlso Not q.IsEven) Then q += 1
        End If
        Dim s As String = q.ToString().PadLeft(prec + 1, "0"c)
        Dim res As String = If(prec > 0, s.Substring(0, s.Length - prec) & "." & s.Substring(s.Length - prec), s)
        Return If(neg, "-", "") & res
    End Function

    ' ------------------------------------------------------------ liste

    Private Function Pos(n As Integer, i As Long, what As String) As Integer
        Dim j As Long = If(i < 0, i + n, i)
        If j < 0 OrElse j >= n Then Throw New PyExc("IndexError", what)
        Return CInt(j)
    End Function
    Public Function Idx(Of T)(l As List(Of T), i As Long) As T
        Return l(Pos(l.Count, i, "list index out of range"))
    End Function
    Public Sub SetIdx(Of T)(l As List(Of T), i As Long, v As T)
        l(Pos(l.Count, i, "list assignment index out of range")) = v
    End Sub
    Public Function Pop(Of T)(l As List(Of T), Optional i As Long = -1) As T
        If l.Count = 0 Then Throw New PyExc("IndexError", "pop from empty list")
        Dim j = Pos(l.Count, i, "pop index out of range")
        Dim v As T = l(j)
        l.RemoveAt(j)
        Return v
    End Function
    Public Sub Insert(Of T)(l As List(Of T), i As Long, v As T)
        Dim j As Long = If(i < 0, Math.Max(0, i + l.Count), Math.Min(i, l.Count))
        l.Insert(CInt(j), v)
    End Sub
    Public Function Index(Of T)(l As List(Of T), x As T) As Long
        For i As Integer = 0 To l.Count - 1
            If Eq(l(i), x) Then Return i
        Next
        Throw New PyExc("ValueError", Repr(x) & " is not in list")
    End Function
    Public Function Count(Of T)(l As List(Of T), x As T) As Long
        Return Enumerable.Count(l, Function(y) Eq(y, x))
    End Function
    Public Function [In](Of T)(l As List(Of T), x As T) As Boolean
        Return l.Any(Function(y) Eq(y, x))
    End Function
    Public Sub Remove(Of T)(l As List(Of T), x As T)
        For i As Integer = 0 To l.Count - 1
            If Eq(l(i), x) Then
                l.RemoveAt(i)
                Return
            End If
        Next
        Throw New PyExc("ValueError", "list.remove(x): x not in list")
    End Sub
    Public Sub Extend(Of T)(l As List(Of T), o As List(Of T))
        l.AddRange(o.ToList())
    End Sub
    Private Sub SliceIdx(ByRef a As Long, ByRef b As Long, n As Integer)
        If a < 0 Then a += n
        If b < 0 Then b += n
        a = Math.Clamp(a, 0, n)
        b = Math.Clamp(b, 0, n)
        b = Math.Max(a, b)
    End Sub
    Public Function Slice(Of T)(l As List(Of T), a As Long, b As Long) As List(Of T)
        SliceIdx(a, b, l.Count)
        Return l.GetRange(CInt(a), CInt(b - a))
    End Function
    Public Function Concat(Of T)(a As List(Of T), b As List(Of T)) As List(Of T)
        Return a.Concat(b).ToList()
    End Function
    Public Function Repeat(Of T)(a As List(Of T), n As Long) As List(Of T)
        Dim r As New List(Of T)
        For i As Long = 1 To n
            r.AddRange(a)
        Next
        Return r
    End Function
    Public Iterator Function RangeIt(a As Long, b As Long, s As Long) As IEnumerable(Of Long)
        If s = 0 Then Throw New PyExc("ValueError", "range() arg 3 must not be zero")
        Dim i As Long = a
        While If(s > 0, i < b, i > b)
            Yield i
            i += s
        End While
    End Function
    Public Function Range(a As Long, b As Long, Optional s As Long = 1) As List(Of Long)
        Return RangeIt(a, b, s).ToList()
    End Function
    ''' <summary>ordinamento stabile, come Python</summary>
    Public Sub Sort(Of T)(l As List(Of T), Optional rev As Boolean = False)
        Dim c = Comparer(Of T).Create(Function(a, b) Cmp(a, b))
        Dim s = If(rev, l.OrderByDescending(Function(x) x, c).ToList(), l.OrderBy(Function(x) x, c).ToList())
        l.Clear()
        l.AddRange(s)
    End Sub
    Public Function Sorted(Of T)(l As List(Of T), Optional rev As Boolean = False) As List(Of T)
        Dim r As New List(Of T)(l)
        Sort(r, rev)
        Return r
    End Function
    Public Function Reversed(Of T)(l As List(Of T)) As List(Of T)
        Dim r As New List(Of T)(l)
        r.Reverse()
        Return r
    End Function
    Public Function Min(Of T)(l As List(Of T)) As T
        If l.Count = 0 Then Throw New PyExc("ValueError", "min() arg is an empty sequence")
        Dim m As T = l(0)
        For Each x As T In l
            If Cmp(x, m) < 0 Then m = x
        Next
        Return m
    End Function
    Public Function Max(Of T)(l As List(Of T)) As T
        If l.Count = 0 Then Throw New PyExc("ValueError", "max() arg is an empty sequence")
        Dim m As T = l(0)
        For Each x As T In l
            If Cmp(x, m) > 0 Then m = x
        Next
        Return m
    End Function
    Private rnd As New System.Random()
    Public Sub Seed(x As Long)
        rnd = New System.Random(CInt(x))
    End Sub
    Public Function RandomFloat() As Double
        Return rnd.NextDouble()
    End Function
    Public Function Randint(a As Long, b As Long) As Long
        If b < a Then Throw New PyExc("ValueError", "empty range for randint()")
        Return rnd.NextInt64(a, b + 1)
    End Function
    Public Function Choice(Of T)(l As List(Of T)) As T
        If l.Count = 0 Then Throw New PyExc("IndexError", "Cannot choose from an empty sequence")
        Return l(rnd.Next(l.Count))
    End Function

    ' ------------------------------------------------------------ testo (gli indici contano i caratteri)

    Private Function Cps(s As String) As Integer()
        Dim v As New List(Of Integer)
        Dim i As Integer = 0
        While i < s.Length
            v.Add(Char.ConvertToUtf32(s, i))
            i += If(Char.IsSurrogatePair(s, i), 2, 1)
        End While
        Return v.ToArray()
    End Function
    Public Function Len(s As String) As Long
        Return Cps(s).Length
    End Function
    Public Function CharAt(s As String, i As Long) As String
        Dim v = Cps(s)
        Return Char.ConvertFromUtf32(v(Pos(v.Length, i, "string index out of range")))
    End Function
    Public Function StrSlice(s As String, a As Long, b As Long) As String
        Dim v = Cps(s)
        SliceIdx(a, b, v.Length)
        Return String.Concat(v.Skip(CInt(a)).Take(CInt(b - a)).Select(Function(c) Char.ConvertFromUtf32(c)))
    End Function
    Public Function Chars(s As String) As List(Of String)
        Return Cps(s).Select(Function(c) Char.ConvertFromUtf32(c)).ToList()
    End Function
    Public Function Find(s As String, x As String) As Long
        Dim i As Integer = s.IndexOf(x, StringComparison.Ordinal)
        Return If(i < 0, -1, Len(s.Substring(0, i)))
    End Function
    Public Function SIndex(s As String, x As String) As Long
        Dim i As Long = Find(s, x)
        If i < 0 Then Throw New PyExc("ValueError", "substring not found")
        Return i
    End Function
    Public Function SCount(s As String, x As String) As Long
        If x.Length = 0 Then Return Len(s) + 1
        Dim n As Long = 0
        Dim i As Integer = s.IndexOf(x, StringComparison.Ordinal)
        While i >= 0
            n += 1
            i = s.IndexOf(x, i + x.Length, StringComparison.Ordinal)
        End While
        Return n
    End Function
    Public Function Split(s As String) As List(Of String)
        Return s.Split(CType(Nothing, Char()), StringSplitOptions.RemoveEmptyEntries).ToList()
    End Function
    Public Function Split(s As String, sep As String) As List(Of String)
        If sep.Length = 0 Then Throw New PyExc("ValueError", "empty separator")
        Return s.Split(sep).ToList()
    End Function
    Public Function Replace(s As String, a As String, b As String) As String
        If a.Length = 0 Then Return b & String.Join(b, Chars(s)) & If(s.Length > 0, b, "")
        Return s.Replace(a, b, StringComparison.Ordinal)
    End Function
    Public Function Repeat(s As String, n As Long) As String
        If n <= 0 Then Return ""
        Return String.Concat(Enumerable.Repeat(s, CInt(n)))
    End Function
    Public Function Strip(s As String, chars As String, how As Integer) As String
        Dim c As Char() = If(chars Is Nothing, Nothing, chars.ToCharArray())
        If how = 1 Then Return If(c Is Nothing, s.TrimStart(), s.TrimStart(c))
        If how = 2 Then Return If(c Is Nothing, s.TrimEnd(), s.TrimEnd(c))
        Return If(c Is Nothing, s.Trim(), s.Trim(c))
    End Function
    Public Function IsDigit(s As String) As Boolean
        Return s.Length > 0 AndAlso s.All(Function(c) Char.IsDigit(c))
    End Function
    Public Function IsAlpha(s As String) As Boolean
        Return s.Length > 0 AndAlso s.All(Function(c) Char.IsLetter(c))
    End Function
    Public Function IsSpace(s As String) As Boolean
        Return s.Length > 0 AndAlso s.All(Function(c) Char.IsWhiteSpace(c))
    End Function
    Public Function IsUpper(s As String) As Boolean
        Return s <> s.ToLowerInvariant() AndAlso s = s.ToUpperInvariant()
    End Function
    Public Function IsLower(s As String) As Boolean
        Return s <> s.ToUpperInvariant() AndAlso s = s.ToLowerInvariant()
    End Function
    Public Function Title(s As String) As String
        Dim b As New System.Text.StringBuilder()
        Dim prev As Boolean = False
        For Each c As Char In s
            b.Append(If(Char.IsLetter(c), If(prev, Char.ToLowerInvariant(c), Char.ToUpperInvariant(c)), c))
            prev = Char.IsLetter(c)
        Next
        Return b.ToString()
    End Function
    Public Function Capitalize(s As String) As String
        If s.Length = 0 Then Return s
        Return Char.ToUpperInvariant(s(0)) & s.Substring(1).ToLowerInvariant()
    End Function
    Public Function Ljust(s As String, w As Long) As String
        Return s & New String(" "c, CInt(Math.Max(0, w - Len(s))))
    End Function
    Public Function Rjust(s As String, w As Long) As String
        Return New String(" "c, CInt(Math.Max(0, w - Len(s)))) & s
    End Function
    Public Function Center(s As String, w As Long) As String
        Dim n As Long = Len(s)
        If n >= w Then Return s
        Dim t As Long = w - n, l As Long = t \ 2
        If t Mod 2 = 1 AndAlso w Mod 2 = 1 Then l += 1
        Return New String(" "c, CInt(l)) & s & New String(" "c, CInt(t - l))
    End Function
    Public Function Zfill(s As String, w As Long) As String
        Dim n As Long = Len(s)
        If n >= w Then Return s
        Dim z As New String("0"c, CInt(w - n))
        If s.StartsWith("-") OrElse s.StartsWith("+") Then Return s.Substring(0, 1) & z & s.Substring(1)
        Return z & s
    End Function
    Public Function Ord(s As String) As Long
        Return Char.ConvertToUtf32(s, 0)
    End Function
    Public Function Chr(c As Long) As String
        Return Char.ConvertFromUtf32(CInt(c))
    End Function

    ' ------------------------------------------------------------ numeri

    Public Function ToInt(s As String) As Long
        Dim t As String = s.Trim().Replace("_", "")
        If t.StartsWith("+") Then t = t.Substring(1)
        Dim d As String = t.TrimStart("-"c)
        If d.Length = 0 OrElse Not d.All(Function(c) c >= "0"c AndAlso c <= "9"c) Then
            Throw New PyExc("ValueError", "invalid literal for int() with base 10: " & ReprStr(s))
        End If
        Try
            Return Long.Parse(t, Inv)
        Catch ex As OverflowException
            Throw New PyExc("OverflowError", "numero intero troppo grande per Visual Basic: " & s)
        End Try
    End Function
    Public Function ToFloat(s As String) As Double
        Dim t As String = s.Trim().Replace("_", "").ToLowerInvariant()
        Dim u As String = t.TrimStart("+"c, "-"c)
        If u = "inf" OrElse u = "infinity" Then Return If(t.StartsWith("-"), Double.NegativeInfinity, Double.PositiveInfinity)
        If u = "nan" Then Return Double.NaN
        Dim v As Double
        If t.Length > 0 AndAlso t.All(Function(c) (c >= "0"c AndAlso c <= "9"c) OrElse ".+-e".Contains(c)) AndAlso
           Double.TryParse(t, System.Globalization.NumberStyles.Float, Inv, v) Then Return v
        Throw New PyExc("ValueError", "could not convert string to float: " & ReprStr(s))
    End Function
    Public Function Div(a As Double, b As Double) As Double
        If b = 0 Then Throw New PyExc("ZeroDivisionError", "division by zero")
        Return a / b
    End Function
    Public Function FloorDiv(a As Long, b As Long) As Long
        If b = 0 Then Throw New PyExc("ZeroDivisionError", "integer division or modulo by zero")
        Dim q As Long = a \ b
        Return If(a Mod b <> 0 AndAlso (a < 0) <> (b < 0), q - 1, q)
    End Function
    Public Function FloorDiv(a As Double, b As Double) As Double
        If b = 0 Then Throw New PyExc("ZeroDivisionError", "float floor division by zero")
        Return Math.Floor(a / b)
    End Function
    Public Function Modulo(a As Long, b As Long) As Long
        If b = 0 Then Throw New PyExc("ZeroDivisionError", "integer modulo by zero")
        Dim r As Long = a Mod b
        Return If(r <> 0 AndAlso (r < 0) <> (b < 0), r + b, r)
    End Function
    Public Function Modulo(a As Double, b As Double) As Double
        If b = 0 Then Throw New PyExc("ZeroDivisionError", "float modulo")
        Dim r As Double = a Mod b
        Return If(r <> 0 AndAlso (r < 0) <> (b < 0), r + b, r)
    End Function
    Public Function Ipow(b As Long, e As Long) As Long
        If e < 0 Then Throw New PyExc("ValueError", "esponente negativo tra interi: usa un decimale (2.0 ** -1)")
        Dim r As Long = 1
        For i As Long = 1 To e
            r *= b
        Next
        Return r
    End Function
    Public Function Round(x As Double) As Long
        Return CLng(Math.Round(x, MidpointRounding.ToEven))
    End Function
    Public Function Round(x As Double, n As Long) As Double
        If n > 15 OrElse Double.IsNaN(x) OrElse Double.IsInfinity(x) Then Return x
        Return Double.Parse(Fixed(x, CInt(Math.Max(0, n))), Inv)
    End Function
    Public Function Sqrt(x As Double) As Double
        If x < 0 Then Throw New PyExc("ValueError", "math domain error")
        Return Math.Sqrt(x)
    End Function
    Public Function Log(x As Double) As Double
        If x <= 0 Then Throw New PyExc("ValueError", "math domain error")
        Return Math.Log(x)
    End Function
    Public Function Gcd(a As Long, b As Long) As Long
        a = Math.Abs(a) : b = Math.Abs(b)
        While b <> 0
            Dim t = a Mod b
            a = b : b = t
        End While
        Return a
    End Function
    Public Function Trunc(x As Double) As Long
        Return CLng(Math.Truncate(x))
    End Function
End Module
