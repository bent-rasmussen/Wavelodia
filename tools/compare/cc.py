"""A small C compiler for running the original players: pycparser reads, LLVM (llvmlite) makes the code.

Enough of C for ft2play and it2play: integers, floats, pointers, structs, arrays, function pointers, switch, goto.
"""
import ctypes, os, re, struct
from pycparser import c_parser, c_ast as A
import llvmlite.ir as ir, llvmlite.binding as llvm


# ---- preprocessor
TOK = re.compile(r'\s+|"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])*\'|0[xX][0-9a-fA-F]+[uUlL]*|(?:\d+\.\d*|\.\d+|\d+)(?:[eE][+-]?\d+)?[uUlLfF]*|[A-Za-z_]\w*|##|<<=|>>=|\.\.\.|->|\+\+|--|<<|>>|<=|>=|==|!=|&&|\|\||[-+*/%&|^]=|.', re.S)
PRELUDE = """
typedef signed char int8_t; typedef unsigned char uint8_t; typedef short int16_t; typedef unsigned short uint16_t;
typedef int int32_t; typedef unsigned int uint32_t; typedef long long int64_t; typedef unsigned long long uint64_t;
typedef unsigned long long size_t; typedef long long intptr_t; typedef unsigned long long uintptr_t; typedef _Bool bool; typedef struct FILE { int x; } FILE;
void *memset(void *a, int b, size_t c); void *memcpy(void *a, const void *b, size_t c); void *memmove(void *a, const void *b, size_t c); int memcmp(const void *a, const void *b, size_t c);
void *malloc(size_t a); void *calloc(size_t a, size_t b); void *realloc(void *a, size_t b); void free(void *a);
FILE *fopen(const char *a, const char *b); int fclose(FILE *a); size_t fread(void *a, size_t b, size_t c, FILE *d); size_t fwrite(const void *a, size_t b, size_t c, FILE *d);
int fseek(FILE *a, int b, int c); int ftell(FILE *a); void rewind(FILE *a); int feof(FILE *a); int fgetc(FILE *a);
double pow(double a, double b); float powf(float a, float b); double exp2(double a); float exp2f(float a); double sin(double a); double cos(double a); double sqrt(double a); double floor(double a); double round(double a); float roundf(float a); double nearbyint(double a); float nearbyintf(float a); int lrintf(float a); int lrint(double a); double fabs(double a); float sinf(float a); float cosf(float a); float sqrtf(float a); double ldexp(double a, int b); double trunc(double a); double log2(double a); double log(double a); double log10(double a); double exp(double a); double fmod(double a, double b); double atan(double a); double tan(double a); double ceil(double a);
size_t strlen(const char *a); int strcmp(const char *a, const char *b); int strncmp(const char *a, const char *b, size_t c); char *strcpy(char *a, const char *b); char *strncpy(char *a, const char *b, size_t c); int abs(int a); int printf(const char *a, ...); int fesetround(int a); int fegetround(void); int toupper(int a); int tolower(int a);
"""
BASE = {"NULL": (None, ["((void*)0)"]), "true": (None, ["1"]), "false": (None, ["0"]), "INT8_MIN": (None, ["(-128)"]), "INT8_MAX": (None, ["127"]), "INT16_MIN": (None, ["(-32768)"]), "INT16_MAX": (None, ["32767"]),
    "UINT8_MAX": (None, ["255"]), "UINT16_MAX": (None, ["65535"]), "INT32_MAX": (None, ["2147483647"]), "INT32_MIN": (None, ["(-2147483647-1)"]), "UINT32_MAX": (None, ["4294967295U"]), "SEEK_SET": (None, ["0"]), "SEEK_CUR": (None, ["1"]), "SEEK_END": (None, ["2"]),
    "FE_TONEAREST": (None, ["0"]), "FE_DOWNWARD": (None, ["256"]), "FE_UPWARD": (None, ["512"]), "FE_TOWARDZERO": (None, ["768"]), "inline": (None, []), "volatile": (None, []), "restrict": (None, []), "M_PI": (None, ["3.14159265358979323846"]), "assert": (["x"], [";"])}

