namespace LoneCode\Py {
// ---- funzioni di supporto aggiunte da LoneCode: riproducono il comportamento di Python ----
// (usano solo funzioni sempre presenti in PHP 8: niente mbstring obbligatorio)

\ini_set("serialize_precision", "-1");
\ini_set("display_errors", "stderr");
\set_error_handler(function ($no, $msg) {
    throw new RuntimeError($msg);
});
\set_exception_handler(function ($e) {
    $t = $e instanceof PyException ? $e->pyType : \get_class($e);
    \fwrite(\STDERR, "Traceback (most recent call last):\n" . $t . ": " . $e->getMessage() . "\n");
    exit(1);
});

class PyException extends \Exception
{
    public string $pyType = "Exception";
    public function __construct($msg = "")
    {
        parent::__construct(py_str($msg));
        $n = \get_class($this);
        $n = \substr($n, \strrpos($n, "\\") === false ? 0 : \strrpos($n, "\\") + 1);
        $this->pyType = $n === "PyException" ? "Exception" : $n;
    }
}
class ArithmeticError extends PyException {}
class ZeroDivisionError extends ArithmeticError {}
class OverflowError extends ArithmeticError {}
class LookupError extends PyException {}
class IndexError extends LookupError {}
class KeyError extends LookupError
{
    public function __construct($key = "")
    {
        parent::__construct(py_repr($key));
    }
}
class ValueError extends PyException {}
class TypeError extends PyException {}
class RuntimeError extends PyException {}
class EOFError extends PyException {}
class AssertionError extends PyException {}
class NameError extends PyException {}
class AttributeError extends PyException {}
class NotImplementedError extends RuntimeError {}

/** lista di Python: un oggetto, così due variabili possono indicare la stessa lista */
class PyList implements \IteratorAggregate, \Countable
{
    public array $a;
    public function __construct(array $a = [])
    {
        $this->a = \array_values($a);
    }
    public function getIterator(): \Iterator
    {
        return new \ArrayIterator($this->a);
    }
    public function count(): int
    {
        return \count($this->a);
    }
}

/** dizionario di Python: chiavi di qualsiasi tipo, nell'ordine di inserimento */
class PyDict implements \IteratorAggregate, \Countable
{
    public array $k = [];
    public array $v = [];
    public static function key($x): string
    {
        if (\is_bool($x)) $x = (int)$x;
        if (\is_float($x) && \floor($x) == $x && \abs($x) < 9.0e18) $x = (int)$x;
        if (\is_int($x)) return "i" . $x;
        if (\is_string($x)) return "s" . $x;
        if (\is_float($x)) return "f" . \var_export($x, true);
        if ($x === null) return "n";
        if ($x instanceof PyList || $x instanceof PyDict) throw new TypeError("unhashable type: '" . ($x instanceof PyList ? "list" : "dict") . "'");
        return "o" . \spl_object_id($x);
    }
    public function has($x): bool
    {
        return \array_key_exists(self::key($x), $this->k);
    }
    public function get($x)
    {
        $h = self::key($x);
        if (!\array_key_exists($h, $this->k)) throw new KeyError($x);
        return $this->v[$h];
    }
    public function set($x, $val): void
    {
        $h = self::key($x);
        if (!\array_key_exists($h, $this->k)) $this->k[$h] = $x;
        $this->v[$h] = $val;
    }
    public function del($x)
    {
        $h = self::key($x);
        if (!\array_key_exists($h, $this->k)) throw new KeyError($x);
        $r = $this->v[$h];
        unset($this->k[$h], $this->v[$h]);
        return $r;
    }
    public function getIterator(): \Iterator
    {
        return new \ArrayIterator(\array_values($this->k));
    }
    public function count(): int
    {
        return \count($this->k);
    }
}

function py_dict(array $pairs = []): PyDict
{
    $d = new PyDict();
    foreach ($pairs as [$k, $v]) $d->set($k, $v);
    return $d;
}

/** caratteri (non byte) di una stringa UTF-8 */
function py_chars(string $s): array
{
    return $s === "" ? [] : \preg_split('//u', $s, -1, \PREG_SPLIT_NO_EMPTY);
}

function py_float_repr(float $f): string
{
    if (\is_nan($f)) return "nan";
    if (\is_infinite($f)) return $f > 0 ? "inf" : "-inf";
    $s = \var_export($f, true);
    $neg = $s[0] === "-";
    if ($neg) $s = \substr($s, 1);
    $e = 0;
    $m = $s;
    if (\stripos($s, "E") !== false) {
        [$m, $e] = \explode("E", \strtoupper($s));
        $e = (int)$e;
    }
    $parts = \explode(".", $m);
    $ip = $parts[0];
    $fp = $parts[1] ?? "";
    $all = $ip . $fp;
    $lead = \strlen($all) - \strlen(\ltrim($all, "0"));
    $digits = \rtrim(\ltrim($all, "0"), "0");
    if ($digits === "") return ($neg ? "-" : "") . "0.0";
    $p = \strlen($ip) + $e - $lead;
    $x = $p - 1;
    if ($x < -4 || $x >= 16) {
        $mant = $digits[0] . (\strlen($digits) > 1 ? "." . \substr($digits, 1) : "");
        $r = $mant . "e" . ($x < 0 ? "-" : "+") . \str_pad((string)\abs($x), 2, "0", \STR_PAD_LEFT);
    } elseif ($p <= 0) {
        $r = "0." . \str_repeat("0", -$p) . $digits;
    } elseif ($p >= \strlen($digits)) {
        $r = $digits . \str_repeat("0", $p - \strlen($digits)) . ".0";
    } else {
        $r = \substr($digits, 0, $p) . "." . \substr($digits, $p);
    }
    return ($neg ? "-" : "") . $r;
}

function py_repr($x): string
{
    if ($x === null) return "None";
    if (\is_bool($x)) return $x ? "True" : "False";
    if (\is_int($x)) return (string)$x;
    if (\is_float($x)) return py_float_repr($x);
    if (\is_string($x)) {
        $q = \str_contains($x, "'") && !\str_contains($x, '"') ? '"' : "'";
        $r = \str_replace(["\\", "\n", "\t", "\r"], ["\\\\", "\\n", "\\t", "\\r"], $x);
        if ($q === "'") $r = \str_replace("'", "\\'", $r);
        return $q . $r . $q;
    }
    if ($x instanceof PyList) return "[" . \implode(", ", \array_map(fn($v) => py_repr($v), $x->a)) . "]";
    if ($x instanceof PyDict) {
        $o = [];
        foreach ($x->k as $h => $k) $o[] = py_repr($k) . ": " . py_repr($x->v[$h]);
        return "{" . \implode(", ", $o) . "}";
    }
    if ($x instanceof PyException) return $x->pyType . "(" . py_repr($x->getMessage()) . ")";
    if (\is_object($x) && \method_exists($x, "__repr__")) return $x->__repr__();
    if (\is_object($x) && \method_exists($x, "__toString")) return (string)$x;
    if (\is_object($x)) {
        $n = \get_class($x);
        return "<__main__." . \substr($n, \strrpos($n, "\\") + 1) . " object>";
    }
    return (string)$x;
}

function py_str($x): string
{
    if (\is_string($x)) return $x;
    if ($x instanceof PyException) return $x->getMessage();
    if (\is_object($x) && \method_exists($x, "__toString") && !($x instanceof PyList) && !($x instanceof PyDict)) return (string)$x;
    return py_repr($x);
}

function py_print(array $args, $sep = " ", $end = "\n"): void
{
    echo \implode($sep ?? " ", \array_map(fn($v) => py_str($v), $args)) . ($end ?? "\n");
}

function py_input($prompt = ""): string
{
    if ($prompt !== "") {
        echo py_str($prompt);
        \fflush(\STDOUT);
    }
    $l = \fgets(\STDIN);
    if ($l === false) throw new EOFError("EOF when reading a line");
    return \rtrim($l, "\r\n");
}

function py_bool($x): bool
{
    if ($x instanceof \Countable) return \count($x) > 0;
    if (\is_string($x)) return $x !== "";
    return (bool)$x;
}

function py_len($x): int
{
    if (\is_string($x)) return \count(py_chars($x));
    if ($x instanceof \Countable) return \count($x);
    throw new TypeError("object has no len()");
}

function py_num($x): bool
{
    return \is_int($x) || \is_float($x) || \is_bool($x);
}

function py_add($a, $b)
{
    if (py_num($a) && py_num($b)) return $a + $b;
    if (\is_string($a) && \is_string($b)) return $a . $b;
    if ($a instanceof PyList && $b instanceof PyList) return new PyList(\array_merge($a->a, $b->a));
    throw new TypeError("unsupported operand type(s) for +");
}

function py_mul($a, $b)
{
    if (\is_string($a) && \is_int($b)) return \str_repeat($a, \max(0, $b));
    if (\is_int($a) && \is_string($b)) return \str_repeat($b, \max(0, $a));
    if ($a instanceof PyList && \is_int($b)) {
        $r = [];
        for ($i = 0; $i < $b; $i++) foreach ($a->a as $v) $r[] = $v;
        return new PyList($r);
    }
    if (\is_int($a) && $b instanceof PyList) return py_mul($b, $a);
    return $a * $b;
}

function py_div($a, $b): float
{
    if ($b == 0) throw new ZeroDivisionError("division by zero");
    return (float)$a / $b;
}

function py_floordiv($a, $b)
{
    if (\is_int($a) && \is_int($b)) {
        if ($b === 0) throw new ZeroDivisionError("integer division or modulo by zero");
        $q = \intdiv($a, $b);
        if ($a % $b !== 0 && (($a < 0) !== ($b < 0))) $q--;
        return $q;
    }
    if ($b == 0) throw new ZeroDivisionError("float floor division by zero");
    return \floor($a / $b);
}

function py_mod($a, $b)
{
    if (\is_string($a)) throw new TypeError("string formatting with % is not supported");
    if (\is_int($a) && \is_int($b)) {
        if ($b === 0) throw new ZeroDivisionError("integer modulo by zero");
        $r = $a % $b;
        return $r !== 0 && (($r < 0) !== ($b < 0)) ? $r + $b : $r;
    }
    if ($b == 0) throw new ZeroDivisionError("float modulo");
    $r = \fmod($a, $b);
    return $r != 0 && (($r < 0) !== ($b < 0)) ? $r + $b : (float)$r;
}

function py_pow($a, $b)
{
    if (\is_int($a) && \is_int($b) && $b >= 0) {
        $r = 1;
        for ($i = 0; $i < $b; $i++) {
            $r *= $a;
            if (\is_float($r)) throw new OverflowError("integer too large for PHP (more than 64 bits)");
        }
        return $r;
    }
    return (float)$a ** $b;
}

function py_eq($a, $b): bool
{
    if (py_num($a) && py_num($b)) return $a == $b;
    if ($a instanceof PyList && $b instanceof PyList) {
        if (\count($a->a) !== \count($b->a)) return false;
        foreach ($a->a as $i => $v) if (!py_eq($v, $b->a[$i])) return false;
        return true;
    }
    if ($a instanceof PyDict && $b instanceof PyDict) {
        if (\count($a->k) !== \count($b->k)) return false;
        foreach ($a->k as $h => $k) if (!\array_key_exists($h, $b->k) || !py_eq($a->v[$h], $b->v[$h])) return false;
        return true;
    }
    return $a === $b;
}

/** confronto per <, >, sorted: -1, 0, 1 */
function py_cmp($a, $b): int
{
    if (py_num($a) && py_num($b)) return $a <=> $b;
    if (\is_string($a) && \is_string($b)) return \strcmp($a, $b) <=> 0;
    if ($a instanceof PyList && $b instanceof PyList) {
        $n = \min(\count($a->a), \count($b->a));
        for ($i = 0; $i < $n; $i++) {
            $c = py_cmp($a->a[$i], $b->a[$i]);
            if ($c !== 0) return $c;
        }
        return \count($a->a) <=> \count($b->a);
    }
    throw new TypeError("'<' not supported between these types");
}
function py_lt($a, $b): bool { return py_cmp($a, $b) < 0; }
function py_le($a, $b): bool { return py_cmp($a, $b) <= 0; }
function py_gt($a, $b): bool { return py_cmp($a, $b) > 0; }
function py_ge($a, $b): bool { return py_cmp($a, $b) >= 0; }

function py_in($x, $c): bool
{
    if (\is_string($c)) return \str_contains($c, $x);
    if ($c instanceof PyDict) return $c->has($x);
    foreach (py_iter($c) as $v) if (py_eq($x, $v)) return true;
    return false;
}

/** valori da percorrere con foreach (liste, dizionari = chiavi, stringhe = caratteri) */
function py_iter($x): array
{
    if ($x instanceof PyList) return $x->a;
    if ($x instanceof PyDict) return \array_values($x->k);
    if (\is_string($x)) return py_chars($x);
    if (\is_array($x)) return $x;
    throw new TypeError("object is not iterable");
}

function py_list($x = null): PyList
{
    return new PyList($x === null ? [] : py_iter($x));
}

function py_index(int $n, $i, string $what): int
{
    if (!\is_int($i)) {
        if (\is_bool($i)) $i = (int)$i;
        else throw new TypeError($what . " indices must be integers");
    }
    $j = $i < 0 ? $i + $n : $i;
    if ($j < 0 || $j >= $n) throw new IndexError($what . " index out of range");
    return $j;
}

function py_getitem($o, $i)
{
    if ($o instanceof PyList) return $o->a[py_index(\count($o->a), $i, "list")];
    if ($o instanceof PyDict) return $o->get($i);
    if (\is_string($o)) {
        $c = py_chars($o);
        return $c[py_index(\count($c), $i, "string")];
    }
    throw new TypeError("object is not subscriptable");
}

function py_setitem($o, $i, $v): void
{
    if ($o instanceof PyList) {
        $o->a[py_index(\count($o->a), $i, "list assignment")] = $v;
        return;
    }
    if ($o instanceof PyDict) {
        $o->set($i, $v);
        return;
    }
    throw new TypeError("object does not support item assignment");
}

function py_delitem($o, $i): void
{
    if ($o instanceof PyList) {
        \array_splice($o->a, py_index(\count($o->a), $i, "list assignment"), 1);
        return;
    }
    if ($o instanceof PyDict) {
        $o->del($i);
        return;
    }
    throw new TypeError("object doesn't support item deletion");
}

function py_slice($o, $a = null, $b = null)
{
    $arr = $o instanceof PyList ? $o->a : py_chars($o);
    $n = \count($arr);
    $a = $a === null ? 0 : ($a < 0 ? \max(0, $a + $n) : \min($a, $n));
    $b = $b === null ? $n : ($b < 0 ? \max(0, $b + $n) : \min($b, $n));
    $r = $b > $a ? \array_slice($arr, $a, $b - $a) : [];
    return $o instanceof PyList ? new PyList($r) : \implode("", $r);
}

function py_unpack($x, int $n): array
{
    $v = py_iter($x);
    if (\count($v) !== $n) throw new ValueError((\count($v) > $n ? "too many values to unpack" : "not enough values to unpack") . " (expected " . $n . ", got " . \count($v) . ")");
    return $v;
}

function py_range($a, $b = null, $s = 1): PyList
{
    if ($b === null) {
        $b = $a;
        $a = 0;
    }
    if ($s === 0) throw new ValueError("range() arg 3 must not be zero");
    $r = [];
    for ($i = $a; $s > 0 ? $i < $b : $i > $b; $i += $s) $r[] = $i;
    return new PyList($r);
}

function py_int($x, $base = 10): int
{
    if (\is_int($x)) return $x;
    if (\is_bool($x)) return (int)$x;
    if (\is_float($x)) {
        if (\is_nan($x) || \is_infinite($x)) throw new ValueError("cannot convert float to integer");
        return (int)$x;
    }
    $t = \str_replace("_", "", \trim(py_str($x)));
    if ($base === 10 && \preg_match('/^[+-]?\d+$/', $t)) {
        $v = \intval($t);
        if ((string)$v !== \ltrim(\ltrim($t, "+"), "0") && \ltrim(\ltrim($t, "+-"), "0") !== "" && \abs((float)$t) >= 9.2e18) throw new OverflowError("integer too large for PHP (more than 64 bits)");
        return $v;
    }
    if ($base !== 10 && \preg_match('/^[+-]?[0-9a-zA-Z]+$/', $t)) {
        $neg = $t[0] === "-";
        $d = \ltrim($t, "+-");
        if (\strspn(\strtolower($d), \substr("0123456789abcdefghijklmnopqrstuvwxyz", 0, $base)) === \strlen($d)) return ($neg ? -1 : 1) * \intval($d, $base);
    }
    throw new ValueError("invalid literal for int() with base " . $base . ": " . py_repr(py_str($x)));
}

function py_float($x): float
{
    if (\is_int($x) || \is_float($x) || \is_bool($x)) return (float)$x;
    $t = \strtolower(\str_replace("_", "", \trim(py_str($x))));
    if (\preg_match('/^[+-]?(inf|infinity)$/', $t)) return $t[0] === "-" ? -\INF : \INF;
    if (\preg_match('/^[+-]?nan$/', $t)) return \NAN;
    if (!\preg_match('/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/', $t)) throw new ValueError("could not convert string to float: " . py_repr(py_str($x)));
    return (float)$t;
}

/** round() di Python: arrotonda il valore decimale esatto, con un pareggio va al numero pari */
function py_round($x, $n = null)
{
    if (\is_int($x)) return $x;
    $k = $n ?? 0;
    if (\is_nan($x) || \is_infinite($x)) {
        if ($n === null) throw new ValueError("cannot convert float NaN or infinity to integer");
        return $x;
    }
    $s = \sprintf("%." . \min(53, \max(0, $k) + 40) . "F", \abs($x));
    [$ip, $fp] = \explode(".", $s);
    if ($k >= 0) {
        $keep = $ip . \substr($fp, 0, $k);
        $rest = \substr($fp, $k);
    } else {
        $keep = \substr($ip, 0, \max(0, \strlen($ip) + $k));
        $rest = \substr($ip, \max(0, \strlen($ip) + $k)) . $fp;
        if ($keep === "") $keep = "0";
    }
    $up = $rest !== "" && ($rest[0] > "5" || ($rest[0] === "5" && \trim(\substr($rest, 1), "0") !== ""));
    $tie = $rest !== "" && $rest[0] === "5" && \trim(\substr($rest, 1), "0") === "";
    $d = \ltrim($keep, "0");
    if ($d === "") $d = "0";
    $odd = ((int)\substr($d, -1)) % 2 === 1;
    if ($up || ($tie && $odd)) {
        // somma 1 all'ultima cifra (anche con riporto)
        $arr = \str_split($d);
        for ($i = \count($arr) - 1; $i >= 0; $i--) {
            if ($arr[$i] === "9") $arr[$i] = "0";
            else {
                $arr[$i] = (string)((int)$arr[$i] + 1);
                break;
            }
        }
        $d = ($i < 0 ? "1" : "") . \implode("", $arr);
    }
    if ($k > 0) {
        $d = \str_pad($d, $k + 1, "0", \STR_PAD_LEFT);
        $r = (float)(\substr($d, 0, -$k) . "." . \substr($d, -$k));
    } else {
        $r = (float)($d . \str_repeat("0", -$k));
    }
    if ($x < 0) $r = -$r;
    return $n === null ? (int)$r : $r;
}

function py_args(array $a): array
{
    return \count($a) === 1 && !py_num($a[0]) && !\is_null($a[0]) ? py_iter($a[0]) : $a;
}

function py_min(...$a)
{
    $v = py_args($a);
    if (!$v) throw new ValueError("min() arg is an empty sequence");
    $m = $v[0];
    foreach ($v as $x) if (py_lt($x, $m)) $m = $x;
    return $m;
}

function py_max(...$a)
{
    $v = py_args($a);
    if (!$v) throw new ValueError("max() arg is an empty sequence");
    $m = $v[0];
    foreach ($v as $x) if (py_gt($x, $m)) $m = $x;
    return $m;
}

function py_sum($it, $start = 0)
{
    $s = $start;
    foreach (py_iter($it) as $v) $s = py_add($s, $v);
    return $s;
}

function py_sorted($it, $reverse = false): PyList
{
    $v = py_iter($it);
    \usort($v, fn($a, $b) => $reverse ? py_cmp($b, $a) : py_cmp($a, $b));
    return new PyList($v);
}

function py_abs($x)
{
    return \abs($x);
}

function py_enumerate($it, $start = 0): PyList
{
    $r = [];
    $i = $start;
    foreach (py_iter($it) as $v) $r[] = new PyList([$i++, $v]);
    return new PyList($r);
}

function py_zip(...$its): PyList
{
    $vs = \array_map(fn($x) => py_iter($x), $its);
    $n = $vs ? \min(\array_map("count", $vs)) : 0;
    $r = [];
    for ($i = 0; $i < $n; $i++) $r[] = new PyList(\array_map(fn($v) => $v[$i], $vs));
    return new PyList($r);
}

function py_reversed($it): PyList
{
    return new PyList(\array_reverse(py_iter($it)));
}

function py_any($it): bool
{
    foreach (py_iter($it) as $v) if (py_bool($v)) return true;
    return false;
}

function py_all($it): bool
{
    foreach (py_iter($it) as $v) if (!py_bool($v)) return false;
    return true;
}

function py_divmod($a, $b): PyList
{
    return new PyList([py_floordiv($a, $b), py_mod($a, $b)]);
}

function py_comp($it, callable $f, ?callable $cond = null): PyList
{
    $r = [];
    foreach (py_iter($it) as $v) if ($cond === null || py_bool($cond($v))) $r[] = $f($v);
    return new PyList($r);
}

function py_ord(string $c): int
{
    $u = \unpack("N", \iconv("UTF-8", "UCS-4BE", $c));
    return $u[1];
}

function py_chr(int $n): string
{
    return \iconv("UCS-4BE", "UTF-8", \pack("N", $n));
}

function py_upper(string $s): string
{
    return \function_exists("mb_strtoupper") ? \mb_strtoupper($s, "UTF-8") : \strtoupper($s);
}

function py_lower(string $s): string
{
    return \function_exists("mb_strtolower") ? \mb_strtolower($s, "UTF-8") : \strtolower($s);
}

/** larghezza e allineamento delle f-string: [allineamento][0][larghezza][.decimali][f|d|s] */
function py_format($x, string $spec): string
{
    if (!\preg_match('/^([<>^])?(0)?(\d+)?(?:\.(\d+))?([fds%])?$/', $spec, $m)) throw new ValueError("Invalid format specifier '" . $spec . "'");
    $m = \array_pad($m, 6, "");
    if ($m[5] === "%") $s = \sprintf("%." . ($m[4] === "" ? 6 : (int)$m[4]) . "F", $x * 100) . "%";
    elseif ($m[4] !== "" || $m[5] === "f") $s = \sprintf("%." . ($m[4] === "" ? 6 : (int)$m[4]) . "F", $x);
    else $s = py_str($x);
    $w = (int)($m[3] ?: 0);
    $num = py_num($x);
    $len = \count(py_chars($s));
    if ($len >= $w) return $s;
    if ($m[2] === "0" && $num && $m[1] === "") {
        $neg = $s[0] === "-";
        return ($neg ? "-" : "") . \str_pad($neg ? \substr($s, 1) : $s, $w - ($neg ? 1 : 0), "0", \STR_PAD_LEFT);
    }
    $al = $m[1] ?: ($num ? ">" : "<");
    if ($al === ">") return \str_repeat(" ", $w - $len) . $s;
    if ($al === "<") return $s . \str_repeat(" ", $w - $len);
    $l = \intdiv($w - $len, 2);
    return \str_repeat(" ", $l) . $s . \str_repeat(" ", $w - $len - $l);
}

function py_strip(string $s, ?string $chars, string $how): string
{
    $c = $chars ?? " \t\n\r\x0B\x0C";
    $a = py_chars($s);
    $i = 0;
    $j = \count($a);
    $set = py_chars($c);
    if ($how !== "r") while ($i < $j && \in_array($a[$i], $set, true)) $i++;
    if ($how !== "l") while ($j > $i && \in_array($a[$j - 1], $set, true)) $j--;
    return \implode("", \array_slice($a, $i, $j - $i));
}

function py_split(string $s, $sep = null, $max = -1): PyList
{
    if ($sep === null) {
        $t = \trim($s, " \t\n\r\x0B\x0C");
        return new PyList($t === "" ? [] : \preg_split('/\s+/u', $t, $max < 0 ? -1 : $max + 1));
    }
    if ($sep === "") throw new ValueError("empty separator");
    return new PyList(\explode($sep, $s, $max < 0 ? \PHP_INT_MAX : $max + 1));
}

function py_find(string $s, string $x): int
{
    $p = \strpos($s, $x);
    return $p === false ? -1 : \count(py_chars(\substr($s, 0, $p)));
}

function py_pad(string $s, int $w, string $fill, string $how): string
{
    $n = \count(py_chars($s));
    if ($n >= $w) return $s;
    $t = $w - $n;
    if ($how === "l") return $s . \str_repeat($fill, $t);
    if ($how === "r") return \str_repeat($fill, $t) . $s;
    $l = \intdiv($t, 2) + ($t % 2 && $w % 2 ? 1 : 0);
    return \str_repeat($fill, $l) . $s . \str_repeat($fill, $t - $l);
}

function py_title(string $s): string
{
    return \preg_replace_callback('/(^|[^\p{L}])(\p{L})/u', fn($m) => $m[1] . py_upper($m[2]), py_lower($s));
}

/** metodi di str, list e dict; per gli oggetti del programma il metodo con lo stesso nome */
function py_m($o, string $name, ...$a)
{
    if (\is_string($o)) {
        switch ($name) {
            case "upper": return py_upper($o);
            case "lower": return py_lower($o);
            case "strip": return py_strip($o, $a[0] ?? null, "");
            case "lstrip": return py_strip($o, $a[0] ?? null, "l");
            case "rstrip": return py_strip($o, $a[0] ?? null, "r");
            case "split": return py_split($o, $a[0] ?? null, $a[1] ?? -1);
            case "join": return \implode($o, \array_map(fn($v) => \is_string($v) ? $v : throw new TypeError("sequence item: expected str instance"), py_iter($a[0])));
            case "replace": return \str_replace($a[0], $a[1], $o);
            case "find": return py_find($o, $a[0]);
            case "index":
                $i = py_find($o, $a[0]);
                if ($i < 0) throw new ValueError("substring not found");
                return $i;
            case "count": return $a[0] === "" ? \count(py_chars($o)) + 1 : \substr_count($o, $a[0]);
            case "startswith": return \str_starts_with($o, $a[0]);
            case "endswith": return \str_ends_with($o, $a[0]);
            case "isdigit": return $o !== "" && \ctype_digit($o);
            case "isalpha": return \preg_match('/^\p{L}+$/u', $o) === 1;
            case "isalnum": return \preg_match('/^[\p{L}\p{N}]+$/u', $o) === 1;
            case "isspace": return \preg_match('/^\s+$/u', $o) === 1;
            case "isupper": return \preg_match('/\p{Lu}/u', $o) === 1 && \preg_match('/\p{Ll}/u', $o) === 0;
            case "islower": return \preg_match('/\p{Ll}/u', $o) === 1 && \preg_match('/\p{Lu}/u', $o) === 0;
            case "title": return py_title($o);
            case "capitalize": $c = py_chars($o); return $c ? py_upper($c[0]) . py_lower(\implode("", \array_slice($c, 1))) : "";
            case "ljust": return py_pad($o, $a[0], $a[1] ?? " ", "l");
            case "rjust": return py_pad($o, $a[0], $a[1] ?? " ", "r");
            case "center": return py_pad($o, $a[0], $a[1] ?? " ", "c");
            case "zfill":
                $neg = $o !== "" && ($o[0] === "-" || $o[0] === "+");
                return $neg ? $o[0] . py_pad(\substr($o, 1), $a[0] - 1, "0", "r") : py_pad($o, $a[0], "0", "r");
        }
    } elseif ($o instanceof PyList) {
        switch ($name) {
            case "append": $o->a[] = $a[0]; return null;
            case "extend": foreach (py_iter($a[0]) as $v) $o->a[] = $v; return null;
            case "insert":
                $n = \count($o->a);
                $i = $a[0] < 0 ? \max(0, $a[0] + $n) : \min($a[0], $n);
                \array_splice($o->a, $i, 0, [$a[1]]);
                return null;
            case "pop":
                if (!$o->a) throw new IndexError("pop from empty list");
                $n = \count($o->a);
                $i = $a[0] ?? -1;
                $j = $i < 0 ? $i + $n : $i;
                if ($j < 0 || $j >= $n) throw new IndexError("pop index out of range");
                return \array_splice($o->a, $j, 1)[0];
            case "remove":
                foreach ($o->a as $i => $v) if (py_eq($v, $a[0])) {
                    \array_splice($o->a, $i, 1);
                    return null;
                }
                throw new ValueError("list.remove(x): x not in list");
            case "index":
                foreach ($o->a as $i => $v) if (py_eq($v, $a[0])) return $i;
                throw new ValueError(py_repr($a[0]) . " is not in list");
            case "count": $c = 0; foreach ($o->a as $v) if (py_eq($v, $a[0])) $c++; return $c;
            case "sort": $o->a = py_sorted($o, $a[0] ?? false)->a; return null;
            case "reverse": $o->a = \array_reverse($o->a); return null;
            case "clear": $o->a = []; return null;
            case "copy": return new PyList($o->a);
        }
    } elseif ($o instanceof PyDict) {
        switch ($name) {
            case "get": return $o->has($a[0]) ? $o->get($a[0]) : ($a[1] ?? null);
            case "keys": return new PyList(\array_values($o->k));
            case "values": return new PyList(\array_values($o->v));
            case "items":
                $r = [];
                foreach ($o->k as $h => $k) $r[] = new PyList([$k, $o->v[$h]]);
                return new PyList($r);
            case "pop":
                if (!$o->has($a[0]) && \array_key_exists(1, $a)) return $a[1];
                return $o->del($a[0]);
            case "update": foreach ($a[0]->k as $h => $k) $o->set($k, $a[0]->v[$h]); return null;
            case "setdefault":
                if (!$o->has($a[0])) $o->set($a[0], $a[1] ?? null);
                return $o->get($a[0]);
            case "clear": $o->k = []; $o->v = []; return null;
            case "copy": $d = new PyDict(); $d->k = $o->k; $d->v = $o->v; return $d;
        }
    } elseif (\is_object($o) && \method_exists($o, $name)) {
        return $o->$name(...$a);
    }
    throw new AttributeError("object has no attribute '" . $name . "'");
}

function py_sqrt($x): float
{
    if ($x < 0) throw new ValueError("math domain error");
    return \sqrt($x);
}

function py_log($x, $base = null): float
{
    if ($x <= 0) throw new ValueError("math domain error");
    return $base === null ? \log($x) : \log($x) / \log($base);
}

function py_gcd(int $a, int $b): int
{
    $a = \abs($a);
    $b = \abs($b);
    while ($b) [$a, $b] = [$b, $a % $b];
    return $a;
}

function py_choice($a)
{
    $v = py_iter($a);
    if (!$v) throw new IndexError("Cannot choose from an empty sequence");
    return $v[\mt_rand(0, \count($v) - 1)];
}

// ---- fine delle funzioni di supporto ----
}
