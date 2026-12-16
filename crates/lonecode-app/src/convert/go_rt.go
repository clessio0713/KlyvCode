// ---- supporto aggiunto da KlyvCode: riproduce il comportamento di Python in Go ----
// (liste e dizionari condivisi come in Python, stampa dei valori, errori come eccezioni)

// PyExc è un'eccezione di Python (ValueError, IndexError, …): in Go viaggia con panic.
type PyExc struct {
	Type string
	Msg  string
}

func (e *PyExc) Error() string { return e.Msg }
func (e *PyExc) String() string { return e.Msg }

// classe base di ogni eccezione (le eccezioni del programma si aggiungono qui all'avvio)
var pyParents = map[string]string{"ValueError": "Exception", "ZeroDivisionError": "ArithmeticError", "OverflowError": "ArithmeticError",
	"ArithmeticError": "Exception", "IndexError": "LookupError", "KeyError": "LookupError", "LookupError": "Exception",
	"TypeError": "Exception", "RuntimeError": "Exception", "EOFError": "Exception", "AssertionError": "Exception"}

func (e *PyExc) Is(name string) bool {
	for t := e.Type; t != ""; t = pyParents[t] {
		if t == name {
			return true
		}
	}
	return name == "Exception"
}

func pyRaise(t, msg string) { panic(&PyExc{t, msg}) }

// errori di Go → eccezioni come quelle di Python
func pyCatch(r any) *PyExc {
	switch x := r.(type) {
	case *PyExc:
		return x
	case error:
		m := x.Error()
		switch {
		case strings.Contains(m, "index out of range"):
			return &PyExc{"IndexError", "list index out of range"}
		case strings.Contains(m, "divide by zero"):
			return &PyExc{"ZeroDivisionError", "integer division or modulo by zero"}
		}
		return &PyExc{"RuntimeError", m}
	}
	return &PyExc{"RuntimeError", fmt.Sprint(r)}
}

// errore non gestito: come Python, il messaggio va sull'errore standard e il programma esce con 1
func pyTop() {
	if r := recover(); r != nil {
		e := pyCatch(r)
		pyOut.Flush()
		fmt.Fprintln(os.Stderr, "Traceback (most recent call last):")
		fmt.Fprintln(os.Stderr, e.Type+": "+e.Msg)
		os.Exit(1)
	}
	pyOut.Flush()
}

var pyOut = bufio.NewWriter(os.Stdout)
var pyIn = bufio.NewReader(os.Stdin)

func pyPrint(s string) { pyOut.WriteString(s) }

func pyExit(code int) {
	pyOut.Flush()
	os.Exit(code)
}

// input() di Python
func pyInput(prompt string) string {
	pyOut.WriteString(prompt)
	pyOut.Flush()
	l, err := pyIn.ReadString('\n')
	if err != nil && l == "" {
		pyRaise("EOFError", "EOF when reading a line")
	}
	l = strings.TrimSuffix(l, "\n")
	return strings.TrimSuffix(l, "\r")
}

// ---------------------------------------------------------------- liste

type List[T any] struct{ a []T }

func NewList[T any](xs ...T) *List[T] { return &List[T]{append([]T{}, xs...)} }

