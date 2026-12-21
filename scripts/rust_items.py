"""Read the public items of a Rust crate from its source files.

`scripts/catalogue.py` uses this module. It has three parts:

1. `lex` turns source text into tokens. It drops comments, keeps the `///`
   lines of documentation as tokens, and matches each opening bracket with
   its closing bracket.
2. `Parser` reads the items of a module from the tokens: functions, types,
   traits, impls, constants, macros, modules and `pub use` lines. It does not
   read the bodies of functions.
3. `crate_items` decides which items a program outside the crate can name,
   and groups them by module.

A signature in the output is the source text of the item header, with each
run of white space cut to one space, with attributes and comments removed,
and with the trailing comma of a bracket removed.
"""

import re
from dataclasses import dataclass, field, replace
from pathlib import Path

# A `#[cfg(feature = ...)]` with one of these features marks an item that only
# tests use.
TEST_FEATURES = frozenset({"oracle", "laws"})
# Words of a `#[cfg(...)]` that mark an item that only tests use.
TEST_WORDS = frozenset({"test", "doctest"})

QUALIFIERS = frozenset({"async", "unsafe", "extern", "default", "safe"})
MULTI_PUNCT = ("..=", "...", "->", "=>", "::", "..")


@dataclass(frozen=True)
class Crate:
    name: str  # the package name, such as `prodrome-data`
    ident: str  # the name in a `use`, such as `prodrome_data`
    root: Path  # the file `lib.rs`


@dataclass
class Tok:
    kind: str  # id, lt, num, str, p, open, close, doc
    text: str
    start: int
    end: int


@dataclass
class Item:
    kind: str  # fn, struct, enum, trait, type, const, macro, derive, impl
    name: str
    sig: str
    doc: str
    children: list["Item"] = field(default_factory=list)

    def count(self) -> int:
        own = 0 if self.kind == "impl" else 1
        return own + sum(c.count() for c in self.children)


@dataclass
class Impl:
    """An inherent impl block: the name of its type, its header, its items."""

    self_name: str
    header: str
    plain: bool  # the header only repeats the type, so a line for it adds nothing
    items: list[Item]


@dataclass
class Use:
    path: list[str]  # the segments of the path; the last one is the name
    alias: str  # the name that the line gives; `*` for a glob


@dataclass
class Mod:
    name: str
    public: bool
    body: "Body"
    reachable: bool = False  # every module on the path from the root is `pub`


@dataclass
class Body:
    """What one module holds, before the rules of reach apply."""

    items: list[Item] = field(default_factory=list)
    impls: list[Impl] = field(default_factory=list)
    uses: list[Use] = field(default_factory=list)  # the `pub use` lines
    mods: list[Mod] = field(default_factory=list)
    macros: list[Item] = field(default_factory=list)  # `#[macro_export]`, named at the crate root


@dataclass
class Listing:
    path: str  # the path of the module in the crate, `` for the root
    items: list[Item]

    def count(self) -> int:
        return sum(i.count() for i in self.items)


@dataclass
class CrateListing:
    reexports: str  # the lines that name the items of other crates
    modules: list[Listing]


# ---------------------------------------------------------------- lexer

RAW_STRING = re.compile(r'(?:b|c)?r(#*)"')


