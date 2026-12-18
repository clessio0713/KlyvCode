// ---- supporto aggiunto da KlyvCode: riproduce il comportamento di Python in C ----
// (liste e dizionari condivisi come in Python, testo UTF-8, stampa dei valori, eccezioni
// con setjmp/longjmp). Serve GCC o Clang (usa le «statement expression» di GNU C).
// La memoria non viene liberata: il sistema la recupera alla fine del programma.
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdarg.h>
#include <string.h>
#include <math.h>
#include <setjmp.h>
#include <time.h>
#include <errno.h>

/// un valore dentro una lista o un dizionario
typedef union Val { int64_t i; double f; bool b; char *s; void *p; } Val;

/// descrizione di un tipo: serve per stampare, confrontare e cercare i valori
typedef struct PyT {
    char k; // i=int f=float b=bool s=str l=list d=dict o=oggetto e=eccezione
    const struct PyT *a, *b; // elementi (lista) o chiavi e valori (dizionario)
    char *(*str)(void *); // oggetti: testo come str() di Python
} PyT;

typedef struct List { int64_t n, cap; Val *a; const PyT *t; } List;
typedef struct Dict { int64_t n, cap, hcap; Val *k, *v; int64_t *h; const PyT *kt, *vt; } Dict;
typedef struct PyExc { const char *ty; char *msg; } PyExc;
typedef struct PyTry { jmp_buf jb; struct PyTry *prev; } PyTry;

extern const PyT T_i, T_f, T_b, T_s, T_e;
extern PyTry *py_tries;
extern PyExc *py_exc_cur;

/// oggetto usato con . : se è None (NULL) l'errore è AttributeError, come in Python
/// (funzione e non macro con ({ }): così compila anche con il compilatore di Visual Studio)
void *py_nn(void *p);

static inline Val py_vi(int64_t x) { Val v; v.i = x; return v; }
static inline Val py_vf(double x) { Val v; v.f = x; return v; }
static inline Val py_vb(bool x) { Val v; v.i = 0; v.b = x; return v; }
static inline Val py_vs(char *x) { Val v; v.s = x; return v; }
static inline Val py_vp(void *x) { Val v; v.p = x; return v; }

void *py_alloc(size_t n);
void py_add_exc(const char *c, const char *base);
PyExc *py_exc_new(const char *ty, char *msg);
bool py_is(PyExc *e, const char *name);
_Noreturn void py_throw(PyExc *e);
_Noreturn void py_raise(const char *ty, const char *msg);
_Noreturn void py_exit(int64_t code);
void py_print(const char *s);
void py_println(const char *s);
char *py_input(const char *prompt);

char *py_istr(int64_t x);
char *py_fstr(double x);
char *py_bstr(bool x);
char *py_repr(const PyT *t, Val x);
char *py_str(const PyT *t, Val x);
bool py_eq(const PyT *t, Val a, Val b);
int py_cmp(const PyT *t, Val a, Val b);
char *py_fmt(const PyT *t, Val x, const char *spec);

List *py_list_new(const PyT *t);
List *py_list_of(const PyT *t, int64_t n, ...);
int64_t py_list_len(List *l);
Val py_list_get(List *l, int64_t i);
void py_list_set(List *l, int64_t i, Val v);
void py_list_append(List *l, Val v);
void py_list_extend(List *l, List *o);
void py_list_insert(List *l, int64_t i, Val v);
Val py_list_pop(List *l, int64_t i);
int64_t py_list_index(List *l, Val x);
int64_t py_list_count(List *l, Val x);
void py_list_remove(List *l, Val x);
bool py_list_contains(List *l, Val x);
void py_list_reverse(List *l);
void py_list_clear(List *l);
List *py_list_copy(List *l);
List *py_list_slice(List *l, int64_t a, int64_t b);
List *py_concat(List *a, List *b);
List *py_repeat_list(List *a, int64_t n);
List *py_range(int64_t a, int64_t b, int64_t s);
void py_sort(List *l, bool rev);
List *py_sorted(List *l, bool rev);
List *py_reversed(List *l);
Val py_min(List *l);
Val py_max(List *l);
int64_t py_sum_i(List *l);
double py_sum_f(List *l);
Val py_choice(List *l);

Dict *py_dict_new(const PyT *kt, const PyT *vt);
Dict *py_dict_with(Dict *d, Val k, Val v);
void py_dict_set(Dict *d, Val k, Val v);
Val py_dict_get(Dict *d, Val k);
Val py_dict_get_or(Dict *d, Val k, Val def);
bool py_dict_has(Dict *d, Val k);
int64_t py_dict_len(Dict *d);
List *py_dict_keys(Dict *d);
List *py_dict_values(Dict *d);
Val py_dict_pop(Dict *d, Val k);
void py_dict_clear(Dict *d);
void py_dict_update(Dict *d, Dict *o);

char *py_cat(const char *a, const char *b);
char *py_cat_n(int n, ...);
char *py_join_n(const char *sep, int n, ...);
char *py_join(const char *sep, List *l);
bool py_streq(const char *a, const char *b);
int64_t py_len(const char *s);
char *py_char_at(const char *s, int64_t i);
char *py_str_slice(const char *s, int64_t a, int64_t b);
List *py_chars(const char *s);
bool py_contains(const char *s, const char *x);
int64_t py_find(const char *s, const char *x);
int64_t py_sindex(const char *s, const char *x);
int64_t py_count(const char *s, const char *x);
List *py_split(const char *s);
List *py_split_sep(const char *s, const char *sep);
char *py_replace(const char *s, const char *a, const char *b);
char *py_repeat(const char *s, int64_t n);
char *py_strip(const char *s, const char *chars, int how);
bool py_startswith(const char *s, const char *x);
bool py_endswith(const char *s, const char *x);
char *py_upper(const char *s);
char *py_lower(const char *s);
bool py_isdigit(const char *s);
bool py_isalpha(const char *s);
bool py_isspace(const char *s);
bool py_isupper(const char *s);
bool py_islower(const char *s);
char *py_title(const char *s);
char *py_capitalize(const char *s);
char *py_ljust(const char *s, int64_t w);
char *py_rjust(const char *s, int64_t w);
char *py_center(const char *s, int64_t w);
char *py_zfill(const char *s, int64_t w);
int64_t py_ord(const char *s);
char *py_chr(int64_t c);

