"""Embedded editor check. Read the source from stdin and never run it."""
import json
import sys


def unreachable(source):
    import ast

    lines = source.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    warnings = []

    def exits(statement):
        if isinstance(statement, ast.If):
            if returns(statement.body) and returns(statement.orelse):
                return "branches"
        elif isinstance(statement, (ast.Return, ast.Raise, ast.Break, ast.Continue)):
            return type(statement).__name__.lower()
        return None

    def returns(block):
        for statement in block:
            exit_kind = exits(statement)
            if exit_kind:
                return exit_kind in ("return", "branches")
        return False

    def visit(node):
        if isinstance(node, ast.expr):
            return
        # Only propagate a direct exit to siblings in this exact suite.
        # A loop, function, try handler or finally block has its own flow.
        for _, field in ast.iter_fields(node):
            if isinstance(field, ast.AST):
                visit(field)
            elif isinstance(field, list):
                reason = None
                for item in field:
                    if not isinstance(item, ast.AST):
                        continue
                    if reason:
                        # Python AST offsets are UTF-8 bytes, the editor uses characters.
                        prefix = lines[item.lineno - 1].encode("utf-8")[:item.col_offset]
                        warnings.append(dict(line=item.lineno, column=len(prefix.decode("utf-8")) + 1,
                                             reason=reason))
                        break  # Only flag the first statement in each unreachable block.
                    visit(item)
                    reason = exits(item)

    visit(ast.parse(source, "<editor>"))
    return sorted(warnings, key=lambda w: w["line"])


source = sys.stdin.buffer.read().decode("utf-8")
try:
    # Parsing alone would accept e.g. a return outside a function.
    compile(source, "<editor>", "exec")
except SyntaxError as e:
    error = dict(line=max(e.lineno or 1, 1), column=max(e.offset or 1, 1),
                 message=type(e).__name__ + ": " + e.msg)
    print(json.dumps(dict(error=error, warnings=[])))
else:
    warnings = unreachable(source) if sys.argv[1] == "live" else []
    print(json.dumps(dict(error=None, warnings=warnings)))