def lex(src: str) -> tuple[list[Tok], dict[int, int]]:
    """The tokens of `src`, and the index of the closing bracket of each opener."""
    toks: list[Tok] = []
    match: dict[int, int] = {}
    stack: list[int] = []
    i, n = 0, len(src)

    def add(kind: str, text: str, start: int, end: int) -> None:
        toks.append(Tok(kind, text, start, end))

    while i < n:
        c = src[i]
        if c.isspace():
            i += 1
        elif src.startswith("//", i):
            end = src.find("\n", i)
            end = n if end < 0 else end
            if src.startswith("///", i) and not src.startswith("////", i):
                add("doc", src[i + 3 : end].strip(), i, end)
            i = end
        elif src.startswith("/*", i):
            depth, i = 1, i + 2
            while depth and i < n:
                if src.startswith("/*", i):
                    depth, i = depth + 1, i + 2
                elif src.startswith("*/", i):
                    depth, i = depth - 1, i + 2
                else:
                    i += 1
        elif (m := RAW_STRING.match(src, i)) and not src[i - 1 : i].isalnum():
            end = src.find('"' + m.group(1), m.end())
            end = end + 1 + len(m.group(1))
            add("str", src[i:end], i, end)
            i = end
        elif c == '"' or (c in "bc" and src.startswith('"', i + 1)):
            j = i + (2 if c != '"' else 1)
            while src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            add("str", src[i : j + 1], i, j + 1)
            i = j + 1
        elif c == "'" or (c == "b" and src.startswith("'", i + 1)):
            start = i
            if c == "b":
                i += 1
            if src[i + 1] == "\\" or src[i + 2 : i + 3] == "'":
                j = i + 3 if src[i + 1] == "\\" else i + 2
                while src[j] != "'":
                    j += 1
                add("str", src[start : j + 1], start, j + 1)
                i = j + 1
            else:
                j = i + 1
                while j < n and (src[j].isalnum() or src[j] == "_"):
                    j += 1
                add("lt", src[i:j], i, j)
                i = j
        elif c.isalpha() or c == "_":
            j = i + 1
            while j < n and (src[j].isalnum() or src[j] == "_"):
                j += 1
            if src.startswith("r#", i) and j == i + 1:
                j = i + 2
                while j < n and (src[j].isalnum() or src[j] == "_"):
                    j += 1
            add("id", src[i:j], i, j)
            i = j
        elif c.isdigit():
            j = i + 1
            while j < n and (
                src[j].isalnum()
                or src[j] == "_"
                or (src[j] == "." and src[j + 1 : j + 2].isdigit())
            ):
                j += 1
            add("num", src[i:j], i, j)
            i = j
        elif c in "([{":
            stack.append(len(toks))
            add("open", c, i, i + 1)
            i += 1
        elif c in ")]}":
            match[stack.pop()] = len(toks)
            add("close", c, i, i + 1)
            i += 1
        else:
            op = next((p for p in MULTI_PUNCT if src.startswith(p, i)), c)
            add("p", op, i, i + len(op))
            i += len(op)
    return toks, match


# --------------------------------------------------------------- parser


# The widest first sentence of a documentation line, for an item and for a
# member of an item. A member has the name of its type above it.
DOC_WIDTH = (36, 0)


def clean_doc(line: str) -> str:
    """The first sentence of a documentation line, without the brackets of
    intra-doc links."""
    line = re.sub(r"\[(`[^`]*`)\]", r"\1", line)
    sentence = re.match(r".*?[.:;](?=\s|$)", line)
    return sentence.group(0).rstrip(".:;") if sentence else line


def shorten(doc: str, width: int) -> str:
    """`doc`, cut at a word if it is longer than `width`."""
    if len(doc) <= width:
        return doc
    if width == 0:
        return ""
    return doc[:width].rsplit(" ", 1)[0] + "…"


def render(toks: list[Tok]) -> str:
    """The text of tokens on one line, with the spacing of the source."""
    kept: list[Tok] = []
    for t in toks:
        if t.kind == "close" and kept and kept[-1].text == ",":
            kept.pop()
        kept.append(t)
    out: list[str] = []
    prev: Tok | None = None
    for t in kept:
        glued = (
            prev is None
            or t.start == prev.end
            or prev.text in ("(", "[", "<")
            or t.text in (")", "]", ">")
        )
        out.append(t.text if glued else " " + t.text)
        prev = t
    return "".join(out)