int64_t py_int(const char *s);
double py_float(const char *s);
double py_div(double a, double b);
int64_t py_floordiv(int64_t a, int64_t b);
double py_floordiv_f(double a, double b);
int64_t py_mod(int64_t a, int64_t b);
double py_mod_f(double a, double b);
int64_t py_mul(int64_t a, int64_t b);
int64_t py_ipow(int64_t b, int64_t e);
int64_t py_abs_i(int64_t x);
int64_t py_round(double x);
double py_round_n(double x, int64_t n);
double py_sqrt(double x);
double py_log(double x);
int64_t py_gcd(int64_t a, int64_t b);
void py_seed(int64_t x);
double py_random(void);
int64_t py_randint(int64_t a, int64_t b);
void py_init(void);
void py_flush(void);
// ==== IMPLEMENTAZIONE ====
// ---- supporto aggiunto da KlyvCode (continua): le funzioni che riproducono Python ----

const PyT T_i = {'i', 0, 0, 0}, T_f = {'f', 0, 0, 0}, T_b = {'b', 0, 0, 0}, T_s = {'s', 0, 0, 0}, T_e = {'e', 0, 0, 0};
PyTry *py_tries = NULL;
PyExc *py_exc_cur = NULL;

void *py_alloc(size_t n) {
    void *p = calloc(1, n ? n : 1);
    if (!p) {
        fputs("MemoryError\n", stderr);
        exit(1);
    }
    return p;
}
static char *py_sdup(const char *s, size_t n) {
    char *r = py_alloc(n + 1);
    memcpy(r, s, n);
    r[n] = 0;
    return r;
}

// ---------------------------------------------------------------- eccezioni

static const char *py_parents[][2] = {
    {"ValueError", "Exception"}, {"ZeroDivisionError", "ArithmeticError"}, {"OverflowError", "ArithmeticError"},
    {"ArithmeticError", "Exception"}, {"IndexError", "LookupError"}, {"KeyError", "LookupError"},
    {"LookupError", "Exception"}, {"TypeError", "Exception"}, {"RuntimeError", "Exception"},
    {"EOFError", "Exception"}, {"AssertionError", "Exception"}, {"AttributeError", "Exception"}};
static const char *(*py_user_parents)[2] = NULL;
static int py_n_user = 0;

void py_add_exc(const char *c, const char *base) {
    py_user_parents = realloc((void *)py_user_parents, sizeof(*py_user_parents) * (py_n_user + 1));
    py_user_parents[py_n_user][0] = c;
    py_user_parents[py_n_user][1] = base;
    py_n_user++;
}
static const char *py_parent(const char *t) {
    for (size_t i = 0; i < sizeof(py_parents) / sizeof(py_parents[0]); i++)
        if (!strcmp(py_parents[i][0], t)) return py_parents[i][1];
    for (int i = 0; i < py_n_user; i++)
        if (!strcmp(py_user_parents[i][0], t)) return py_user_parents[i][1];
    return NULL;
}
PyExc *py_exc_new(const char *ty, char *msg) {
    PyExc *e = py_alloc(sizeof(PyExc));
    e->ty = ty;
    e->msg = msg;
    return e;
}
bool py_is(PyExc *e, const char *name) {
    for (const char *t = e->ty; t; t = py_parent(t))
        if (!strcmp(t, name)) return true;
    return !strcmp(name, "Exception");
}
/// un errore: va al try più vicino; senza try si scrive come Python e il programma esce con 1
_Noreturn void py_throw(PyExc *e) {
    if (!py_tries) {
        py_flush();
        fprintf(stderr, "Traceback (most recent call last):\n%s: %s\n", e->ty, e->msg);
        exit(1);
    }
    py_exc_cur = e;
    longjmp(py_tries->jb, 1);
}
_Noreturn void py_raise(const char *ty, const char *msg) {
    py_throw(py_exc_new(ty, py_sdup(msg, strlen(msg))));
}
void *py_nn(void *p) {
    if (!p) py_raise("AttributeError", "'NoneType' object has no attribute");
    return p;
}

// ---------------------------------------------------------------- ingresso e uscita

static char py_obuf[1 << 16];
static size_t py_on = 0;
void py_flush(void) {
    fwrite(py_obuf, 1, py_on, stdout);
    py_on = 0;
    fflush(stdout);
}
void py_print(const char *s) {
    size_t n = strlen(s);
    if (py_on + n > sizeof(py_obuf)) py_flush();
    if (n > sizeof(py_obuf)) {
        fwrite(s, 1, n, stdout);
        return;
    }
    memcpy(py_obuf + py_on, s, n);
    py_on += n;
}
void py_println(const char *s) {
    py_print(s);
    py_print("\n");
}
_Noreturn void py_exit(int64_t code) {
    py_flush();
    exit((int)code);
}
char *py_input(const char *prompt) {
    py_print(prompt);
    py_flush();
    size_t cap = 128, n = 0;
    char *b = py_alloc(cap);
    int c;
    while ((c = getchar()) != EOF && c != '\n') {
        if (n + 2 > cap) {
            cap *= 2;
            b = realloc(b, cap);
        }
        b[n++] = (char)c;
    }
    if (c == EOF && n == 0) py_raise("EOFError", "EOF when reading a line");
    if (n > 0 && b[n - 1] == '\r') n--;
    b[n] = 0;
    return b;
}
void py_init(void) {
    srand((unsigned)time(NULL));
}

// ---------------------------------------------------------------- testo dei valori

