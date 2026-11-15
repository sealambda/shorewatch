"""Minimal KiCad s-expression reader and writer.

Atoms are `str`; quoted strings are `Q`, so they round-trip with their quotes.
"""

import re

_TOKEN = re.compile(r'\s*(?:(\()|(\))|"((?:[^"\\]|\\.)*)"|([^\s()"]+))')


class Q(str):
    """A quoted string atom."""


def parse(text: str) -> list:
    stack: list[list] = [[]]
    pos = 0
    while True:
        m = _TOKEN.match(text, pos)
        if not m or m.end() == pos:
            break
        pos = m.end()
        opened, closed, quoted, atom = m.groups()
        if opened:
            stack.append([])
        elif closed:
            done = stack.pop()
            stack[-1].append(done)
        elif quoted is not None:
            stack[-1].append(Q(re.sub(r"\\(.)", lambda m: "\n" if m[1] == "n" else m[1], quoted)))
        else:
            stack[-1].append(atom)
    if len(stack) != 1 or len(stack[0]) != 1:
        raise ValueError("unbalanced s-expression")
    return stack[0][0]


def _atom(a) -> str:
    if isinstance(a, Q):
        return '"' + a.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'
    if isinstance(a, float):
        text = f"{a:.4f}".rstrip("0").rstrip(".")
        return "0" if text in ("-0", "") else text
    return str(a)


def dump(node, indent: int = 0) -> str:
    """Pretty-print: a list holding only atoms stays on one line, otherwise one child per line."""
    if not isinstance(node, list):
        return _atom(node)
    if not any(isinstance(c, list) for c in node):
        return "(" + " ".join(_atom(c) for c in node) + ")"
    pad = "\t" * (indent + 1)
    n_head = next(i for i, c in enumerate(node) if isinstance(c, list))
    lines = ["(" + " ".join(_atom(c) for c in node[:n_head])]
    lines += [pad + dump(c, indent + 1) for c in node[n_head:]]
    return "\n".join(lines) + "\n" + "\t" * indent + ")"


def find(node: list, key: str) -> list | None:
    """First child list whose head is `key`."""
    return next((c for c in node if isinstance(c, list) and c and c[0] == key), None)


def find_all(node: list, key: str) -> list[list]:
    return [c for c in node if isinstance(c, list) and c and c[0] == key]