class Parser:
    """The items of one source file."""

    def __init__(self, path: Path, idents: frozenset[str]):
        self.path = path
        self.src = path.read_text()
        self.toks, self.match = lex(self.src)
        self.idents = idents

    # -- small readers over the tokens

    def text(self, i: int) -> str:
        return self.toks[i].text if i < len(self.toks) else ""

    def after(self, i: int) -> int:
        """The index after the token at `i`, or after its whole group."""
        return self.match[i] + 1 if self.toks[i].kind == "open" else i + 1

    def scan(self, i: int, hi: int, stops: tuple[str, ...]) -> int:
        """The first index from `i` at bracket depth 0 whose text is in `stops`."""
        while i < hi and self.text(i) not in stops:
            i = self.after(i)
        return i

    def angle_end(self, i: int) -> int:
        """The index after the `<...>` that starts at `i`."""
        depth = 0
        while True:
            t = self.text(i)
            depth += (t == "<") - (t == ">")
            i = self.after(i)
            if depth == 0:
                return i

    def span(self, lo: int, hi: int) -> str:
        """The signature text of tokens `lo` to `hi`, without attributes."""
        return render(self.plain(lo, hi))

    def plain(self, lo: int, hi: int) -> list[Tok]:
        out: list[Tok] = []
        i = lo
        while i < hi:
            if self.toks[i].kind == "doc":
                i += 1
            elif self.text(i) == "#" and self.text(i + 1) == "[":
                i = self.after(i + 1)
            else:
                out.append(self.toks[i])
                i += 1
        return out

    def split_commas(self, lo: int, hi: int) -> list[tuple[int, int]]:
        """The ranges between the commas at depth 0 (and outside `<...>`)."""
        parts, start, depth, i = [], lo, 0, lo
        while i < hi:
            t = self.text(i)
            depth += (t == "<") - (t == ">")
            if t == "," and depth == 0:
                parts.append((start, i))
                start = i + 1
            i = self.after(i)
        if start < hi:
            parts.append((start, hi))
        return parts

    # -- attributes and visibility

    def attributes(self, i: int, hi: int) -> tuple[list[str], list[str], int]:
        """The attributes and the documentation lines before an item."""
        attrs, docs = [], []
        while i < hi:
            if self.toks[i].kind == "doc":
                docs.append(self.toks[i].text)
                i += 1
            elif self.text(i) == "#":
                j = i + 2 if self.text(i + 1) == "!" else i + 1
                close = self.match[j]
                attrs.append("".join(t.text for t in self.toks[j + 1 : close]))
                i = close + 1
            else:
                break
        return attrs, docs, i

    @staticmethod
    def left_out(attrs: list[str]) -> bool:
        """The attributes mark an item that a user does not call."""
        for a in attrs:
            if a == "doc(hidden)":
                return True
            if a.startswith("cfg("):
                words = set(re.findall(r"\w+", a))
                features = set(re.findall(r'"(\w+)"', a))
                if "not(test)" not in a and words & TEST_WORDS:
                    return True
                if features & TEST_FEATURES and "not(" not in a:
                    return True
        return False

    def visibility(self, i: int) -> tuple[bool, int]:
        """Whether the item at `i` is `pub` without a restriction, and the next index."""
        if self.text(i) != "pub":
            return False, i
        if self.text(i + 1) == "(":
            return False, self.after(i + 1)
        return True, i + 1

    # -- items

    def body(self, lo: int, hi: int, cd: Path, implicit_pub: bool = False) -> Body:
        """The items of the tokens `lo` to `hi`. `cd` holds the files of child modules."""
        out = Body()
        i = lo
        while i < hi:
            attrs, docs, i = self.attributes(i, hi)
            if i >= hi:
                break
            public, i = self.visibility(i)
            public = public or implicit_pub
            skip = self.left_out(attrs)
            i = self.item(i, hi, cd, attrs, docs, public and not skip, skip, out)
        return out

    def item(
        self,
        i: int,
        hi: int,
        cd: Path,
        attrs: list[str],
        docs: list[str],
        public: bool,
        skip: bool,
        out: Body,
    ) -> int:
        """Read the item at `i` into `out`, and return the index after it."""
        head = i
        doc = clean_doc(next((d for d in docs if d), ""))
        while self.text(i) in QUALIFIERS or (
            self.text(i) == "const" and self.text(i + 1) in ({"fn"} | QUALIFIERS)
        ):
            i += 2 if self.toks[i + 1].kind == "str" else 1
        kw = self.text(i)
        if kw == "fn":
            end = self.scan(i, hi, ("{", ";"))
            if public:
                name = self.text(i + 1)
                out.items.append(self.function(head, end, name, doc, attrs))
            return self.after(end)
        if kw in ("struct", "union"):
            return self.structure(head, i, hi, doc, public, out)
        if kw == "enum":
            end = self.scan(i, hi, ("{",))
            if public:
                out.items.append(
                    Item("enum", self.text(i + 1), self.span(head, end) + " " + self.variants(end), doc)
                )
            return self.after(end)
        if kw == "trait":
            end = self.scan(i, hi, ("{",))
            members = self.body(end + 1, self.match[end], cd, implicit_pub=True)
            out.macros.extend(members.macros)
            if public:
                out.items.append(
                    Item("trait", self.text(i + 1), self.span(head, end), doc, members.items)
                )
            return self.after(end)
        if kw == "type":
            end = self.scan(i, hi, (";",))
            if public:
                out.items.append(Item("type", self.text(i + 1), self.span(head, end), doc))
            return end + 1
        if kw in ("const", "static"):
            end = self.scan(i, hi, (";",))
            if public and self.text(i + 1) != "_":
                sig_end = self.scan(i, end, ("=",))
                name = self.text(i + 2) if self.text(i + 1) == "mut" else self.text(i + 1)
                out.items.append(Item("const", name, self.span(head, sig_end), doc))
            return end + 1
        if kw == "mod":
            return self.module(i, hi, cd, attrs, public, skip, out)
        if kw == "use":
            end = self.scan(i, hi, (";",))
            if public:
                out.uses.extend(self.use_tree(i + 1, end, []))
            return end + 1
        if kw == "impl":
            end = self.scan(i, hi, ("{",))
            if not skip and not self.is_trait_impl(i, end):
                out.impls.append(self.impl(i, end, cd, head))
            return self.after(end)
        if kw == "macro_rules" and self.text(i + 1) == "!":
            if "macro_export" in attrs and not skip:
                out.macros.append(Item("macro", self.text(i + 2), self.text(i + 2) + "!", doc))
            return self.after(i + 3) + (self.text(self.after(i + 3)) == ";")
        # Another item that a user cannot name here: an `extern` block, an
        # `extern crate`, or a macro call that writes items.
        end = self.scan(i, hi, (";", "{"))
        return self.after(end)

    def function(self, head: int, end: int, name: str, doc: str, attrs: list[str]) -> Item:
        for a in attrs:
            if m := re.fullmatch(r"proc_macro_derive\((\w+)(?:,attributes\((.*)\))?\)", a):
                return Item("derive", m.group(1), f"#[derive({m.group(1)})]", doc)
            if a == "proc_macro_attribute":
                return Item("derive", name, f"#[{name}]", doc)
            if a == "proc_macro":
                return Item("macro", name, f"{name}!", doc)
        bounds = next(
            (k for k in range(head, end) if self.toks[k].text == "where" and self.toks[k].kind == "id"),
            end,
        )
        return Item("fn", name, self.span(head, bounds), doc)

    def structure(self, head: int, i: int, hi: int, doc: str, public: bool, out: Body) -> int:
        name = self.text(i + 1)
        j = i + 2
        if self.text(j) == "<":
            j = self.angle_end(j)
        if self.text(j) == "(":
            close = self.match[j]
            end = self.scan(close + 1, hi, (";", "{"))
            if public:
                fields = []
                for lo, up in self.split_commas(j + 1, close):
                    is_pub, rest = self.visibility(self.attributes(lo, up)[2])
                    fields.append(self.span(rest, up) if is_pub else "_")
                sig = self.span(head, j) + "(" + ", ".join(fields) + ")" + self.span(close + 1, end)
                out.items.append(Item("struct", name, sig, doc))
            return end + 1
        end = self.scan(j, hi, (";", "{"))
        if self.text(end) == ";":
            if public:
                out.items.append(Item("struct", name, self.span(head, end), doc))
            return end + 1
        if public:
            shown, hidden = [], False
            for lo, up in self.split_commas(end + 1, self.match[end]):
                at = self.attributes(lo, up)[2]
                is_pub, rest = self.visibility(at)
                if is_pub:
                    shown.append(self.text(rest))
                else:
                    hidden = True
            if hidden:
                shown.append("..")
            body = " { " + ", ".join(shown) + " }" if shown != [".."] else ""
            out.items.append(Item("struct", name, self.span(head, end) + body, doc))
        return self.after(end)

    def variants(self, brace: int) -> str:
        """The names of the variants. Their payloads are in the source."""
        names = [
            self.text(self.attributes(lo, up)[2])
            for lo, up in self.split_commas(brace + 1, self.match[brace])
        ]
        return "{ " + ", ".join(names) + " }"

    def module(
        self, i: int, hi: int, cd: Path, attrs: list[str], public: bool, skip: bool, out: Body
    ) -> int:
        name = self.text(i + 1)
        if self.text(i + 2) == ";":
            end = i + 3
            if skip:
                return end
            if any(a.startswith("path") for a in attrs):
                raise ValueError(f"{self.path}: #[path] is not supported, on module {name}")
            out.mods.append(Mod(name, public, load_module(cd, name, self.idents)))
            return end
        end = self.match[i + 2]
        if not skip:
            body = self.body(i + 3, end, cd / name)
            out.mods.append(Mod(name, public, body))
        return end + 1

    def is_trait_impl(self, i: int, end: int) -> bool:
        """The impl header at `i` names a trait: `for` appears outside `<...>`."""
        depth = 0
        for k in range(i + 1, end):
            t = self.text(k)
            depth += (t == "<") - (t == ">")
            if t == "for" and depth == 0 and self.text(k + 1) != "<":
                return True
        return False

    def impl(self, i: int, end: int, cd: Path, head: int) -> Impl:
        j = i + 1
        params: list[str] = []
        if self.text(j) == "<":
            k = self.angle_end(j)
            params = [self.span(a, b) for a, b in self.split_commas(j + 1, k - 1)]
            j = k
        while self.text(j) in ("&", "dyn", "mut"):
            j += 1
        # The last segment of the path that names the type.
        k = j
        while self.toks[k].kind == "id" and self.text(k + 1) == "::":
            k += 2
        name = self.text(k)
        where = self.scan(k + 1, end, ("where",))
        args = self.span(k + 1, where)
        plain = (
            where == end
            and (args == "" or args == "<" + ", ".join(params) + ">")
            and all(re.fullmatch(r"'?\w+", p) for p in params)
            and k == j
        )
        members = self.body(end + 1, self.match[end], cd).items
        return Impl(name, self.span(head, end), plain, members)

    def use_tree(self, i: int, hi: int, prefix: list[str]) -> list[Use]:
        """The names that a `use` tree brings in, as paths."""
        segs = list(prefix)
        while i < hi:
            t = self.toks[i]
            if t.text == "::":
                i += 1
            elif t.kind == "id" and self.text(i + 1) != "as":
                segs.append(t.text)
                i += 1
            elif t.kind == "id":
                alias = self.text(i + 2)
                return [Use(segs + [t.text], alias)]
            elif t.text == "*":
                return [Use(segs, "*")]
            elif t.text == "{":
                out: list[Use] = []
                for lo, up in self.split_commas(i + 1, self.match[i]):
                    out.extend(self.use_tree(lo, up, segs))
                return out
            else:
                i += 1
        return [Use(segs, segs[-1])] if segs else []