char *py_istr(int64_t x) {
    char b[24];
    int n = 0;
    uint64_t u = x < 0 ? (uint64_t)0 - (uint64_t)x : (uint64_t)x;
    do {
        b[n++] = (char)('0' + u % 10);
        u /= 10;
    } while (u);
    if (x < 0) b[n++] = '-';
    char *r = py_alloc(n + 1);
    for (int i = 0; i < n; i++) r[i] = b[n - 1 - i];
    return r;
}
/// numero decimale scritto come in Python: le cifre più brevi che ridanno lo stesso numero
char *py_fstr(double x) {
    if (isnan(x)) return "nan";
    if (isinf(x)) return x > 0 ? "inf" : "-inf";
    if (x == 0) return signbit(x) ? "-0.0" : "0.0";
    char b[40];
    int p;
    for (p = 1; p <= 17; p++) {
        snprintf(b, sizeof b, "%.*e", p - 1, x);
        if (strtod(b, NULL) == x) break;
    }
    // b = [-]d.ddde±XX
    char dig[24];
    int nd = 0;
    bool neg = b[0] == '-';
    char *q = b + (neg ? 1 : 0);
    for (; *q && *q != 'e'; q++)
        if (*q >= '0' && *q <= '9') dig[nd++] = *q;
    int e = atoi(q + 1);
    while (nd > 1 && dig[nd - 1] == '0') nd--;
    char o[64];
    int k = 0;
    if (neg) o[k++] = '-';
    if (e >= 16 || e < -4) {
        o[k++] = dig[0];
        if (nd > 1) {
            o[k++] = '.';
            for (int i = 1; i < nd; i++) o[k++] = dig[i];
        }
        k += snprintf(o + k, sizeof o - k, "e%c%02d", e < 0 ? '-' : '+', e < 0 ? -e : e);
    } else if (e < 0) {
        o[k++] = '0';
        o[k++] = '.';
        for (int i = 0; i < -e - 1; i++) o[k++] = '0';
        for (int i = 0; i < nd; i++) o[k++] = dig[i];
    } else {
        for (int i = 0; i <= e; i++) o[k++] = i < nd ? dig[i] : '0';
        o[k++] = '.';
        if (nd > e + 1)
            for (int i = e + 1; i < nd; i++) o[k++] = dig[i];
        else
            o[k++] = '0';
    }
    o[k] = 0;
    return py_sdup(o, k);
}
char *py_bstr(bool x) {
    return x ? "True" : "False";
}
static char *py_repr_str(const char *v) {
    char q = (strchr(v, '\'') && !strchr(v, '"')) ? '"' : '\'';
    size_t n = strlen(v);
    char *r = py_alloc(n * 2 + 3), *o = r;
    *o++ = q;
    for (const char *c = v; *c; c++) {
        switch (*c) {
        case '\\': *o++ = '\\'; *o++ = '\\'; break;
        case '\n': *o++ = '\\'; *o++ = 'n'; break;
        case '\t': *o++ = '\\'; *o++ = 't'; break;
        case '\r': *o++ = '\\'; *o++ = 'r'; break;
        case '\'':
            if (q == '\'') *o++ = '\\';
            *o++ = '\'';
            break;
        default: *o++ = *c;
        }
    }
    *o++ = q;
    *o = 0;
    return r;
}
char *py_repr(const PyT *t, Val x) {
    switch (t->k) {
    case 'i': return py_istr(x.i);
    case 'f': return py_fstr(x.f);
    case 'b': return py_bstr(x.b);
    case 's': return py_repr_str(x.s);
    case 'e': {
        PyExc *e = x.p;
        return py_cat_n(4, e->ty, "(", py_repr_str(e->msg), ")");
    }
    case 'l': {
        List *l = x.p;
        char *r = "[";
        for (int64_t i = 0; i < l->n; i++) r = py_cat_n(3, r, i ? ", " : "", py_repr(t->a, l->a[i]));
        return py_cat(r, "]");
    }
    case 'd': {
        Dict *d = x.p;
        char *r = "{";
        for (int64_t i = 0; i < d->n; i++)
            r = py_cat_n(5, r, i ? ", " : "", py_repr(t->a, d->k[i]), ": ", py_repr(t->b, d->v[i]));
        return py_cat(r, "}");
    }
    case 'o': return t->str(x.p);
    }
    return "?";
}
char *py_str(const PyT *t, Val x) {
    if (t->k == 's') return x.s;
    if (t->k == 'e') return ((PyExc *)x.p)->msg;
    return py_repr(t, x);
}
bool py_eq(const PyT *t, Val a, Val b) {
    switch (t->k) {
    case 'i': return a.i == b.i;
    case 'f': return a.f == b.f;
    case 'b': return a.b == b.b;
    case 's': return !strcmp(a.s, b.s);
    case 'l': {
        List *x = a.p, *y = b.p;
        if (x->n != y->n) return false;
        for (int64_t i = 0; i < x->n; i++)
            if (!py_eq(t->a, x->a[i], y->a[i])) return false;
        return true;
    }
    case 'd': {
        Dict *x = a.p, *y = b.p;
        if (x->n != y->n) return false;
        for (int64_t i = 0; i < x->n; i++) {
            if (!py_dict_has(y, x->k[i]) || !py_eq(t->b, x->v[i], py_dict_get(y, x->k[i]))) return false;
        }
        return true;
    }
    }
    return a.p == b.p;
}
int py_cmp(const PyT *t, Val a, Val b) {
    switch (t->k) {
    case 'i': return (a.i > b.i) - (a.i < b.i);
    case 'f': return (a.f > b.f) - (a.f < b.f);
    case 'b': return (a.b > b.b) - (a.b < b.b);
    case 's': {
        int c = strcmp(a.s, b.s);
        return (c > 0) - (c < 0);
    }
    case 'l': {
        List *x = a.p, *y = b.p;
        for (int64_t i = 0; i < x->n && i < y->n; i++) {
            int c = py_cmp(t->a, x->a[i], y->a[i]);
            if (c) return c;
        }
        return (x->n > y->n) - (x->n < y->n);
    }
    }
    py_raise("TypeError", "'<' not supported between instances");
}