func (l *List[T]) Len() int64 { return int64(len(l.a)) }
func (l *List[T]) pos(i int64, what string) int {
	n := int64(len(l.a))
	j := i
	if j < 0 {
		j += n
	}
	if j < 0 || j >= n {
		pyRaise("IndexError", what)
	}
	return int(j)
}
func (l *List[T]) Get(i int64) T     { return l.a[l.pos(i, "list index out of range")] }
func (l *List[T]) Set(i int64, v T)  { l.a[l.pos(i, "list assignment index out of range")] = v }
func (l *List[T]) Append(v T)        { l.a = append(l.a, v) }
func (l *List[T]) Extend(o *List[T]) { l.a = append(l.a, o.a...) }
func (l *List[T]) Clear()            { l.a = l.a[:0] }
func (l *List[T]) Copy() *List[T]    { return NewList(l.a...) }
func (l *List[T]) Insert(i int64, v T) {
	n := int64(len(l.a))
	if i < 0 {
		i += n
	}
	i = max(0, min(i, n))
	l.a = append(l.a, v)
	copy(l.a[i+1:], l.a[i:])
	l.a[i] = v
}
func (l *List[T]) Pop(i int64) T {
	if len(l.a) == 0 {
		pyRaise("IndexError", "pop from empty list")
	}
	j := l.pos(i, "pop index out of range")
	v := l.a[j]
	l.a = append(l.a[:j], l.a[j+1:]...)
	return v
}
func (l *List[T]) Index(x T) int64 {
	for i, y := range l.a {
		if pyEq(x, y) {
			return int64(i)
		}
	}
	pyRaise("ValueError", pyRepr(x)+" is not in list")
	return -1
}
func (l *List[T]) Count(x T) int64 {
	n := int64(0)
	for _, y := range l.a {
		if pyEq(x, y) {
			n++
		}
	}
	return n
}
func (l *List[T]) Remove(x T) {
	for i, y := range l.a {
		if pyEq(x, y) {
			l.a = append(l.a[:i], l.a[i+1:]...)
			return
		}
	}
	pyRaise("ValueError", "list.remove(x): x not in list")
}
func (l *List[T]) Contains(x T) bool {
	for _, y := range l.a {
		if pyEq(x, y) {
			return true
		}
	}
	return false
}
func (l *List[T]) Reverse() {
	for i, j := 0, len(l.a)-1; i < j; i, j = i+1, j-1 {
		l.a[i], l.a[j] = l.a[j], l.a[i]
	}
}
func (l *List[T]) Slice(a, b int64) *List[T] {
	i, j := pySliceIdx(a, b, int64(len(l.a)))
	return NewList(l.a[i:j]...)
}
func (l *List[T]) Repr() string {
	p := make([]string, len(l.a))
	for i, x := range l.a {
		p[i] = pyRepr(x)
	}
	return "[" + strings.Join(p, ", ") + "]"
}
func (l *List[T]) Eq(o any) bool {
	m, ok := o.(*List[T])
	if !ok || len(m.a) != len(l.a) {
		return false
	}
	for i := range l.a {
		if !pyEq(l.a[i], m.a[i]) {
			return false
		}
	}
	return true
}

func pySliceIdx(a, b, n int64) (int64, int64) {
	if a < 0 {
		a += n
	}
	if b < 0 {
		b += n
	}
	a = max(0, min(a, n))
	b = max(0, min(b, n))
	if b < a {
		b = a
	}
	return a, b
}

func pyConcat[T any](a, b *List[T]) *List[T] {
	r := NewList(a.a...)
	r.a = append(r.a, b.a...)
	return r
}

func pyRepeatList[T any](a *List[T], n int64) *List[T] {
	r := NewList[T]()
	for i := int64(0); i < n; i++ {
		r.a = append(r.a, a.a...)
	}
	return r
}

func pyRange(a, b, s int64) *List[int64] {
	if s == 0 {
		pyRaise("ValueError", "range() arg 3 must not be zero")
	}
	r := NewList[int64]()
	for i := a; (s > 0 && i < b) || (s < 0 && i > b); i += s {
		r.a = append(r.a, i)
	}
	return r
}

func pySort[T cmp.Ordered](l *List[T], rev bool) {
	slices.SortStableFunc(l.a, func(x, y T) int {
		if rev {
			return cmp.Compare(y, x)
		}
		return cmp.Compare(x, y)
	})
}
func pySorted[T cmp.Ordered](l *List[T], rev bool) *List[T] {
	r := l.Copy()
	pySort(r, rev)
	return r
}
func pyReversed[T any](l *List[T]) *List[T] {
	r := l.Copy()
	r.Reverse()
	return r
}
func pyMinL[T cmp.Ordered](l *List[T]) T {
	if len(l.a) == 0 {
		pyRaise("ValueError", "min() arg is an empty sequence")
	}
	return slices.Min(l.a)
}
func pyMaxL[T cmp.Ordered](l *List[T]) T {
	if len(l.a) == 0 {
		pyRaise("ValueError", "max() arg is an empty sequence")
	}
	return slices.Max(l.a)
}
func pySum[T int64 | float64](l *List[T]) T {
	var s T
	for _, x := range l.a {
		s += x
	}
	return s
}
func pyChoice[T any](l *List[T]) T {
	if len(l.a) == 0 {
		pyRaise("IndexError", "Cannot choose from an empty sequence")
	}
	return l.a[rand.Intn(len(l.a))]
}

// ---------------------------------------------------------------- dizionari (con l'ordine di inserimento, come Python)

type Dict[K comparable, V any] struct {
	keys []K
	m    map[K]V
}

func NewDict[K comparable, V any]() *Dict[K, V] { return &Dict[K, V]{nil, map[K]V{}} }

