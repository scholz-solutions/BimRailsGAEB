"""Walk the official schema graph. Sample lexical values from its facets and public files."""

from collections import Counter, defaultdict
from functools import lru_cache
from itertools import count
from string import printable

import branches
import reach
import xmlschema
from hypothesis import find, settings
from hypothesis import strategies as st
from lxml import etree as ET

vocabulary = defaultdict(Counter)


def collect(trees):
    for tree in trees:
        for node in tree.iter():
            if (
                isinstance(node.tag, str)
                and not len(node)
                and node.text
                and len(node.text) < 100
            ):
                vocabulary[ET.QName(node).localname][node.text] += 1
                vocabulary[None][node.text] += 1


@lru_cache(maxsize=1024)
def values(t, name):
    if t.enumeration:
        return tuple(map(str, t.enumeration))
    samples = vocabulary[None].most_common(50) + vocabulary[name].most_common(10)
    candidates = tuple(dict.fromkeys(s for s, _ in samples if t.is_valid(s)))
    if not candidates:
        more = vocabulary[t.primitive_type.local_name.capitalize()]
        candidates = tuple(s for s in ["", *more] if t.is_valid(s))
    if not candidates:
        generator = st.from_regex(
            t.patterns.patterns[0], fullmatch=True, alphabet=printable
        )
        config = settings(database=None, derandomize=True)
        return (find(generator, t.is_valid, settings=config),)
    return candidates


class Builder:
    def __init__(self, row, pick):
        self.version, self.phase, self.ns, self.family = row[1:]
        self.pick = pick
        self.ids = count(1)
        self.overrides = {}

    def literal(self, decl):
        if decl.fixed is not None:
            return decl.fixed
        if decl.local_name == "Version":
            return self.version
        if decl.local_name == "DP" and decl.type.is_valid(self.phase):
            return self.phase
        t = decl.type if decl.type.is_simple() else decl.type.content
        if t.local_name == "ID":
            return f"id{next(self.ids)}"
        if t.local_name == "IDREF":
            return "id1"
        return self.pick(values(t, decl.local_name))

    def children(self, group, ancestors):
        if not group.min_occurs:
            return []
        parts = [part for part in group if part.max_occurs != 0]
        if group.model == "choice":
            # Prefer terminating branches in the recursive BoQ/description types.
            parts.sort(
                key=lambda c: (
                    getattr(c, "type", None) in ancestors,
                    c.min_occurs,
                )
            )
            for part in parts:
                try:
                    return self.expand(part, ancestors) * group.min_occurs
                except ValueError:
                    pass
            raise ValueError(group)
        return [
            child
            for _ in range(group.min_occurs)
            for part in parts
            for child in self.expand(part, ancestors)
        ]

    def expand(self, part, ancestors):
        if isinstance(part, xmlschema.validators.XsdGroup):
            return self.children(part, ancestors)
        required = part.local_name == self.family and len(ancestors) == 1
        return [
            self.node(part, ancestors)
            for _ in range(max(int(required), part.min_occurs))
        ]

    def node(self, decl, ancestors=()):
        if decl.type in ancestors:
            raise ValueError("recursive branch")
        node = self.element(decl)
        t = decl.type
        if t.is_simple() or t.has_simple_content():
            node.text = self.literal(decl)
        elif t.content is not None:
            node.extend(self.children(t.content, (*ancestors, t)))
        return node

    def alternate(self, decl, ancestors):
        t, dynamic = self.overrides[decl]
        sample = reach.as_type(decl, t)
        plan = branches.plans(branches.paths(sample))[0]
        result = branches.node(self, plan, (sample,), ancestors)
        if dynamic:
            result.set(reach.XSI_TYPE, t.local_name)
        return result

    def element(self, decl):
        node = ET.Element(decl.name, nsmap={None: self.ns})
        for name, attr in decl.attributes.items():
            if attr.use == "required":
                node.set(name, self.literal(attr))
        return node


def plans(schema, entry):
    paths = list(branches.paths(entry))
    complete = branches.plans(paths)
    for plan in complete:
        yield plan, {}
    by_decl = {path[-1]: path for path in paths}
    seen = set()
    for decl, path in by_decl.items():
        for member in getattr(decl.type, "member_types", ()):
            if member.enumeration and member not in seen:
                seen.add(member)
                yield branches.plans([path])[0], {decl: (member, False)}
    _, attrs = reach.declarations(entry)
    for decl, t in reach.alternatives(schema, by_decl.keys(), attrs):
        yield (
            next(plan for plan in complete if by_decl[decl] in plan),
            {decl: (t, True)},
        )