/// formato delle f-string: [allineamento][0][larghezza][.decimali][f|d|s]
char *py_fmt(const PyT *t, Val x, const char *spec) {
    char al = 0, kind = 0;
    bool zero = false;
    int w = 0, prec = -1;
    const char *p = spec;
    if (*p && strchr("<>^", *p)) al = *p++;
    if (*p == '0') {
        zero = true;
        p++;
    }
    while (*p >= '0' && *p <= '9') w = w * 10 + (*p++ - '0');
    if (*p == '.') {
        p++;
        prec = 0;
        while (*p >= '0' && *p <= '9') prec = prec * 10 + (*p++ - '0');
    }
    if (*p) kind = *p;
    bool num = t->k == 'i' || t->k == 'f';
    char *s;
    if (prec >= 0 || kind == 'f') {
        double f = t->k == 'i' ? (double)x.i : x.f;
        int n = snprintf(NULL, 0, "%.*f", prec < 0 ? 6 : prec, f);
        s = py_alloc(n + 1);
        snprintf(s, n + 1, "%.*f", prec < 0 ? 6 : prec, f);
    } else {
        s = py_str(t, x);
    }
    int n = (int)py_len(s);
    if (n >= w) return s;
    if (zero && num && !al) {
        if (s[0] == '-') return py_cat_n(3, "-", py_repeat("0", w - n), s + 1);
        return py_cat(py_repeat("0", w - n), s);
    }
    if (!al) al = num ? '>' : '<';
    if (al == '>') return py_cat(py_repeat(" ", w - n), s);
    if (al == '<') return py_cat(s, py_repeat(" ", w - n));
    int l = (w - n) / 2;
    return py_cat_n(3, py_repeat(" ", l), s, py_repeat(" ", w - n - l));
}

// ---------------------------------------------------------------- liste (condivise come in Python)

List *py_list_new(const PyT *t) {
    List *l = py_alloc(sizeof(List));
    l->t = t;
    return l;
}
static void py_list_grow(List *l, int64_t n) {
    if (n <= l->cap) return;
    int64_t c = l->cap ? l->cap * 2 : 8;
    while (c < n) c *= 2;
    l->a = realloc(l->a, sizeof(Val) * c);
    l->cap = c;
}
List *py_list_of(const PyT *t, int64_t n, ...) {
    List *l = py_list_new(t);
    py_list_grow(l, n);
    va_list ap;
    va_start(ap, n);
    for (int64_t i = 0; i < n; i++) l->a[i] = va_arg(ap, Val);
    va_end(ap);
    l->n = n;
    return l;
}
int64_t py_list_len(List *l) {
    return l->n;
}
static int64_t py_pos(int64_t n, int64_t i, const char *what) {
    int64_t j = i < 0 ? i + n : i;
    if (j < 0 || j >= n) py_raise("IndexError", what);
    return j;
}
Val py_list_get(List *l, int64_t i) {
    return l->a[py_pos(l->n, i, "list index out of range")];
}
void py_list_set(List *l, int64_t i, Val v) {
    l->a[py_pos(l->n, i, "list assignment index out of range")] = v;
}
void py_list_append(List *l, Val v) {
    py_list_grow(l, l->n + 1);
    l->a[l->n++] = v;
}
void py_list_extend(List *l, List *o) {
    int64_t n = o->n;
    py_list_grow(l, l->n + n);
    memmove(l->a + l->n, o->a, sizeof(Val) * n);
    l->n += n;
}
void py_list_insert(List *l, int64_t i, Val v) {
    int64_t j = i < 0 ? (i + l->n < 0 ? 0 : i + l->n) : (i > l->n ? l->n : i);
    py_list_grow(l, l->n + 1);
    memmove(l->a + j + 1, l->a + j, sizeof(Val) * (l->n - j));
    l->a[j] = v;
    l->n++;
}
Val py_list_pop(List *l, int64_t i) {
    if (l->n == 0) py_raise("IndexError", "pop from empty list");
    int64_t j = py_pos(l->n, i, "pop index out of range");
    Val v = l->a[j];
    memmove(l->a + j, l->a + j + 1, sizeof(Val) * (l->n - j - 1));
    l->n--;
    return v;
}
int64_t py_list_index(List *l, Val x) {
    for (int64_t i = 0; i < l->n; i++)
        if (py_eq(l->t, l->a[i], x)) return i;
    py_throw(py_exc_new("ValueError", py_cat(py_repr(l->t, x), " is not in list")));
}
int64_t py_list_count(List *l, Val x) {
    int64_t c = 0;
    for (int64_t i = 0; i < l->n; i++) c += py_eq(l->t, l->a[i], x);
    return c;
}
void py_list_remove(List *l, Val x) {
    for (int64_t i = 0; i < l->n; i++)
        if (py_eq(l->t, l->a[i], x)) {
            py_list_pop(l, i);
            return;
        }
    py_raise("ValueError", "list.remove(x): x not in list");
}
bool py_list_contains(List *l, Val x) {
    for (int64_t i = 0; i < l->n; i++)
        if (py_eq(l->t, l->a[i], x)) return true;
    return false;
}
void py_list_reverse(List *l) {
    for (int64_t i = 0, j = l->n - 1; i < j; i++, j--) {
        Val t = l->a[i];
        l->a[i] = l->a[j];
        l->a[j] = t;
    }
}
void py_list_clear(List *l) {
    l->n = 0;
}
List *py_list_copy(List *l) {
    List *r = py_list_new(l->t);
    py_list_extend(r, l);
    return r;
}
static void py_slice_idx(int64_t *a, int64_t *b, int64_t n) {
    if (*a < 0) *a += n;
    if (*b < 0) *b += n;
    *a = *a < 0 ? 0 : (*a > n ? n : *a);
    *b = *b < 0 ? 0 : (*b > n ? n : *b);
    if (*b < *a) *b = *a;
}
List *py_list_slice(List *l, int64_t a, int64_t b) {
    py_slice_idx(&a, &b, l->n);
    List *r = py_list_new(l->t);
    py_list_grow(r, b - a);
    memcpy(r->a, l->a + a, sizeof(Val) * (b - a));
    r->n = b - a;
    return r;
}
List *py_concat(List *a, List *b) {
    List *r = py_list_copy(a);
    py_list_extend(r, b);
    return r;
}
List *py_repeat_list(List *a, int64_t n) {
    List *r = py_list_new(a->t);
    for (int64_t i = 0; i < n; i++) py_list_extend(r, a);
    return r;
}
List *py_range(int64_t a, int64_t b, int64_t s) {
    if (s == 0) py_raise("ValueError", "range() arg 3 must not be zero");
    List *r = py_list_new(&T_i);
    for (int64_t i = a; (s > 0 && i < b) || (s < 0 && i > b); i += s) py_list_append(r, py_vi(i));
    return r;
}
/// ordinamento stabile (come Python): fusione
static void py_msort(Val *a, Val *t, int64_t n, const PyT *ty, bool rev) {
    if (n < 2) return;
    int64_t m = n / 2;
    py_msort(a, t, m, ty, rev);
    py_msort(a + m, t, n - m, ty, rev);
    int64_t i = 0, j = m, k = 0;
    while (i < m && j < n) {
        int c = py_cmp(ty, a[j], a[i]);
        if (rev ? c > 0 : c < 0)
            t[k++] = a[j++];
        else
            t[k++] = a[i++];
    }
    while (i < m) t[k++] = a[i++];
    while (j < n) t[k++] = a[j++];
    memcpy(a, t, sizeof(Val) * n);
}
void py_sort(List *l, bool rev) {
    Val *t = py_alloc(sizeof(Val) * (l->n + 1));
    py_msort(l->a, t, l->n, l->t, rev);
    free(t);
}
List *py_sorted(List *l, bool rev) {
    List *r = py_list_copy(l);
    py_sort(r, rev);
    return r;
}
List *py_reversed(List *l) {
    List *r = py_list_copy(l);
    py_list_reverse(r);
    return r;
}
Val py_min(List *l) {
    if (!l->n) py_raise("ValueError", "min() arg is an empty sequence");
    Val m = l->a[0];
    for (int64_t i = 1; i < l->n; i++)
        if (py_cmp(l->t, l->a[i], m) < 0) m = l->a[i];
    return m;
}
Val py_max(List *l) {
    if (!l->n) py_raise("ValueError", "max() arg is an empty sequence");
    Val m = l->a[0];
    for (int64_t i = 1; i < l->n; i++)
        if (py_cmp(l->t, l->a[i], m) > 0) m = l->a[i];
    return m;
}
int64_t py_sum_i(List *l) {
    int64_t s = 0;
    for (int64_t i = 0; i < l->n; i++) s += l->a[i].i;
    return s;
}
double py_sum_f(List *l) {
    double s = 0;
    for (int64_t i = 0; i < l->n; i++) s += l->a[i].f;
    return s;
}
Val py_choice(List *l) {
    if (!l->n) py_raise("IndexError", "Cannot choose from an empty sequence");
    return l->a[py_randint(0, l->n - 1)];
}

