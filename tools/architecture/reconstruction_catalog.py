"""Static preflight for new Python pilots. No dynamic discovery or test dispatch."""
import ast
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

if __package__:
    from . import focused
else:
    import focused


HEADER = "id\tname\tsha256\tnote\treason"


def _source(root, path):
    # These checks assume a stable checkout. Never follow an alternate origin
    # to find a method missing from one of the two controlled namespaces.
    if path.resolve() != path or not path.is_relative_to(root) or not path.is_file():
        raise ValueError(f"invalid catalog input {path.name}")
    return path


def _assigned(body):
    return {node.id for stmt in body if isinstance(stmt, (ast.Assign, ast.AnnAssign))
            for node in ast.walk(stmt) if isinstance(node, ast.Name)
            and isinstance(node.ctx, ast.Store)}


def _definitions(rel, data):
    """Inventory the explicit unittest.TestCase convention, without importing it."""
    tree = ast.parse(data, filename=str(rel))
    module_digest = sha256(data).hexdigest()
    module = ".".join(rel.with_suffix("").parts)
    lines = data.splitlines(keepends=True)
    classes = _assigned(tree.body)
    for cls in tree.body:
        if not isinstance(cls, ast.ClassDef):
            continue
        if cls.name in classes:
            raise ValueError(f"duplicate class {module}.{cls.name}")
        classes.add(cls.name)
        tests = [fn for fn in cls.body if isinstance(fn, (ast.FunctionDef, ast.AsyncFunctionDef))
                 and fn.name.startswith("test")]
        if not tests:
            continue
        if [ast.unparse(b) for b in cls.bases] != ["unittest.TestCase"]:
            raise ValueError(f"unsupported test class {module}.{cls.name}")
        assigned = _assigned(cls.body)
        for method in tests:
            name = f"{module}.{cls.name}.{method.name}"
            if (method.name in assigned or isinstance(method, ast.AsyncFunctionDef)
                    or ast.unparse(method.args) != "self" or not focused.valid_name("python", name, "-")):
                raise ValueError(f"invalid or duplicate method {name}")
            start = min([method.lineno, *(d.lineno for d in method.decorator_list)])
            digest = sha256(b"".join(lines[start-1:method.end_lineno])).hexdigest()
            yield dict(name=name, source=rel.as_posix(), line=method.lineno,
                                 sha256=digest, module_sha256=module_digest,
                                 decorated=bool(cls.decorator_list or method.decorator_list))


def _methods(root):
    methods = {}
    for folder, pattern in (("tests/reconstrucao", "*.py"), ("tools/architecture", "test_*.py")):
        base = root / folder
        if base.resolve() != base or not base.is_dir():
            raise ValueError(f"invalid catalog directory {folder}")
        paths = base.rglob(pattern) if folder.startswith("tests/") else base.glob(pattern)
        for path in sorted(paths):
            rel = path.relative_to(root)
            if not all(part.isidentifier() for part in rel.with_suffix("").parts):
                raise ValueError(f"ambiguous module path {rel}")
            data = _source(root, path).read_bytes()
            for method in _definitions(rel, data):
                name = method["name"]
                if name in methods:
                    raise ValueError(f"duplicate method {name}")
                methods[name] = method
    return methods


def _diagnostics(root, path, methods, cases):
    lines = path.read_text(encoding="utf-8").splitlines()
    if not lines or lines[0] != HEADER:
        raise ValueError("invalid diagnostics header")
    result = {}
    for line in lines[1:]:
        key, name, digest, note, reason = line.split("\t")
        if (not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]*", key) or key in result or key in cases
                or name not in methods or methods[name]["sha256"] != digest
                or reason.strip() in ("", "-") or not re.fullmatch(
                    r"docs/research/reconstrucao/tdd_[a-z0-9_]+\.md", note)):
            raise ValueError(f"unverified diagnostic {key}")
        text = _source(root, root / note).read_text(encoding="utf-8")
        if not all(re.search(rf"(?<![\w.-]){re.escape(token)}(?![\w-])", text)
                   for token in [key, name.rsplit(".", 1)[1]]):
            raise ValueError(f"missing diagnostic documentation {key}")
        result[key] = dict(**methods.pop(name), reason=reason, note=note)
    return result


def inspect(root):
    """Every method is either registered or a separately documented diagnostic."""
    root = root.resolve()
    manifest = _source(root, root / "tests/reconstrucao/cases.tsv")
    exceptions = _source(root, root / "tools/architecture/diagnostic_methods.tsv")
    cases = focused._cases(manifest)
    methods = _methods(root)
    registered = {}
    for key, (target, name, _) in cases.items():
        if target == "python":
            if name not in methods:
                raise ValueError(f"missing campaign method for {key}: {name}")
            registered[key] = methods.pop(name)
    diagnostics = _diagnostics(root, exceptions, methods, cases)
    if methods:
        raise ValueError("unregistered methods: " + ", ".join(sorted(methods)))
    if not registered:
        raise ValueError("no registered Python methods")
    return dict(version=1, python=registered, diagnostics=diagnostics, rust=len(cases)-len(registered),
                manifest_sha256=sha256(manifest.read_bytes()).hexdigest(),
                diagnostics_sha256=sha256(exceptions.read_bytes()).hexdigest())


if __name__ == "__main__":
    if len(sys.argv) != 1:
        sys.exit("usage: reconstruction_catalog.py")
    try:
        print(json.dumps(inspect(focused.ROOT), sort_keys=True))
    except (OSError, ValueError, SyntaxError) as error:
        sys.exit(f"reconstruction_catalog: {error}")