def load_module(cd: Path, name: str, idents: frozenset[str]) -> Body:
    """The body of `mod name;`, read from the file next to its parent."""
    for path in (cd / f"{name}.rs", cd / name / "mod.rs"):
        if path.exists():
            parser = Parser(path, idents)
            child_dir = path.parent if path.name == "mod.rs" else path.parent / path.stem
            return parser.body(0, len(parser.toks), child_dir)
    raise FileNotFoundError(f"module {name} has no file under {cd}")


# --------------------------------------------------------------- reach


def mark_reach(mod: Mod, reachable: bool) -> None:
    mod.reachable = reachable
    for sub in mod.body.mods:
        mark_reach(sub, reachable and sub.public)


def find(mod: Mod, name: str) -> Mod | None:
    return next((m for m in mod.body.mods if m.name == name), None)


def exports(mod: Mod, parents: list[Mod], root: Mod) -> list[tuple[Item, Body]]:
    """The items that a user can name in `mod`, each with the body that defines it."""
    out = [(item, mod.body) for item in mod.body.items]
    for use in mod.body.uses:
        glob = use.alias == "*"
        target, rest = resolve(mod, parents, root, use.path + ["*"] if glob else use.path)
        # A public module lists its items at its own place.
        if target is None or target.reachable:
            continue
        pool = exports(target, parents_of(root, target), root)
        out.extend(pool if glob else [(i, b) for i, b in pool if i.name == rest[0]])
    return out