// ---------------------------------------------------------------- dizionari (con l'ordine di inserimento)

static uint64_t py_hash(const PyT *t, Val k) {
    uint64_t h = 1469598103934665603ULL;
    if (t->k == 's') {
        for (const unsigned char *c = (const unsigned char *)k.s; *c; c++) h = (h ^ *c) * 1099511628211ULL;
        return h;
    }
    uint64_t x = t->k == 'f' ? (k.f == 0 ? 0 : (uint64_t)k.i) : t->k == 'b' ? (uint64_t)k.b : (uint64_t)k.i;
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    return x ^ (x >> 33);
}
static int64_t py_dict_find(Dict *d, Val k) {
    if (!d->hcap) return -1;
    uint64_t m = (uint64_t)d->hcap - 1;
    for (uint64_t j = py_hash(d->kt, k) & m;; j = (j + 1) & m) {
        int64_t i = d->h[j];
        if (i < 0) return -1;
        if (py_eq(d->kt, d->k[i], k)) return i;
    }
}
static void py_dict_reindex(Dict *d) {
    d->h = realloc(d->h, sizeof(int64_t) * d->hcap);
    for (int64_t j = 0; j < d->hcap; j++) d->h[j] = -1;
    uint64_t m = (uint64_t)d->hcap - 1;
    for (int64_t i = 0; i < d->n; i++) {
        uint64_t j = py_hash(d->kt, d->k[i]) & m;
        while (d->h[j] >= 0) j = (j + 1) & m;
        d->h[j] = i;
    }
}
Dict *py_dict_new(const PyT *kt, const PyT *vt) {
    Dict *d = py_alloc(sizeof(Dict));
    d->kt = kt;
    d->vt = vt;
    return d;
}
void py_dict_set(Dict *d, Val k, Val v) {
    int64_t i = py_dict_find(d, k);
    if (i >= 0) {
        d->v[i] = v;
        return;
    }
    if (d->n + 1 > d->cap) {
        d->cap = d->cap ? d->cap * 2 : 8;
        d->k = realloc(d->k, sizeof(Val) * d->cap);
        d->v = realloc(d->v, sizeof(Val) * d->cap);
    }
    d->k[d->n] = k;
    d->v[d->n] = v;
    d->n++;
    if (d->n * 2 > d->hcap) {
        d->hcap = d->hcap ? d->hcap * 2 : 16;
        while (d->n * 2 > d->hcap) d->hcap *= 2;
        py_dict_reindex(d);
    } else {
        uint64_t m = (uint64_t)d->hcap - 1, j = py_hash(d->kt, k) & m;
        while (d->h[j] >= 0) j = (j + 1) & m;
        d->h[j] = d->n - 1;
    }
}
Dict *py_dict_with(Dict *d, Val k, Val v) {
    py_dict_set(d, k, v);
    return d;
}
Val py_dict_get(Dict *d, Val k) {
    int64_t i = py_dict_find(d, k);
    if (i < 0) py_throw(py_exc_new("KeyError", py_repr(d->kt, k)));
    return d->v[i];
}
Val py_dict_get_or(Dict *d, Val k, Val def) {
    int64_t i = py_dict_find(d, k);
    return i < 0 ? def : d->v[i];
}
bool py_dict_has(Dict *d, Val k) {
    return py_dict_find(d, k) >= 0;
}
int64_t py_dict_len(Dict *d) {
    return d->n;
}
List *py_dict_keys(Dict *d) {
    List *r = py_list_new(d->kt);
    for (int64_t i = 0; i < d->n; i++) py_list_append(r, d->k[i]);
    return r;
}
List *py_dict_values(Dict *d) {
    List *r = py_list_new(d->vt);
    for (int64_t i = 0; i < d->n; i++) py_list_append(r, d->v[i]);
    return r;
}
Val py_dict_pop(Dict *d, Val k) {
    int64_t i = py_dict_find(d, k);
    if (i < 0) py_throw(py_exc_new("KeyError", py_repr(d->kt, k)));
    Val v = d->v[i];
    memmove(d->k + i, d->k + i + 1, sizeof(Val) * (d->n - i - 1));
    memmove(d->v + i, d->v + i + 1, sizeof(Val) * (d->n - i - 1));
    d->n--;
    py_dict_reindex(d);
    return v;
}
void py_dict_clear(Dict *d) {
    d->n = 0;
    if (d->hcap) py_dict_reindex(d);
}
void py_dict_update(Dict *d, Dict *o) {
    int64_t n = o->n;
    for (int64_t i = 0; i < n; i++) py_dict_set(d, o->k[i], o->v[i]);
}