func (d *Dict[K, V]) Set(k K, v V) {
	if _, ok := d.m[k]; !ok {
		d.keys = append(d.keys, k)
	}
	d.m[k] = v
}
func (d *Dict[K, V]) With(k K, v V) *Dict[K, V] { d.Set(k, v); return d }
func (d *Dict[K, V]) Get(k K) V {
	v, ok := d.m[k]
	if !ok {
		pyRaise("KeyError", pyRepr(k))
	}
	return v
}
func (d *Dict[K, V]) GetOr(k K, def V) V {
	if v, ok := d.m[k]; ok {
		return v
	}
	return def
}
func (d *Dict[K, V]) Has(k K) bool       { _, ok := d.m[k]; return ok }
func (d *Dict[K, V]) Len() int64         { return int64(len(d.keys)) }
func (d *Dict[K, V]) Keys() *List[K]     { return NewList(d.keys...) }
func (d *Dict[K, V]) Clear()             { d.keys = nil; d.m = map[K]V{} }
func (d *Dict[K, V]) Update(o *Dict[K, V]) {
	for _, k := range o.keys {
		d.Set(k, o.m[k])
	}
}
func (d *Dict[K, V]) Values() *List[V] {
	r := NewList[V]()
	for _, k := range d.keys {
		r.a = append(r.a, d.m[k])
	}
	return r
}
func (d *Dict[K, V]) Pop(k K) V {
	v := d.Get(k)
	delete(d.m, k)
	d.keys = slices.DeleteFunc(d.keys, func(x K) bool { return x == k })
	return v
}
func (d *Dict[K, V]) Repr() string {
	p := make([]string, len(d.keys))
	for i, k := range d.keys {
		p[i] = pyRepr(k) + ": " + pyRepr(d.m[k])
	}
	return "{" + strings.Join(p, ", ") + "}"
}
func (d *Dict[K, V]) Eq(o any) bool {
	e, ok := o.(*Dict[K, V])
	if !ok || len(e.keys) != len(d.keys) {
		return false
	}
	for _, k := range d.keys {
		v, ok := e.m[k]
		if !ok || !pyEq(d.m[k], v) {
			return false
		}
	}
	return true
}

// ---------------------------------------------------------------- valori e testo

func pyEq(a, b any) bool {
	if x, ok := a.(interface{ Eq(any) bool }); ok {
		return x.Eq(b)
	}
	return a == b
}

// numero decimale scritto come in Python (2.0, 1e+16, 1.5e-05)
func pyFstr(x float64) string {
	if math.IsNaN(x) {
		return "nan"
	}
	if math.IsInf(x, 0) {
		if x > 0 {
			return "inf"
		}
		return "-inf"
	}
	a := math.Abs(x)
	if a != 0 && (a >= 1e16 || a < 1e-4) {
		s := strconv.FormatFloat(x, 'e', -1, 64)
		return strings.Replace(s, ".0e", "e", 1)
	}
	s := strconv.FormatFloat(x, 'f', -1, 64)
	if !strings.ContainsAny(s, ".") {
		s += ".0"
	}
	return s
}

// come repr() di Python
func pyRepr(x any) string {
	switch v := x.(type) {
	case nil:
		return "None"
	case bool:
		if v {
			return "True"
		}
		return "False"
	case int64:
		return strconv.FormatInt(v, 10)
	case float64:
		return pyFstr(v)
	case string:
		q := "'"
		if strings.Contains(v, "'") && !strings.Contains(v, "\"") {
			q = "\""
		}
		r := strings.NewReplacer("\\", "\\\\", "\n", "\\n", "\t", "\\t", "\r", "\\r").Replace(v)
		if q == "'" {
			r = strings.ReplaceAll(r, "'", "\\'")
		}
		return q + r + q
	case *PyExc:
		return v.Type + "(" + pyRepr(v.Msg) + ")"
	case interface{ Repr() string }:
		return v.Repr()
	case fmt.Stringer:
		return v.String()
	}
	return fmt.Sprint(x)
}

// come str() di Python
func pyStr(x any) string {
	switch v := x.(type) {
	case string:
		return v
	case *PyExc:
		return v.Msg
	}
	return pyRepr(x)
}

func pyRunes(s string) []rune { return []rune(s) }
func pyLen(s string) int64    { return int64(utf8.RuneCountInString(s)) }