def parents_of(root: Mod, target: Mod) -> list[Mod]:
    """The modules from the root down to the parent of `target`."""

    def walk(mod: Mod, chain: list[Mod]) -> list[Mod] | None:
        if mod is target:
            return chain
        for sub in mod.body.mods:
            found = walk(sub, chain + [mod])
            if found is not None:
                return found
        return None

    return walk(root, []) or []


def resolve(
    mod: Mod, parents: list[Mod], root: Mod, path: list[str]
) -> tuple[Mod | None, list[str]]:
    """The module that a `use` path of `mod` ends in, and the path after it.

    The result is `(None, [])` when the path leaves the crate.
    """
    cur, chain = mod, parents
    segs = list(path)
    if segs and segs[0] == "crate":
        cur, chain, segs = root, [], segs[1:]
    elif segs and segs[0] == "self":
        segs = segs[1:]
    else:
        while segs and segs[0] == "super":
            cur, chain, segs = chain[-1], chain[:-1], segs[1:]
    # All segments but the last name modules.
    while len(segs) > 1:
        nxt = find(cur, segs[0])
        if nxt is None:
            return None, []
        cur, chain, segs = nxt, chain + [cur], segs[1:]
    return cur, segs


def module_listings(root: Mod) -> list[Listing]:
    """One listing for each module that a user can reach, in path order."""
    listings: dict[str, list[Item]] = {}

    def attach(item: Item, body: Body) -> Item:
        shown = Item(item.kind, item.name, item.sig, item.doc, list(item.children))
        if item.kind in ("struct", "enum", "trait", "type"):
            for impl in body.impls:
                if impl.self_name != item.name:
                    continue
                if impl.plain:
                    shown.children.extend(impl.items)
                else:
                    shown.children.append(Item("impl", item.name, impl.header, "", list(impl.items)))
        shown.children = unique(shown.children)
        return shown

    def walk(mod: Mod, parents: list[Mod], path: str) -> None:
        if not mod.reachable:
            return
        items = [attach(i, b) for i, b in exports(mod, parents, root)]
        listings.setdefault(path, []).extend(items)
        for sub in mod.body.mods:
            walk(sub, parents + [mod], f"{path}::{sub.name}" if path else sub.name)

    walk(root, [], "")
    return [Listing(p, unique(items)) for p, items in sorted(listings.items())]