// ---------------------------------------------------------------- testo (UTF-8: gli indici contano i caratteri)

char *py_cat(const char *a, const char *b) {
    size_t x = strlen(a), y = strlen(b);
    char *r = py_alloc(x + y + 1);
    memcpy(r, a, x);
    memcpy(r + x, b, y + 1);
    return r;
}
char *py_cat_n(int n, ...) {
    va_list ap;
    size_t tot = 0;
    va_start(ap, n);
    for (int i = 0; i < n; i++) tot += strlen(va_arg(ap, const char *));
    va_end(ap);
    char *r = py_alloc(tot + 1), *o = r;
    va_start(ap, n);
    for (int i = 0; i < n; i++) {
        const char *s = va_arg(ap, const char *);
        size_t k = strlen(s);
        memcpy(o, s, k);
        o += k;
    }
    va_end(ap);
    *o = 0;
    return r;
}
char *py_join_n(const char *sep, int n, ...) {
    va_list ap;
    char *r = "";
    va_start(ap, n);
    for (int i = 0; i < n; i++) r = py_cat_n(3, r, i ? sep : "", va_arg(ap, const char *));
    va_end(ap);
    return r;
}
char *py_join(const char *sep, List *l) {
    size_t tot = 1, k = strlen(sep);
    for (int64_t i = 0; i < l->n; i++) tot += strlen(l->a[i].s) + k;
    char *r = py_alloc(tot), *o = r;
    for (int64_t i = 0; i < l->n; i++) {
        if (i) {
            memcpy(o, sep, k);
            o += k;
        }
        size_t m = strlen(l->a[i].s);
        memcpy(o, l->a[i].s, m);
        o += m;
    }
    *o = 0;
    return r;
}
bool py_streq(const char *a, const char *b) {
    return !strcmp(a, b);
}
static int py_u8len(unsigned char c) {
    return c < 0x80 ? 1 : c < 0xE0 ? 2 : c < 0xF0 ? 3 : 4;
}
int64_t py_len(const char *s) {
    int64_t n = 0;
    for (; *s; s++) n += ((unsigned char)*s & 0xC0) != 0x80;
    return n;
}
/// posizione in byte del carattere i (o la fine)
static const char *py_u8at(const char *s, int64_t i) {
    while (*s && i > 0) {
        s += py_u8len((unsigned char)*s);
        i--;
    }
    return s;
}
char *py_char_at(const char *s, int64_t i) {
    int64_t n = py_len(s), j = i < 0 ? i + n : i;
    if (j < 0 || j >= n) py_raise("IndexError", "string index out of range");
    const char *p = py_u8at(s, j);
    return py_sdup(p, py_u8len((unsigned char)*p));
}
char *py_str_slice(const char *s, int64_t a, int64_t b) {
    py_slice_idx(&a, &b, py_len(s));
    const char *p = py_u8at(s, a), *q = py_u8at(p, b - a);
    return py_sdup(p, q - p);
}
List *py_chars(const char *s) {
    List *r = py_list_new(&T_s);
    while (*s) {
        int k = py_u8len((unsigned char)*s);
        py_list_append(r, py_vs(py_sdup(s, k)));
        s += k;
    }
    return r;
}
bool py_contains(const char *s, const char *x) {
    return strstr(s, x) != NULL;
}
int64_t py_find(const char *s, const char *x) {
    const char *p = strstr(s, x);
    if (!p) return -1;
    int64_t n = 0;
    for (const char *c = s; c < p; c++) n += ((unsigned char)*c & 0xC0) != 0x80;
    return n;
}
int64_t py_sindex(const char *s, const char *x) {
    int64_t i = py_find(s, x);
    if (i < 0) py_raise("ValueError", "substring not found");
    return i;
}
int64_t py_count(const char *s, const char *x) {
    if (!*x) return py_len(s) + 1;
    int64_t n = 0;
    size_t k = strlen(x);
    for (const char *p = strstr(s, x); p; p = strstr(p + k, x)) n++;
    return n;
}
static bool py_ws(char c) {
    return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\v' || c == '\f';
}
List *py_split(const char *s) {
    List *r = py_list_new(&T_s);
    while (*s) {
        while (*s && py_ws(*s)) s++;
        if (!*s) break;
        const char *b = s;
        while (*s && !py_ws(*s)) s++;
        py_list_append(r, py_vs(py_sdup(b, s - b)));
    }
    return r;
}
List *py_split_sep(const char *s, const char *sep) {
    if (!*sep) py_raise("ValueError", "empty separator");
    List *r = py_list_new(&T_s);
    size_t k = strlen(sep);
    const char *p;
    while ((p = strstr(s, sep))) {
        py_list_append(r, py_vs(py_sdup(s, p - s)));
        s = p + k;
    }
    py_list_append(r, py_vs(py_sdup(s, strlen(s))));
    return r;
}
char *py_replace(const char *s, const char *a, const char *b) {
    if (!*a) {
        // come Python: b tra ogni carattere, all'inizio e alla fine
        char *r = py_cat("", b);
        while (*s) {
            int k = py_u8len((unsigned char)*s);
            r = py_cat_n(3, r, py_sdup(s, k), b);
            s += k;
        }
        return r;
    }
    char *r = "";
    size_t k = strlen(a);
    const char *p;
    while ((p = strstr(s, a))) {
        r = py_cat_n(3, r, py_sdup(s, p - s), b);
        s = p + k;
    }
    return py_cat(r, s);
}
char *py_repeat(const char *s, int64_t n) {
    if (n <= 0) return "";
    size_t k = strlen(s);
    char *r = py_alloc(k * n + 1);
    for (int64_t i = 0; i < n; i++) memcpy(r + k * i, s, k);
    return r;
}
static bool py_inset(const char *p, int k, const char *chars) {
    if (!chars) return k == 1 && py_ws(*p);
    for (const char *c = chars; *c; c += py_u8len((unsigned char)*c))
        if (py_u8len((unsigned char)*c) == k && !memcmp(c, p, k)) return true;
    return false;
}
/// how: 0 = strip, 1 = lstrip, 2 = rstrip; chars NULL = spazi
char *py_strip(const char *s, const char *chars, int how) {
    const char *b = s, *e = s + strlen(s);
    if (how != 2)
        while (b < e && py_inset(b, py_u8len((unsigned char)*b), chars)) b += py_u8len((unsigned char)*b);
    if (how != 1)
        while (e > b) {
            const char *p = e - 1;
            while (p > b && ((unsigned char)*p & 0xC0) == 0x80) p--;
            if (!py_inset(p, (int)(e - p), chars)) break;
            e = p;
        }
    return py_sdup(b, e - b);
}
bool py_startswith(const char *s, const char *x) {
    return !strncmp(s, x, strlen(x));
}
bool py_endswith(const char *s, const char *x) {
    size_t a = strlen(s), b = strlen(x);
    return a >= b && !memcmp(s + a - b, x, b);
}
/// maiuscole e minuscole: alfabeto inglese e lettere accentate dell'Europa occidentale (Latin-1)
static int py_cp(const char *p) {
    unsigned char c = (unsigned char)p[0];
    if (c < 0x80) return c;
    if (c >= 0xC0 && c < 0xE0) return ((c & 0x1F) << 6) | ((unsigned char)p[1] & 0x3F);
    return -1;
}
static int py_case(int cp, bool up) {
    if (up && cp >= 'a' && cp <= 'z') return cp - 32;
    if (!up && cp >= 'A' && cp <= 'Z') return cp + 32;
    if (up && cp >= 0xE0 && cp <= 0xFE && cp != 0xF7) return cp - 32;
    if (!up && cp >= 0xC0 && cp <= 0xDE && cp != 0xD7) return cp + 32;
    return cp;
}
static bool py_letter(int cp) {
    return (cp >= 'a' && cp <= 'z') || (cp >= 'A' && cp <= 'Z') || (cp >= 0xC0 && cp <= 0xFF && cp != 0xD7 && cp != 0xF7);
}
static char *py_map_case(const char *s, int mode) {
    // mode: 0 minuscole, 1 maiuscole, 2 titolo, 3 iniziale maiuscola
    size_t n = strlen(s);
    char *r = py_alloc(n + 1), *o = r;
    bool prev = false, first = true;
    while (*s) {
        int k = py_u8len((unsigned char)*s), cp = py_cp(s);
        if (cp >= 0) {
            bool up = mode == 1 || (mode == 2 && !prev && py_letter(cp)) || (mode == 3 && first);
            int c2 = py_case(cp, up);
            if (c2 < 0x80)
                *o++ = (char)c2;
            else {
                *o++ = (char)(0xC0 | (c2 >> 6));
                *o++ = (char)(0x80 | (c2 & 0x3F));
            }
            prev = py_letter(cp);
        } else {
            memcpy(o, s, k);
            o += k;
            prev = true;
        }
        first = false;
        s += k;
    }
    *o = 0;
    return r;
}
char *py_upper(const char *s) {
    return py_map_case(s, 1);
}
char *py_lower(const char *s) {
    return py_map_case(s, 0);
}
char *py_title(const char *s) {
    return py_map_case(s, 2);
}
char *py_capitalize(const char *s) {
    return py_map_case(s, 3);
}
bool py_isdigit(const char *s) {
    if (!*s) return false;
    for (; *s; s++)
        if (*s < '0' || *s > '9') return false;
    return true;
}
bool py_isalpha(const char *s) {
    if (!*s) return false;
    while (*s) {
        int cp = py_cp(s);
        if (cp >= 0 && !py_letter(cp)) return false;
        s += py_u8len((unsigned char)*s);
    }
    return true;
}
bool py_isspace(const char *s) {
    if (!*s) return false;
    for (; *s; s++)
        if (!py_ws(*s)) return false;
    return true;
}
bool py_isupper(const char *s) {
    return strcmp(s, py_lower(s)) && !strcmp(s, py_upper(s));
}
bool py_islower(const char *s) {
    return strcmp(s, py_upper(s)) && !strcmp(s, py_lower(s));
}
char *py_ljust(const char *s, int64_t w) {
    return py_cat(s, py_repeat(" ", w - py_len(s)));
}
char *py_rjust(const char *s, int64_t w) {
    return py_cat(py_repeat(" ", w - py_len(s)), s);
}
char *py_center(const char *s, int64_t w) {
    int64_t n = py_len(s);
    if (n >= w) return (char *)s;
    int64_t t = w - n, l = t / 2;
    if (t % 2 == 1 && w % 2 == 1) l++;
    return py_cat_n(3, py_repeat(" ", l), s, py_repeat(" ", t - l));
}
char *py_zfill(const char *s, int64_t w) {
    int64_t n = py_len(s);
    if (n >= w) return (char *)s;
    if (*s == '-' || *s == '+') return py_cat_n(3, py_sdup(s, 1), py_repeat("0", w - n), s + 1);
    return py_cat(py_repeat("0", w - n), s);
}
int64_t py_ord(const char *s) {
    unsigned char c = (unsigned char)*s;
    int k = py_u8len(c);
    int64_t cp = k == 1 ? c : c & (0xFF >> (k + 1));
    for (int i = 1; i < k; i++) cp = (cp << 6) | ((unsigned char)s[i] & 0x3F);
    return cp;
}
char *py_chr(int64_t c) {
    char b[5] = {0};
    if (c < 0x80)
        b[0] = (char)c;
    else if (c < 0x800) {
        b[0] = (char)(0xC0 | (c >> 6));
        b[1] = (char)(0x80 | (c & 0x3F));
    } else if (c < 0x10000) {
        b[0] = (char)(0xE0 | (c >> 12));
        b[1] = (char)(0x80 | ((c >> 6) & 0x3F));
        b[2] = (char)(0x80 | (c & 0x3F));
    } else {
        b[0] = (char)(0xF0 | (c >> 18));
        b[1] = (char)(0x80 | ((c >> 12) & 0x3F));
        b[2] = (char)(0x80 | ((c >> 6) & 0x3F));
        b[3] = (char)(0x80 | (c & 0x3F));
    }
    return py_sdup(b, strlen(b));
}

