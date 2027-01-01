"""Exercise catalog prompts, cancellation and visible mode keys in the headless UI.

Run from the checkout with python3 -m tools.check_command_ui [Line Circle ...].
"""

import argparse
import os
import re
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

from viboceros import ESCAPE, Key, Session, WidgetAction


def start(model, name):
    model.new()
    if name == "ExplodeBlock":
        line, = model.run("Line 0,0,0 4,0,0").added
        model.run("Block 0,0,0 Part", select=[line])
        model.select()
    return model.run(name, check=False)


def actions(model):
    buttons = [w for w in model.widgets() if w.role == "Button" and w.rectangle and w.label]
    row = next((w.rectangle[1] for w in buttons if w.label == "Esc"), None)
    labels = [w.label for w in buttons if w.rectangle[1] == row]
    if "Enter" not in labels:
        raise AssertionError("Missing Enter or Esc in the prompt row")
    keys = {}
    for label in labels:
        match = re.search(r" (Alt\+)?([A-Z0-9])$", label)
        if match:
            key = Key(match[2], alt=bool(match[1]))
            if key in keys:
                raise AssertionError(f"Shortcut conflict between {keys[key]} and {label}")
            keys[key] = label
    return keys


def check(model, name):
    # A bare command may need preselection or required arguments.
    initial = start(model, name)
    if not initial.pending:
        return None
    if not initial.prompt or initial.prompt.startswith("Type a command"):
        raise AssertionError("Missing prompt")
    keys = actions(model)
    for _ in range(4):
        if not model.run(ESCAPE, check=False).pending:
            break
    else:
        raise AssertionError("Escape did not return to idle")
    for key, label in keys.items():
        outcomes = []
        for action in (WidgetAction(label), key):
            start(model, name)
            result = model.run(action)
            outcomes.append((result.pending, result.prompt, len(result.added),
                             len(result.modified), len(result.deleted)))
        if outcomes[0] != outcomes[1]:
            raise AssertionError(f"{label} and its shortcut differ {outcomes}")
    return len(keys)


def audit(binary, names):
    # Isolate the working directory, UI preferences and command history per worker.
    with TemporaryDirectory() as folder:
        os.chdir(folder)
        os.environ.update(XDG_CONFIG_HOME=folder, XDG_STATE_HOME=folder)
        with Session(executable=binary) as model:
            counts = []
            for name in names:
                try:
                    counts.append(check(model, name))
                except Exception as error:
                    raise RuntimeError(f"{name} failed the UI check") from error
            return counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/debug/viboceros"))
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    binary = args.binary.resolve()
    with Session(executable=binary) as model:
        catalog = model.commands()
    names = args.names or catalog
    if missing := set(names) - set(catalog):
        parser.error(f"Unknown commands {sorted(missing)}")
    workers = min(len(names), max(1, args.jobs))
    with ProcessPoolExecutor(workers) as pool:
        tasks = [pool.submit(audit, binary, names[i::workers]) for i in range(workers)]
        prompts = [n for task in tasks for n in task.result() if n is not None]
    print(f"Checked {len(names)} names, {len(prompts)} prompts and {sum(prompts)} shortcuts "
          f"across {sum(bool(n) for n in prompts)} initial prompts.")


if __name__ == "__main__":
    main()