func pyCharAt(s string, i int64) string {
	r := []rune(s)
	n := int64(len(r))
	if i < 0 {
		i += n
	}
	if i < 0 || i >= n {
		pyRaise("IndexError", "string index out of range")
	}
	return string(r[i])
}
func pyStrSlice(s string, a, b int64) string {
	r := []rune(s)
	i, j := pySliceIdx(a, b, int64(len(r)))
	return string(r[i:j])
}
func pyChars(s string) *List[string] {
	r := NewList[string]()
	for _, c := range s {
		r.a = append(r.a, string(c))
	}
	return r
}
func pyFind(s, x string) int64 {
	i := strings.Index(s, x)
	if i < 0 {
		return -1
	}
	return int64(utf8.RuneCountInString(s[:i]))
}
func pySindex(s, x string) int64 {
	i := pyFind(s, x)
	if i < 0 {
		pyRaise("ValueError", "substring not found")
	}
	return i
}
func pyCount(s, x string) int64 {
	if x == "" {
		return pyLen(s) + 1
	}
	return int64(strings.Count(s, x))
}
func pySplit(s string) *List[string]         { return NewList(strings.Fields(s)...) }
func pySplitSep(s, sep string) *List[string] { return NewList(strings.Split(s, sep)...) }
func pyRepeat(s string, n int64) string     { return strings.Repeat(s, int(max(0, n))) }
func pyStripChars(s, c, how string) string {
	switch how {
	case "lstrip":
		return strings.TrimLeft(s, c)
	case "rstrip":
		return strings.TrimRight(s, c)
	}
	return strings.Trim(s, c)
}
func pyIsDigit(s string) bool {
	if s == "" {
		return false
	}
	for _, c := range s {
		if !unicode.IsDigit(c) {
			return false
		}
	}
	return true
}
func pyIsAlpha(s string) bool {
	if s == "" {
		return false
	}
	for _, c := range s {
		if !unicode.IsLetter(c) {
			return false
		}
	}
	return true
}
func pyIsSpace(s string) bool { return s != "" && strings.TrimSpace(s) == "" }
func pyTitle(s string) string {
	var b strings.Builder
	prev := false
	for _, c := range s {
		if unicode.IsLetter(c) {
			if prev {
				b.WriteRune(unicode.ToLower(c))
			} else {
				b.WriteRune(unicode.ToUpper(c))
			}
			prev = true
		} else {
			b.WriteRune(c)
			prev = false
		}
	}
	return b.String()
}
func pyCapitalize(s string) string {
	r := []rune(strings.ToLower(s))
	if len(r) > 0 {
		r[0] = unicode.ToUpper(r[0])
	}
	return string(r)
}
func pyLjust(s string, w int64) string { return s + strings.Repeat(" ", int(max(0, w-pyLen(s)))) }
func pyRjust(s string, w int64) string { return strings.Repeat(" ", int(max(0, w-pyLen(s)))) + s }
func pyCenter(s string, w int64) string {
	n := pyLen(s)
	if n >= w {
		return s
	}
	t := w - n
	l := t / 2
	if t%2 == 1 && w%2 == 1 {
		l++
	}
	return strings.Repeat(" ", int(l)) + s + strings.Repeat(" ", int(t-l))
}
func pyZfill(s string, w int64) string {
	n := pyLen(s)
	if n >= w {
		return s
	}
	if strings.HasPrefix(s, "-") || strings.HasPrefix(s, "+") {
		return s[:1] + strings.Repeat("0", int(w-n)) + s[1:]
	}
	return strings.Repeat("0", int(w-n)) + s
}

// formato delle f-string: [allineamento][0][larghezza][.decimali][f|d|s]
func pyFmt(x any, spec string) string {
	al, zero, w, prec, kind := byte(0), false, 0, -1, byte(0)
	i := 0
	if i < len(spec) && strings.ContainsRune("<>^", rune(spec[i])) {
		al = spec[i]
		i++
	}
	if i < len(spec) && spec[i] == '0' {
		zero = true
		i++
	}
	for i < len(spec) && spec[i] >= '0' && spec[i] <= '9' {
		w = w*10 + int(spec[i]-'0')
		i++
	}
	if i < len(spec) && spec[i] == '.' {
		i++
		prec = 0
		for i < len(spec) && spec[i] >= '0' && spec[i] <= '9' {
			prec = prec*10 + int(spec[i]-'0')
			i++
		}
	}
	if i < len(spec) {
		kind = spec[i]
	}
	var s string
	if prec >= 0 || kind == 'f' {
		if prec < 0 {
			prec = 6
		}
		var f float64
		switch v := x.(type) {
		case int64:
			f = float64(v)
		case float64:
			f = v
		}
		s = strconv.FormatFloat(f, 'f', prec, 64)
	} else {
		s = pyStr(x)
	}
	_, isInt := x.(int64)
	_, isFl := x.(float64)
	num := isInt || isFl
	n := int(pyLen(s))
	if n >= w {
		return s
	}
	if zero && num && al == 0 {
		if strings.HasPrefix(s, "-") {
			return "-" + strings.Repeat("0", w-n) + s[1:]
		}
		return strings.Repeat("0", w-n) + s
	}
	if al == 0 {
		al = '<'
		if num {
			al = '>'
		}
	}
	switch al {
	case '>':
		return strings.Repeat(" ", w-n) + s
	case '<':
		return s + strings.Repeat(" ", w-n)
	}
	l := (w - n) / 2
	return strings.Repeat(" ", l) + s + strings.Repeat(" ", w-n-l)
}