class Pre:
    def __init__(self, defines): self.m = dict(BASE); self.m.update({k: (None, TOK.findall(v)) for k, v in defines.items()}); self.once = set()
    def file(self, path):
        path = os.path.normpath(path); text = open(path, encoding="utf-8-sig", errors="replace").read()
        if "#pragma once" in text:
            if path in self.once: return ""
            self.once.add(path)
        text = re.sub(r"\\\r?\n", " ", text)
        text = re.sub(r'"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'|//[^\n]*|/\*.*?\*/', lambda m: m[0] if m[0][0] in "\"'" else " ", text, flags=re.S)
        out, hold, stack = [], [], []
        def flush():
            if hold: out.append("".join(self.expand(TOK.findall("\n".join(hold)), ()))); hold.clear()
        for line in text.split("\n"):
            s = line.strip()
            if not s.startswith("#"):
                if all(x[0] for x in stack): hold.append(line)
                continue
            flush(); d = re.match(r"#\s*(\w+)\s*(.*)", s)
            if not d: continue
            d, r = d[1], d[2].strip(); on = all(x[0] for x in stack)
            if d in ("if", "ifdef", "ifndef"):
                v = on and bool(self.cond(r) if d == "if" else (r.split()[0] in self.m) == (d == "ifdef")); stack.append([v, v or not on])
            elif d == "elif":
                t = stack[-1]; outer = all(x[0] for x in stack[:-1]); v = outer and not t[1] and bool(self.cond(r)); t[0] = v; t[1] = t[1] or v
            elif d == "else": t = stack[-1]; t[0] = all(x[0] for x in stack[:-1]) and not t[1]; t[1] = True
            elif d == "endif": stack.pop()
            elif not on: pass
            elif d == "include":
                if r.startswith('"'): out.append(self.file(os.path.join(os.path.dirname(path), r.split('"')[1])))
            elif d == "define":
                m = re.match(r"(\w+)(\(([^)]*)\))?(.*)", r, re.S); self.m[m[1]] = ([p.strip() for p in m[3].split(",")] if m[2] else None, TOK.findall(m[4].strip()))
            elif d == "undef": self.m.pop(r, None)
            elif d == "error": raise SystemExit(path + ": " + r)
        flush(); return "\n".join(out)
    def cond(self, r):
        r = re.sub(r"defined\s*\(?\s*(\w+)\s*\)?", lambda m: "1" if m[1] in self.m else "0", r)
        e = "".join(self.expand(TOK.findall(r), ())); e = re.sub(r"\b(\d+|0x[0-9a-fA-F]+)[uUlL]+", r"\1", e)
        e = re.sub(r"\b[A-Za-z_]\w*\b(?!x)", lambda m: m[0] if m[0].startswith("0x") else "0", e).replace("&&", " and ").replace("||", " or "); e = re.sub(r"!(?!=)", " not ", e)
        return eval(e)
    def expand(self, t, hide):
        out, i = [], 0
        while i < len(t):
            w = t[i]; i += 1; m = self.m.get(w)
            if m is None or w in hide: out.append(w); continue
            params, body = m
            if params is None: out += self.expand(body, hide + (w,)); continue
            j = i
            while j < len(t) and t[j].isspace(): j += 1
            if j >= len(t) or t[j] != "(": out.append(w); continue
            args, depth, j = [[]], 1, j + 1
            while depth:
                x = t[j]; j += 1
                if x == "(": depth += 1
                if x == ")": depth -= 1
                if depth == 0: break
                if x == "," and depth == 1: args.append([])
                else: args[-1].append(x)
            i = j; full = [self.expand(a, hide) for a in args]; b, k = [], 0
            while k < len(body):
                x = body[k]; k += 1
                n = k
                while n < len(body) and body[n].isspace(): n += 1
                if n < len(body) and body[n] == "##":
                    n += 1
                    while body[n].isspace(): n += 1
                    raw = lambda y: "".join(args[params.index(y)]).strip() if y in params else y
                    body = body[:n + 1] and body; b.append(raw(x) + raw(body[n])); k = n + 1; continue
                b += full[params.index(x)] if x in params else [x]
            out += self.expand(b, hide + (w,))
        return out

# ---- types
class T: pass
class Int(T):
    def __init__(s, bits, signed, boolean=False): s.bits, s.signed, s.size, s.align, s.boolean = bits, signed, bits // 8, bits // 8, boolean
class Flt(T):
    def __init__(s, bits): s.bits, s.size, s.align = bits, bits // 8, bits // 8
class Void(T): size = 1; align = 1
class Ptr(T):
    size = 8; align = 8
    def __init__(s, to): s.to = to
class Arr(T):
    def __init__(s, of, n): s.of, s.n, s.align = of, n, of.align
    @property
    def size(s): return s.of.size * s.n
class Fn(T):
    size = 8; align = 8
    def __init__(s, ret, params, more): s.ret, s.params, s.more = ret, params, more
class Rec(T):
    def __init__(s, packed=False): s.f, s.size, s.align, s.packed = None, 0, 1, packed
    def fill(s, fields, union):
        s.f, at, big = {}, 0, 0
        for name, t in fields:
            if union: at = 0
            if not s.packed: at = (at + t.align - 1) // t.align * t.align
            if name is None: s.f.update({k: (at + o, x) for k, (o, x) in t.f.items()})
            else: s.f[name] = (at, t)
            at += t.size; big = max(big, at); s.align = 1 if s.packed else max(s.align, t.align)
        s.size = (big + s.align - 1) // s.align * s.align
I8, U8, I16, U16, I32, U32, I64, U64, F32, F64, VOID, BOOL = Int(8, 1), Int(8, 0), Int(16, 1), Int(16, 0), Int(32, 1), Int(32, 0), Int(64, 1), Int(64, 0), Flt(32), Flt(64), Void(), Int(8, 0, True)
P8 = ir.IntType(8).as_pointer()
def lt(t):
    if isinstance(t, Int): return ir.IntType(t.bits)
    if isinstance(t, Flt): return ir.FloatType() if t.bits == 32 else ir.DoubleType()
    if isinstance(t, Void): return ir.VoidType()
    return P8
def fnt(t): return ir.FunctionType(lt(t.ret), [lt(decay(p)) for p in t.params], var_arg=t.more)
def decay(t): return Ptr(t.of) if isinstance(t, Arr) else Ptr(t) if isinstance(t, Fn) else t

class Unit:
    """Everything of one program. Statics of different files keep apart by name. The structs named in `packed` have no gaps."""
    def __init__(self, packed=()):
        self.packed = packed; self.mod = ir.Module("c"); self.globals = {}; self.inits = []; self.strings = 0; self.recs = {}; self.sizes = {}
    def add(self, path, defines={}, text=None):
        src = PRELUDE + (Pre(defines).file(path) if text is None else text)
        File(self, os.path.basename(path).replace(".", "_"), c_parser.CParser().parse(src, path))
    def finish(self, level=2):
        f = ir.Function(self.mod, ir.FunctionType(ir.VoidType(), []), "__init"); b = ir.IRBuilder(f.append_basic_block())
        for i in self.inits: b.call(i, [])
        b.ret_void()
        llvm.initialize_native_target(); llvm.initialize_native_asmprinter()
        m = llvm.parse_assembly(str(self.mod)); m.verify(); tm = llvm.Target.from_default_triple().create_target_machine(opt=level, codemodel='large', reloc='static')
        try:
            pb = llvm.create_pass_builder(tm, llvm.create_pipeline_tuning_options(speed_level=level)); pb.getModulePassManager().run(m, pb)
        except AttributeError:
            b = llvm.create_pass_manager_builder(); b.opt_level = level; pm = llvm.create_module_pass_manager(); b.populate(pm); pm.run(m)
        libs = [ctypes.CDLL("ucrtbase"), ctypes.CDLL("msvcrt")]
        for fn in self.mod.functions:
            if fn.is_declaration:
                for l in libs:
                    if hasattr(l, fn.name): llvm.add_symbol(fn.name, ctypes.cast(getattr(l, fn.name), ctypes.c_void_p).value); break
        self.ee = llvm.create_mcjit_compiler(m, tm); self.ee.finalize_object(); self.fn("__init", None)()
        return self
    def fn(self, name, ret, *args): return ctypes.CFUNCTYPE(ret, *args)(self.ee.get_function_address(name))
    def at(self, name): return self.ee.get_global_value_address(name)

class File:
    def __init__(self, unit, tag, ast):
        self.u, self.tag, self.b = unit, tag, None
        self.types, self.enums, self.tags, self.scopes = {}, {}, {}, [{}]
        for d in ast.ext:
            if isinstance(d, A.Typedef): self.types[d.name] = self.type(d.type)
            elif isinstance(d, A.FuncDef): self.function(d)
            elif isinstance(d, A.Decl): self.declare(d)
    # types
    def type(self, n):
        k = type(n).__name__
        if k in ("TypeDecl", "Typename"): return self.type(n.type)
        if k == "IdentifierType":
            w = n.names
            if len(w) == 1 and w[0] in self.types: return self.types[w[0]]
            if "void" in w: return VOID
            if "_Bool" in w: return BOOL
            if "float" in w: return F32
            if "double" in w: return F64
            u = "unsigned" in w
            if "char" in w: return U8 if u else I8
            if "short" in w: return U16 if u else I16
            if w.count("long") == 2: return U64 if u else I64
            return U32 if u else I32
        if k == "PtrDecl": return Ptr(self.type(n.type))
        if k == "ArrayDecl": return Arr(self.type(n.type), self.const(n.dim) if n.dim is not None else 0)
        if k == "FuncDecl":
            ps = n.args.params if n.args else []; more = any(isinstance(p, A.EllipsisParam) for p in ps); ts = [self.type(p.type) for p in ps if not isinstance(p, A.EllipsisParam)]
            return Fn(self.type(n.type), [] if len(ts) == 1 and ts[0] is VOID else ts, more)
        if k == "Enum":
            v = 0
            for e in (n.values.enumerators if n.values else []):
                if e.value is not None: v = self.const(e.value)
                self.enums[e.name] = v; v += 1
            return I32
        if k in ("Struct", "Union"):
            r = self.tags.setdefault(n.name, Rec(n.name in self.u.packed)) if n.name else Rec()
            if n.decls is not None and r.f is None: r.fill([(d.name, self.type(d.type)) for d in n.decls], k == "Union")
            return r
        raise Exception(k)
    def const(self, n):
        k = type(n).__name__
        if k == "Constant":
            if n.type == "char": return ord(eval("b" + n.value))
            s = n.value.rstrip("uUlL")
            if "float" in n.type or "double" in n.type: return float(n.value.rstrip("fFlL"))
            return int(s, 8) if len(s) > 1 and s[0] == "0" and s.isdigit() else int(s, 0)
        if k == "ID" and n.name in self.enums: return self.enums[n.name]
        if k == "UnaryOp":
            if n.op == "sizeof": return self.sizeof(n.expr)
            v = self.const(n.expr); return {"-": lambda: -v, "+": lambda: v, "~": lambda: ~v, "!": lambda: int(not v)}[n.op]()
        if k == "BinaryOp":
            a, b = self.const(n.left), self.const(n.right); fl = isinstance(a, float) or isinstance(b, float)
            ops = {"+": lambda: a + b, "-": lambda: a - b, "*": lambda: a * b, "/": lambda: a / b if fl else int(a / b), "%": lambda: a % b, "<<": lambda: a << b, ">>": lambda: a >> b, "&": lambda: a & b, "|": lambda: a | b, "^": lambda: a ^ b, "<": lambda: int(a < b), ">": lambda: int(a > b), "<=": lambda: int(a <= b), ">=": lambda: int(a >= b), "==": lambda: int(a == b), "!=": lambda: int(a != b), "&&": lambda: int(bool(a and b)), "||": lambda: int(bool(a or b))}
            return ops[n.op]()
        if k == "Cast":
            v, t = self.const(n.expr), self.type(n.to_type)
            if isinstance(t, Flt): return struct.unpack("f", struct.pack("f", v))[0] if t.bits == 32 else float(v)
            if not isinstance(t, Int): raise ValueError
            v = int(v) & (1 << t.bits) - 1; return v - (1 << t.bits) if t.signed and v >> t.bits - 1 else v
        if k == "TernaryOp": return self.const(n.iftrue if self.const(n.cond) else n.iffalse)
        raise ValueError(k)
    def sizeof(self, n):
        if isinstance(n, A.Typename): return self.type(n).size
        return self.typeof(n).size
    def typeof(self, n):
        """The type of an expression without running it: made in a function that is thrown away."""
        keep = self.b; f = ir.Function(ir.Module("x"), ir.FunctionType(ir.VoidType(), []), "x"); self.b = ir.IRBuilder(f.append_basic_block())
        old, self.f = getattr(self, "f", None), f
        try:
            if isinstance(n, A.Constant) and n.type == "string": return Arr(I8, len(eval("b" + n.value)) + 1)
            return self.lval(n)[1] if isinstance(n, (A.ID, A.StructRef, A.ArrayRef)) or isinstance(n, A.UnaryOp) and n.op == "*" else self.expr(n)[1]
        finally: self.b, self.f = keep, old
    # declarations
    def find(self, name):
        for s in reversed(self.scopes):
            if name in s: return s[name]
        return None
    def declare(self, d):
        t = self.type(d.type)
        if d.name is None: return
        static = "static" in d.storage; name = f"{self.tag}.{d.name}" if static else d.name
        if isinstance(t, Fn):
            if isinstance(self.scopes[0].get(d.name, (0, 0))[1], Fn): return
            if name not in self.u.globals: self.u.globals[name] = ir.Function(self.u.mod, fnt(t), name)
            self.scopes[0][d.name] = (self.u.globals[name], t); return
        self.variable(d, t, name, self.scopes[0])
    def variable(self, d, t, name, scope):
        if isinstance(t, Arr) and t.n == 0 and d.init is not None: t = Arr(t.of, len(eval("b" + d.init.value)) + 1 if isinstance(d.init, A.Constant) else self.count(d.init))
        g = self.u.globals.setdefault(name, [None, t])
        if "extern" not in d.storage and (g[0] is None or d.init is not None):
            v = g[0]
            if v is None or v.value_type.count < t.size:
                assert v is None, name
                v = ir.GlobalVariable(self.u.mod, ir.ArrayType(ir.IntType(8), max(t.size, 1)), name + ".v"); v.align = 16
            g[0], g[1] = v, t
            data = bytearray(max(t.size, 1)); late = []
            if d.init is not None: self.fill(data, 0, t, d.init, late)
            v.initializer = ir.Constant(v.value_type, data)
            if late:
                keep = self.b, getattr(self, "f", None); f = self.f = ir.Function(self.u.mod, ir.FunctionType(ir.VoidType(), []), name + ".init"); self.b = ir.IRBuilder(f.append_basic_block()); self.u.inits.append(f)
                for at, ty, e in late:
                    x, xt = self.expr(e); self.store(self.off(self.b.bitcast(v, P8), at), ty, self.to(x, xt, ty))
                self.b.ret_void(); self.b, self.f = keep
        scope[d.name] = ("global", name)
    def count(self, init):
        n = at = 0
        for e in init.exprs:
            if isinstance(e, A.NamedInitializer): at = self.const(e.name[0])
            at += 1; n = max(n, at)
        return n
    def fill(self, data, at, t, init, late):
        if isinstance(t, Arr):
            if isinstance(init, A.Constant) and init.type == "string":
                s = eval("b" + init.value)[:t.size]; data[at:at + len(s)] = s; return
            i = 0; flat = isinstance(t.of, (Arr, Rec)) and not isinstance(init.exprs[0], (A.InitList, A.NamedInitializer)) and not (isinstance(init.exprs[0], A.Constant) and init.exprs[0].type == "string")
            if flat:
                base = t.of
                while isinstance(base, Arr): base = base.of
                for k, e in enumerate(init.exprs): self.fill(data, at + k * base.size, base, e, late)
                return
            for e in init.exprs:
                if isinstance(e, A.NamedInitializer): i = self.const(e.name[0]); e = e.expr
                self.fill(data, at + i * t.of.size, t.of, e, late); i += 1
        elif isinstance(t, Rec):
            names = list(t.f); i = 0
            for e in init.exprs:
                if isinstance(e, A.NamedInitializer): i = names.index(e.name[0].name); e = e.expr
                o, ft = t.f[names[i]]; self.fill(data, at + o, ft, e, late); i += 1
        else:
            if isinstance(init, A.InitList): init = init.exprs[0]
            try: v = self.const(init)
            except ValueError: late.append((at, t, init)); return
            if isinstance(t, Flt): data[at:at + t.size] = struct.pack("f" if t.bits == 32 else "d", v)
            else: data[at:at + t.size] = (int(v) & (1 << 8 * t.size) - 1).to_bytes(t.size, "little")
    # functions
    def function(self, d):
        self.declare(d.decl); f, t = self.scopes[0][d.decl.name]; self.f, self.ret, self.labels = f, t.ret, {}
        self.b = ir.IRBuilder(f.append_basic_block("entry")); self.entry = self.b.block; self.fname = d.decl.name; scope = {}; self.scopes.append(scope)
        for a, p in zip(f.args, [p for p in (d.decl.type.args.params if d.decl.type.args else []) if not isinstance(p, A.EllipsisParam)]):
            pt = decay(self.type(p.type)); slot = self.local(pt); self.store(slot, pt, a); scope[p.name] = (slot, pt)
        self.brk = self.cont = None; self.stmt(d.body)
        if not self.b.block.is_terminated:
            if t.ret is VOID: self.b.ret_void()
            else: self.b.ret(ir.Constant(lt(t.ret), 0 if not isinstance(t.ret, (Ptr, Flt)) else None if isinstance(t.ret, Ptr) else 0.0))
        self.scopes.pop(); self.b = None
    def local(self, t):
        with self.b.goto_block(self.entry) if self.b.block is not self.entry else NoCtx():
            if self.b.block is self.entry and self.entry.instructions: 
                pos = self.b._anchor; self.b.position_at_start(self.entry); s = self.b.alloca(ir.ArrayType(ir.IntType(8), max(t.size, 1))); s.align = 16; r = self.b.bitcast(s, P8); self.b.position_at_end(self.entry) if not self.entry.is_terminated else self.b.position_before(self.entry.terminator)
            else: s = self.b.alloca(ir.ArrayType(ir.IntType(8), max(t.size, 1))); s.align = 16; r = self.b.bitcast(s, P8)
        return r
    def store(self, p, t, v):
        if isinstance(t, (Rec, Arr)): self.copy(p, v, t.size)
        else: i = self.b.store(v, self.b.bitcast(p, lt(t).as_pointer())); i.align = 1 if self.u.packed else t.align
    def load(self, p, t):
        if isinstance(t, (Rec, Arr, Fn)): return p
        i = self.b.load(self.b.bitcast(p, lt(t).as_pointer())); i.align = 1 if self.u.packed else t.align; return i
    def copy(self, a, b, n):
        f = self.u.globals.get("memmove")
        self.b.call(f, [a, b, ir.Constant(ir.IntType(64), n)])
    def off(self, p, n):
        if isinstance(n, int):
            if n == 0: return p
            n = ir.Constant(ir.IntType(64), n)
        return self.b.gep(p, [n], source_etype=ir.IntType(8)) if "source_etype" in ir.IRBuilder.gep.__code__.co_varnames else self.b.gep(p, [n])
    # conversions
    def to(self, v, a, t):
        if isinstance(t, (Rec, Void)) : return v
        a, t = decay(a), decay(t); b = self.b
        if isinstance(t, Int):
            if t.boolean: return b.zext(self.truth(v, a), ir.IntType(8))
            if isinstance(a, Int): return v if a.bits == t.bits else b.trunc(v, lt(t)) if a.bits > t.bits else (b.sext if a.signed else b.zext)(v, lt(t))
            if isinstance(a, Flt): return (b.fptosi if t.signed else b.fptoui)(v, lt(t)) if t.bits >= 32 else b.trunc(b.fptosi(v, ir.IntType(32)), lt(t))
            return b.ptrtoint(v, lt(t))
        if isinstance(t, Flt):
            if isinstance(a, Int): return (b.sitofp if a.signed else b.uitofp)(v, lt(t))
            return v if a.bits == t.bits else (b.fpext if a.bits < t.bits else b.fptrunc)(v, lt(t))
        if isinstance(a, Int): return b.inttoptr(self.to(v, a, I64), P8)
        return b.bitcast(v, P8) if v.type != P8 else v
    def truth(self, v, t):
        t = decay(t)
        if isinstance(t, Flt): return self.b.fcmp_unordered("!=", v, ir.Constant(lt(t), 0.0))
        return self.b.icmp_unsigned("!=", v, ir.Constant(lt(t), None if isinstance(t, Ptr) else 0))
    def promote(self, v, t): return (self.to(v, t, I32), I32) if isinstance(t, Int) and t.bits < 32 else (v, t)
    def usual(self, a, at, b, bt):
        if isinstance(at, Flt) or isinstance(bt, Flt): t = F64 if F64 in (at, bt) else F32
        else:
            (a, at), (b, bt) = self.promote(a, at), self.promote(b, bt); n = max(at.bits, bt.bits); t = {(32, 1): I32, (32, 0): U32, (64, 1): I64, (64, 0): U64}[n, int(all(x.signed or x.bits < n for x in (at, bt)))]
        return self.to(a, at, t), self.to(b, bt, t), t
    # expressions
    def lval(self, n):
        k = type(n).__name__
        if k == "ID":
            s = self.find(n.name)
            if s is None: raise Exception(f"{self.tag}: {n.name}? at {n.coord}")
            if s[0] == "global":
                g = self.u.globals[s[1]]
                if g[0] is None: g[0] = ir.GlobalVariable(self.u.mod, ir.ArrayType(ir.IntType(8), max(g[1].size, 1)), s[1] + ".v"); g[0].align = 16; g[0].initializer = ir.Constant(g[0].value_type, bytearray(max(g[1].size, 1)))
                return self.b.bitcast(g[0], P8), g[1]
            if isinstance(s[1], Fn): return self.b.bitcast(s[0], P8), s[1]
            return s
        if k == "UnaryOp" and n.op == "*": v, t = self.expr(n.expr); return v, decay(t).to
        if k == "ArrayRef":
            v, t = self.expr(n.name); i, it = self.expr(n.subscript)
            if not isinstance(decay(t), Ptr): v, t, i, it = i, it, v, t
            to = decay(t).to; return self.off(v, self.b.mul(self.to(i, it, I64), ir.Constant(ir.IntType(64), to.size))), to
        if k == "StructRef":
            if n.type == "->": v, t = self.expr(n.name); t = decay(t).to
            else: v, t = self.lval(n.name) if not isinstance(n.name, A.FuncCall) else self.expr(n.name)
            o, ft = t.f[n.field.name]; return self.off(v, o), ft
        if k == "Cast": v, t = self.lval(n.expr); return v, self.type(n.to_type)
        if k == "CompoundLiteral": raise Exception("compound literal")
        raise Exception(f"not a place: {k} at {n.coord}")
    def expr(self, n):
        k = type(n).__name__; b = self.b
        if k == "Constant":
            if n.type == "string":
                s = eval("b" + n.value) + b"\0"; g = ir.GlobalVariable(self.u.mod, ir.ArrayType(ir.IntType(8), len(s)), f"str{self.u.strings}"); self.u.strings += 1; g.initializer = ir.Constant(g.value_type, bytearray(s)); return b.bitcast(g, P8), Ptr(I8)
            v = self.const(n)
            if isinstance(v, float): t = F32 if n.value[-1] in "fF" else F64; return ir.Constant(lt(t), struct.unpack("f", struct.pack("f", v))[0] if t is F32 else v), t
            s = n.value.lower(); t = (U64 if v >> 63 else I64) if "ll" in s or v >> 32 else U32 if "u" in s or v >> 31 else I32; return ir.Constant(lt(t), v), t
        if k in ("ID", "ArrayRef", "StructRef"):
            if k == "ID" and n.name in self.enums and self.find(n.name) is None: return ir.Constant(ir.IntType(32), self.enums[n.name]), I32
            p, t = self.lval(n); return self.load(p, t), t
        if k == "Cast":
            t = self.type(n.to_type); v, a = self.expr(n.expr); return self.to(v, a, t), t
        if k == "ExprList":
            for e in n.exprs: r = self.expr(e)
            return r
        if k == "Assignment": return self.assign(n)
        if k == "FuncCall": return self.call(n)
        if k == "TernaryOp":
            c = self.truth(*self.expr(n.cond)); x, y, z = (self.f.append_basic_block() for _ in range(3)); b.cbranch(c, x, y)
            b.position_at_end(x); v, vt = self.expr(n.iftrue); xe = b.block; b.position_at_end(y); w, wt = self.expr(n.iffalse); ye = b.block
            t = VOID if vt is VOID or wt is VOID else decay(vt) if isinstance(decay(vt), Ptr) else decay(wt) if isinstance(decay(wt), Ptr) else None
            if t is None:
                if isinstance(vt, Rec): t = vt
                elif isinstance(vt, Flt) or isinstance(wt, Flt): t = F64 if F64 in (vt, wt) else F32
                else: p, q = [(I32 if q.bits < 32 else q) for q in (vt, wt)]; m = max(p.bits, q.bits); t = {(32, 1): I32, (32, 0): U32, (64, 1): I64, (64, 0): U64}[m, int(all(q.signed or q.bits < m for q in (p, q)))]
            if t is VOID: b.position_at_end(xe); b.branch(z); b.position_at_end(ye); b.branch(z); b.position_at_end(z); return None, VOID
            b.position_at_end(xe); v = self.to(v, vt, t); xe = b.block; b.branch(z); b.position_at_end(ye); w = self.to(w, wt, t); ye = b.block; b.branch(z); b.position_at_end(z); r = b.phi(v.type); r.add_incoming(v, xe); r.add_incoming(w, ye); return r, t
        if k == "UnaryOp": return self.unary(n)
        if k == "BinaryOp":
            if n.op in ("&&", "||"):
                y, z = self.f.append_basic_block(), self.f.append_basic_block(); c = self.truth(*self.expr(n.left)); at = b.block
                b.cbranch(c, y, z) if n.op == "&&" else b.cbranch(c, z, y); b.position_at_end(y); d = self.truth(*self.expr(n.right)); e = b.block; b.branch(z); b.position_at_end(z)
                r = b.phi(ir.IntType(1)); r.add_incoming(ir.Constant(ir.IntType(1), int(n.op == "||")), at); r.add_incoming(d, e); return b.zext(r, ir.IntType(32)), I32
            return self.binary(n.op, *self.expr(n.left), *self.expr(n.right))
        raise Exception(f"{k} at {n.coord}")
    def binary(self, op, a, at, c, ct):
        b = self.b; at, ct = decay(at), decay(ct)
        if isinstance(at, Ptr) or isinstance(ct, Ptr):
            if op in ("+", "-") and not (isinstance(at, Ptr) and isinstance(ct, Ptr)):
                if not isinstance(at, Ptr): a, at, c, ct = c, ct, a, at
                i = b.mul(self.to(c, ct, I64), ir.Constant(ir.IntType(64), at.to.size)); return self.off(a, b.neg(i) if op == "-" else i), at
            x, y = self.to(a, at, I64), self.to(c, ct, I64)
            if op == "-": return b.sdiv(b.sub(x, y), ir.Constant(ir.IntType(64), at.to.size)), I64
            return b.zext(b.icmp_unsigned(op, x, y), ir.IntType(32)), I32
        if op in ("<<", ">>"):
            a, at = self.promote(a, at); c = b.and_(self.to(c, ct, at), ir.Constant(lt(at), at.bits - 1)); return (b.shl if op == "<<" else b.ashr if at.signed else b.lshr)(a, c), at
        x, y, t = self.usual(a, at, c, ct)
        if op in ("<", ">", "<=", ">=", "==", "!="):
            return b.zext((b.fcmp_ordered if op != "!=" else b.fcmp_unordered)(op, x, y) if isinstance(t, Flt) else (b.icmp_signed if t.signed else b.icmp_unsigned)(op, x, y), ir.IntType(32)), I32
        if isinstance(t, Flt): return {"+": b.fadd, "-": b.fsub, "*": b.fmul, "/": b.fdiv}[op](x, y), t
        return {"+": b.add, "-": b.sub, "*": b.mul, "/": b.sdiv if t.signed else b.udiv, "%": b.srem if t.signed else b.urem, "&": b.and_, "|": b.or_, "^": b.xor}[op](x, y), t
    def assign(self, n):
        p, t = self.lval(n.lvalue)
        if n.op == "=": v, vt = self.expr(n.rvalue)
        else: r, rt = self.expr(n.rvalue); v, vt = self.binary(n.op[:-1], self.load(p, t), t, r, rt)
        v = self.to(v, vt, t); self.store(p, t, v); return v, t
    def unary(self, n):
        b = self.b
        if n.op == "sizeof": return ir.Constant(ir.IntType(64), self.sizeof(n.expr)), U64
        if n.op == "&": p, t = self.lval(n.expr); return p, Ptr(t)
        if n.op == "*": p, t = self.lval(n); return self.load(p, t), t
        if n.op in ("++", "--", "p++", "p--"):
            p, t = self.lval(n.expr); old = self.load(p, t); v, vt = self.binary("+" if "+" in n.op else "-", old, t, ir.Constant(ir.IntType(32), 1), I32); v = self.to(v, vt, t); self.store(p, t, v); return (old if n.op[0] == "p" else v), t
        v, t = self.expr(n.expr)
        if n.op == "!": return b.zext(b.not_(self.truth(v, t)), ir.IntType(32)), I32
        v, t = self.promote(v, t)
        if n.op == "-": return (b.fneg(v) if isinstance(t, Flt) else b.neg(v)), t
        return (v, t) if n.op == "+" else (b.not_(v), t)
    def call(self, n):
        f, t = self.expr(n.name) if not isinstance(n.name, A.ID) else self.lval(n.name)
        if isinstance(n.name, A.ID) and not isinstance(t, Fn): f = self.load(f, t)
        while isinstance(t, Ptr): t = t.to
        args = []
        for i, a in enumerate(n.args.exprs if n.args else []):
            v, vt = self.expr(a)
            if i < len(t.params): v = self.to(v, vt, decay(t.params[i]))
            else: v, vt = self.promote(v, decay(vt)); v = self.to(v, vt, F64) if vt is F32 else v
            args.append(v)
        return self.b.call(self.b.bitcast(f, fnt(t).as_pointer()), args), t.ret
    # statements
    def stmt(self, n):
        b = self.b
        if n is None: return
        k = type(n).__name__
        if b.block.is_terminated and k not in ("Label", "Case", "Default", "Compound"): b.position_at_end(self.f.append_basic_block())
        if k == "Compound":
            self.scopes.append({})
            for s in n.block_items or []: self.stmt(s)
            self.scopes.pop()
        elif k == "DeclList":
            for d in n.decls: self.stmt(d)
        elif k == "Decl":
            t = self.type(n.type)
            if n.name is None: return
            if isinstance(t, Fn): return self.declare(n)
            if "static" in n.storage or "extern" in n.storage: return self.variable(n, t, f"{self.tag}.{self.fname}.{n.name}" if "static" in n.storage else n.name, self.scopes[-1])
            if isinstance(t, Arr) and t.n == 0: t = Arr(t.of, self.count(n.init))
            slot = self.local(t); self.scopes[-1][n.name] = (slot, t)
            if n.init is not None:
                if isinstance(t, (Arr, Rec)) and (isinstance(n.init, A.InitList) or isinstance(n.init, A.Constant)):
                    data, late = bytearray(t.size), []; self.fill(data, 0, t, n.init, late); g = ir.GlobalVariable(self.u.mod, ir.ArrayType(ir.IntType(8), t.size), f"str{self.u.strings}"); self.u.strings += 1; g.initializer = ir.Constant(g.value_type, data); self.copy(slot, b.bitcast(g, P8), t.size)
                    for at, ty, e in late: v, vt = self.expr(e); self.store(self.off(slot, at), ty, self.to(v, vt, ty))
                else: v, vt = self.expr(n.init); self.store(slot, t, self.to(v, vt, t))
        elif k == "Typedef": self.types[n.name] = self.type(n.type)
        elif k == "If":
            c = self.truth(*self.expr(n.cond)); x, y, z = (self.f.append_basic_block() for _ in range(3)); b.cbranch(c, x, y)
            for at, s in ((x, n.iftrue), (y, n.iffalse)):
                b.position_at_end(at); self.stmt(s)
                if not b.block.is_terminated: b.branch(z)
            b.position_at_end(z)
        elif k in ("While", "For", "DoWhile"):
            self.scopes.append({})
            if k == "For" and n.init is not None: self.stmt(n.init)
            head, body, step, end = (self.f.append_basic_block() for _ in range(4)); b.branch(body if k == "DoWhile" else head); b.position_at_end(head)
            if n.cond is None: b.branch(body)
            else: b.cbranch(self.truth(*self.expr(n.cond)), body, end)
            keep = self.brk, self.cont; self.brk, self.cont = end, step; b.position_at_end(body); self.stmt(n.stmt)
            if not b.block.is_terminated: b.branch(step)
            b.position_at_end(step)
            if k == "For" and n.next is not None: self.expr(n.next)
            b.branch(head); self.brk, self.cont = keep; b.position_at_end(end); self.scopes.pop()
        elif k == "Switch":
            v, t = self.promote(*self.expr(n.cond)); end = self.f.append_basic_block(); start = b.block; keep = self.brk, getattr(self, "cases", None); self.brk, self.cases = end, []
            b.position_at_end(self.f.append_basic_block()); self.stmt(n.stmt)
            if not b.block.is_terminated: b.branch(end)
            other = next((x for c, x in self.cases if c is None), end); b.position_at_end(start); s = b.switch(v, other)
            for c, x in self.cases:
                if c is not None: s.add_case(ir.Constant(lt(t), c), x)
            self.brk, self.cases = keep; b.position_at_end(end)
        elif k in ("Case", "Default"):
            x = self.f.append_basic_block()
            if not b.block.is_terminated: b.branch(x)
            b.position_at_end(x); self.cases.append((self.const(n.expr) if k == "Case" else None, x))
            for s in n.stmts or []: self.stmt(s)
        elif k == "Break": b.branch(self.brk)
        elif k == "Continue": b.branch(self.cont)
        elif k == "Return":
            if n.expr is None: b.ret_void()
            else:
                v, t = self.expr(n.expr)
                b.ret(self.to(v, t, self.ret)) if self.ret is not VOID else b.ret_void()
        elif k == "Goto": b.branch(self.label(n.name))
        elif k == "Label":
            x = self.label(n.name)
            if not b.block.is_terminated: b.branch(x)
            b.position_at_end(x); self.stmt(n.stmt)
        elif k in ("EmptyStatement", "Pragma"): pass
        else: self.expr(n)
    def label(self, name):
        if name not in self.labels: self.labels[name] = self.f.append_basic_block(name)
        return self.labels[name]
class NoCtx:
    def __enter__(s): return s
    def __exit__(s, *a): pass
