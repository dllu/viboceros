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


# These commands should also offer modes after skipping the source picker.
SOURCES = {
    **dict.fromkeys(("ExtrudeCrv", "ExtrudeCrvToPoint", "Revolve", "Mirror",
                     "Move", "Orient", "Orient3Pt", "Align", "Rotate", "Scale",
                     "Shear", "Copy", "Offset", "Project"), "Line 1,0,0 3,0,0"),
    **dict.fromkeys(("ExtrudeSrf", "ExtrudeSrfToPoint", "OffsetSrf"), "Plane 0,0,0 3,2,0"),
}


def start(model, name, source):
    model.new()
    if source:
        obj, = model.run(source).added
        return model.run(name, select=[obj])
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


def check(model, name, source=None):
    # A bare command may need preselection or required arguments.
    initial = start(model, name, source)
    if not initial.pending:
        if source:
            raise AssertionError("Expected a prompt after preselection")
        return None
    if not initial.prompt or initial.prompt.startswith("Type a command"):
        raise AssertionError("Missing prompt")
    keys = actions(model)
    if source and not keys:
        raise AssertionError("Missing mode shortcuts after preselection")
    for _ in range(4):
        if not model.run(ESCAPE, check=False).pending:
            break
    else:
        raise AssertionError("Escape did not return to idle")
    for key, label in keys.items():
        outcomes = []
        for action in (WidgetAction(label), key):
            start(model, name, source)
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
            selected = []
            for name in names:
                try:
                    counts.append(check(model, name))
                    if name in SOURCES:
                        selected.append(check(model, name, SOURCES[name]))
                except Exception as error:
                    raise RuntimeError(f"{name} failed the UI check") from error
            return counts, selected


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
        results = [task.result() for task in tasks]
    prompts = [n for counts, _ in results for n in counts if n is not None]
    selected = [n for _, counts in results for n in counts]
    print(f"Checked {len(names)} names, {len(prompts)} prompts and {sum(prompts)} shortcuts "
          f"across {sum(bool(n) for n in prompts)} initial prompts.")
    if selected:
        print(f"Checked {sum(selected)} shortcuts across {len(selected)} preselected commands.")


if __name__ == "__main__":
    main()