// ---------------------------------------------------------------- numeri

int64_t py_int(const char *s) {
    char *t = py_strip(s, NULL, 0), *o = t;
    for (char *c = t; *c; c++)
        if (*c != '_') *o++ = *c;
    *o = 0;
    char *p = t;
    if (*p == '+' || *p == '-') p++;
    bool ok = *p != 0;
    for (; *p; p++)
        if (*p < '0' || *p > '9') ok = false;
    if (!ok) py_throw(py_exc_new("ValueError", py_cat("invalid literal for int() with base 10: ", py_repr_str(s))));
    errno = 0;
    long long v = strtoll(t, NULL, 10);
    if (errno == ERANGE) py_throw(py_exc_new("OverflowError", py_cat("numero intero troppo grande per C: ", s)));
    return v;
}
double py_float(const char *s) {
    char *t = py_lower(py_strip(s, NULL, 0)), *end;
    char *u = t[0] == '+' || t[0] == '-' ? t + 1 : t;
    if (!strcmp(u, "inf") || !strcmp(u, "infinity")) return t[0] == '-' ? -INFINITY : INFINITY;
    if (!strcmp(u, "nan")) return NAN;
    double v = strtod(t, &end);
    if (!*t || *end || strpbrk(t, "xpn")) py_throw(py_exc_new("ValueError", py_cat("could not convert string to float: ", py_repr_str(s))));
    return v;
}
double py_div(double a, double b) {
    if (b == 0) py_raise("ZeroDivisionError", "division by zero");
    return a / b;
}
int64_t py_floordiv(int64_t a, int64_t b) {
    if (b == 0) py_raise("ZeroDivisionError", "integer division or modulo by zero");
    int64_t q = a / b;
    return (a % b != 0 && ((a < 0) != (b < 0))) ? q - 1 : q;
}
double py_floordiv_f(double a, double b) {
    if (b == 0) py_raise("ZeroDivisionError", "float floor division by zero");
    return floor(a / b);
}
int64_t py_mod(int64_t a, int64_t b) {
    if (b == 0) py_raise("ZeroDivisionError", "integer modulo by zero");
    int64_t r = a % b;
    return (r != 0 && ((r < 0) != (b < 0))) ? r + b : r;
}
double py_mod_f(double a, double b) {
    if (b == 0) py_raise("ZeroDivisionError", "float modulo");
    double r = fmod(a, b);
    return (r != 0 && ((r < 0) != (b < 0))) ? r + b : r;
}
/// moltiplicazione tra interi: errore invece di un risultato sbagliato se supera i 64 bit
int64_t py_mul(int64_t a, int64_t b) {
    // controllo prima di moltiplicare (C standard: anche Visual Studio, senza __builtin_mul_overflow)
    bool over = a > 0 ? (b > 0 ? a > INT64_MAX / b : b < INT64_MIN / a)
                      : (b > 0 ? a < INT64_MIN / b : (a != 0 && b < INT64_MAX / a));
    if (over) py_raise("OverflowError", "risultato troppo grande per un intero di C (64 bit)");
    return a * b;
}
int64_t py_ipow(int64_t b, int64_t e) {
    if (e < 0) py_raise("ValueError", "esponente negativo tra interi: usa un decimale (2.0 ** -1)");
    int64_t r = 1;
    for (int64_t i = 0; i < e; i++) r = py_mul(r, b);
    return r;
}
int64_t py_abs_i(int64_t x) {
    return x < 0 ? -x : x;
}
/// round() di Python: con un pareggio esatto va al numero pari
int64_t py_round(double x) {
    return (int64_t)nearbyint(x);
}
double py_round_n(double x, int64_t n) {
    if (isnan(x) || isinf(x) || n > 15) return x;
    char b[400];
    snprintf(b, sizeof b, "%.*f", (int)(n < 0 ? 0 : n), x);
    return strtod(b, NULL);
}
double py_sqrt(double x) {
    if (x < 0) py_raise("ValueError", "math domain error");
    return sqrt(x);
}
double py_log(double x) {
    if (x <= 0) py_raise("ValueError", "math domain error");
    return log(x);
}
int64_t py_gcd(int64_t a, int64_t b) {
    a = py_abs_i(a);
    b = py_abs_i(b);
    while (b) {
        int64_t t = a % b;
        a = b;
        b = t;
    }
    return a;
}
static uint64_t py_rs = 88172645463325252ULL;
static uint64_t py_rand_u64(void) {
    if (py_rs == 88172645463325252ULL) py_rs ^= (uint64_t)time(NULL) * 2654435761ULL;
    py_rs ^= py_rs << 13;
    py_rs ^= py_rs >> 7;
    py_rs ^= py_rs << 17;
    return py_rs;
}
void py_seed(int64_t x) {
    py_rs = ((uint64_t)x * 6364136223846793005ULL) | 1;
}
double py_random(void) {
    return (double)(py_rand_u64() >> 11) / (double)(1ULL << 53);
}
int64_t py_randint(int64_t a, int64_t b) {
    if (b < a) py_raise("ValueError", "empty range for randint()");
    return a + (int64_t)(py_rand_u64() % (uint64_t)(b - a + 1));
}
