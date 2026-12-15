"""Plan compatible paths to local declarations in a phase's effective schema."""

from collections import deque

from xmlschema.validators import XsdGroup


def particles(group, path):
    if group.max_occurs == 0:
        return
    for part in group:
        if part.max_occurs == 0:
            continue
        if isinstance(part, XsdGroup):
            yield from particles(part, (*path, part))
        elif part.name and part.target_namespace == path[0].target_namespace:
            yield (*path, part)


def paths(root):
    """Use a shortest path to each declaring type, including recursive edges once."""
    todo = deque([(root,)])
    visited = set()
    while todo:
        path = todo.popleft()
        yield path
        t = path[-1].type
        if t in visited or t.is_simple() or t.has_simple_content():
            continue
        visited.add(t)
        todo.extend(particles(t.content, (*path, t.content)))


def plans(targets):
    """Pack paths until a single-occurrence choice needs a different arm."""
    result = []
    for path in targets:
        constraints = [
            (path[: i + 1], path[i + 1])
            for i, p in enumerate(path[:-1])
            if isinstance(p, XsdGroup)
            and p.model == "choice"
            and p.max_occurs is not None
        ]
        for plan in result:
            if all(
                key not in plan
                or child in plan[key]
                or len(plan[key]) < key[-1].max_occurs
                for key, child in constraints
            ):
                break
        else:
            plan = {}
            result.append(plan)
        for i, step in enumerate(path):
            plan.setdefault(path[:i], set()).add(step)
        plan.setdefault(path, set())
    return result


def group_nodes(builder, plan, path, ancestors):
    group = path[-1]
    selected = plan.get(path, set())
    if not selected:
        return builder.children(group, ())
    parts = list(group)
    if group.model == "choice":
        parts = [p for p in parts if p in selected]
    children = []
    for part in parts:
        if part not in selected:
            children.extend(
                builder.expand(part, ancestors if len(ancestors) == 1 else ())
            )
        elif isinstance(part, XsdGroup):
            children.extend(group_nodes(builder, plan, (*path, part), ancestors))
        else:
            children.append(node(builder, plan, (*path, part), ancestors))
            for _ in range(1, part.min_occurs):
                children.append(builder.node(part, ancestors))
    return children


def node(builder, plan, path, ancestors=()):
    decl = path[-1]
    if decl in builder.overrides:
        return builder.alternate(decl, ancestors)
    t = decl.type
    if t.is_simple() or t.has_simple_content():
        result = builder.node(decl, ancestors)
    else:
        result = builder.element(decl)
        result.extend(group_nodes(builder, plan, (*path, t.content), (*ancestors, t)))
    for name, attr in decl.attributes.items():
        if name and attr.use == "optional":
            result.set(name, builder.literal(attr))
    return result