def unique(items: list[Item]) -> list[Item]:
    """The items without a second line that repeats the first (`cfg` variants)."""
    seen: set[tuple[str, str]] = set()
    out = []
    for item in items:
        key = (item.kind, item.sig)
        if key not in seen:
            seen.add(key)
            out.append(item)
    return out


def all_macros(mod: Mod) -> list[Item]:
    return mod.body.macros + [m for sub in mod.body.mods for m in all_macros(sub)]


def reexport_lines(root: Mod, idents: frozenset[str]) -> str:
    """One line for each other crate of the workspace that the crate re-exports from."""
    found: dict[str, list[str]] = {}

    def walk(mod: Mod, path: str) -> None:
        if not mod.reachable:
            return
        for use in mod.body.uses:
            if use.path and use.path[0] in idents:
                shown = use.alias
                if use.alias == "*":
                    shown = "::".join(use.path[1:]) + "::*"
                where = f" in {path}" if path else ""
                found.setdefault(f"{use.path[0]}{where}", []).append(shown)
        for sub in mod.body.mods:
            walk(sub, f"{path}::{sub.name}" if path else sub.name)

    walk(root, "")
    return "\n".join(
        f"Re-exports from {src}: {', '.join(sorted(names))}" for src, names in sorted(found.items())
    )


def crate_items(crate: Crate, idents: frozenset[str]) -> CrateListing:
    parser = Parser(crate.root, idents)
    body = parser.body(0, len(parser.toks), crate.root.parent)
    root = Mod("", True, body)
    mark_reach(root, True)
    listings = module_listings(root)
    macros = all_macros(root)
    if macros:
        listings = [Listing("", macros + listings[0].items), *listings[1:]]
    listings = [Listing(m.path, documented(m.items)) for m in listings]
    return CrateListing(reexport_lines(root, idents), [m for m in listings if m.items])


def documented(items: list[Item]) -> list[Item]:
    """The items that have a doc line or a listed member. The catalogue
    says what each item is for, so an item with no doc line has no entry."""
    kept = []
    for item in items:
        members = documented(item.children)
        if item.doc or members:
            kept.append(replace(item, children=members))
    return kept


def render_item(item: Item, depth: int = 0) -> list[str]:
    doc = shorten(item.doc, DOC_WIDTH[min(depth, 1)])
    line = "  " * depth + item.sig + (f" // {doc}" if doc else "")
    lines = [line]
    for child in item.children:
        lines.extend(render_item(child, depth + 1))
    return lines
