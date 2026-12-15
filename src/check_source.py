"""Embedded editor check. Read the source from stdin and never run it."""
import json
import sys
import threading


def unreachable(source):
    import ast

    lines = source.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    warnings = []

    def exits(statement):
        """Why nothing after this statement in the same block can run, or None."""
        if not isinstance(statement, ast.If):
            if isinstance(statement, (ast.Return, ast.Raise, ast.Break, ast.Continue)):
                return type(statement).__name__.lower()
            return None
        # Follow an elif chain in a loop: long ones would exceed the recursion limit.
        while True:
            if not any(exits(s) for s in statement.body):
                return None
            rest = statement.orelse
            if len(rest) == 1 and isinstance(rest[0], ast.If):
                statement = rest[0]
            else:
                return "branches" if any(exits(s) for s in rest) else None

    # Only propagate a direct exit to siblings in this exact suite.
    # A loop, function, try handler or finally block has its own flow.
    def check(tree):
        todo = [tree]
        while todo:
            for _, field in ast.iter_fields(todo.pop()):
                if isinstance(field, ast.AST):
                    field = [field]
                elif not isinstance(field, list):
                    continue
                for i, item in enumerate(field):
                    if not isinstance(item, ast.AST) or isinstance(item, ast.expr):
                        continue
                    todo.append(item)
                    reason = exits(item) if i + 1 < len(field) else None
                    if reason:
                        # Only flag the first statement in each unreachable block.
                        mark(field[i + 1], reason)
                        break

    def mark(item, reason):
        # Python AST offsets are UTF-8 bytes, the editor uses characters.
        prefix = lines[item.lineno - 1].encode("utf-8")[:item.col_offset]
        warnings.append(dict(line=item.lineno, column=len(prefix.decode("utf-8")) + 1, reason=reason))

    check(ast.parse(source, "<editor>"))
    return sorted(warnings, key=lambda w: (w["line"], w["column"]))


def main():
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


# Windows gives the main thread a small stack, which deeply nested code (such
# as a very long elif chain) can overflow in Python's compiler.
threading.stack_size(64 * 1024 * 1024)
worker = threading.Thread(target=main)
worker.start()
worker.join()