// ---------------------------------------------------------------- numeri

func pyInt(s string) int64 {
	t := strings.ReplaceAll(strings.TrimSpace(s), "_", "")
	v, err := strconv.ParseInt(strings.TrimPrefix(t, "+"), 10, 64)
	if err != nil {
		if ne, ok := err.(*strconv.NumError); ok && ne.Err == strconv.ErrRange {
			pyRaise("OverflowError", "numero intero troppo grande per Go: "+s)
		}
		pyRaise("ValueError", "invalid literal for int() with base 10: "+pyRepr(s))
	}
	return v
}
func pyFloat(s string) float64 {
	t := strings.ToLower(strings.ReplaceAll(strings.TrimSpace(s), "_", ""))
	switch strings.TrimPrefix(strings.TrimPrefix(t, "+"), "-") {
	case "inf", "infinity", "nan":
		v, _ := strconv.ParseFloat(t, 64)
		return v
	}
	v, err := strconv.ParseFloat(t, 64)
	if err != nil || strings.ContainsAny(t, "xp") {
		pyRaise("ValueError", "could not convert string to float: "+pyRepr(s))
	}
	return v
}
func pyBoolInt(b bool) int64 {
	if b {
		return 1
	}
	return 0
}
func pyDiv(a, b float64) float64 {
	if b == 0 {
		pyRaise("ZeroDivisionError", "division by zero")
	}
	return a / b
}
func pyFloorDiv(a, b int64) int64 {
	if b == 0 {
		pyRaise("ZeroDivisionError", "integer division or modulo by zero")
	}
	q := a / b
	if (a%b != 0) && ((a < 0) != (b < 0)) {
		q--
	}
	return q
}
func pyFloorDivF(a, b float64) float64 {
	if b == 0 {
		pyRaise("ZeroDivisionError", "float floor division by zero")
	}
	return math.Floor(a / b)
}
func pyMod(a, b int64) int64 {
	if b == 0 {
		pyRaise("ZeroDivisionError", "integer modulo by zero")
	}
	r := a % b
	if r != 0 && (r < 0) != (b < 0) {
		r += b
	}
	return r
}
func pyModF(a, b float64) float64 {
	if b == 0 {
		pyRaise("ZeroDivisionError", "float modulo")
	}
	r := math.Mod(a, b)
	if r != 0 && (r < 0) != (b < 0) {
		r += b
	}
	return r
}

// moltiplicazione tra interi: errore invece di un risultato sbagliato se supera i 64 bit
func pyMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	c := a * b
	if c/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		pyRaise("OverflowError", "risultato troppo grande per un intero di Go (64 bit)")
	}
	return c
}
func pyIpow(b, e int64) int64 {
	if e < 0 {
		pyRaise("ValueError", "esponente negativo tra interi: usa un decimale (2.0 ** -1)")
	}
	r := int64(1)
	for i := int64(0); i < e; i++ {
		r = pyMul(r, b)
	}
	return r
}
func pyAbs[T int64 | float64](x T) T {
	if x < 0 {
		return -x
	}
	return x
}

// round() di Python: con un pareggio esatto va al numero pari
func pyRound(x float64) int64 { return int64(math.RoundToEven(x)) }
func pyRoundN(x float64, n int64) float64 {
	if math.IsNaN(x) || math.IsInf(x, 0) || n > 15 {
		return x
	}
	v, _ := strconv.ParseFloat(strconv.FormatFloat(x, 'f', int(n), 64), 64)
	return v
}
func pySqrt(x float64) float64 {
	if x < 0 {
		pyRaise("ValueError", "math domain error")
	}
	return math.Sqrt(x)
}
func pyLog(x float64) float64 {
	if x <= 0 {
		pyRaise("ValueError", "math domain error")
	}
	return math.Log(x)
}
func pyGcd(a, b int64) int64 {
	a, b = pyAbs(a), pyAbs(b)
	for b != 0 {
		a, b = b, a%b
	}
	return a
}
func pyRandint(a, b int64) int64 { return a + rand.Int63n(b-a+1) }
