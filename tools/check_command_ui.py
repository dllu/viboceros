"""Audit the catalog with real prompt buttons and keyboard events.

Run from the checkout with python3 -m tools.check_command_ui [Line Circle ...].
"""

import argparse
import os
import re
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

from viboceros import ENTER, ESCAPE, Key, Pick, Session, WidgetAction

from .command_ui_cases import (
    ARGUMENTS, PICK_THEN_APPLY, PICK_THEN_CONTINUE, REQUIRED, SOURCES, STAGES, with_arguments,
)


def start(model, name, source, steps):
    model.new()
    if source:
        obj, = model.run(source).added
        return model.run(name, *steps, select=[obj])
    if name == "ExplodeBlock":
        line, = model.run("Line 0,0,0 4,0,0").added
        model.run("Block 0,0,0 Part", select=[line])
        model.select()
    return model.run(name, *steps, check=False)


def buttons(model):
    return [w for w in model.widgets() if w.role == "Button" and w.rectangle
            and w.label and w.enabled]


def actions(model):
    original = buttons(model)
    row = next((w.rectangle[1] for w in original if w.label == "Esc"), None)
    labels = [w.label for w in original if w.rectangle[1] == row]
    if "Enter" not in labels:
        raise AssertionError("Missing Enter or Esc in the prompt row")
    keys = {}
    overflow = []
    if "More" in labels:
        model.run(WidgetAction("More"))
        ids = {w.id for w in original}
        overflow = [w.label for w in buttons(model) if w.id not in ids]
        if not overflow:
            raise AssertionError("Empty More menu")
    for label in labels + overflow:
        if label in ("More", "Esc", "Enter"):
            continue
        match = re.search(r" (Alt\+)?([A-Z0-9])$", label)
        if not match:
            raise AssertionError(f"Missing shortcut on {label!r}")
        key = Key(match[2], alt=bool(match[1]))
        if key in keys:
            raise AssertionError(f"Shortcut conflict between {keys[key]} and {label}")
        keys[key] = label
    return keys, overflow


def outcome(result):
    # Object IDs change when replaying the same construction in a new document.
    return (result.pending, result.prompt, len(result.selected), len(result.added),
            len(result.modified), len(result.deleted))


def check_picker(model, name):
    model.new()
    setup = PICK_THEN_CONTINUE.get(name) or PICK_THEN_APPLY[name]
    model.run(*setup, "SelNone")
    ids = [obj.id for obj in model.objects()]
    initial = model.run(name)
    if not initial.pending or not ids:
        raise AssertionError(f"Missing source picker for {name}")
    picks = model.run(*(Pick(obj) for obj in ids))
    if set(picks.selected) != set(ids):
        raise AssertionError(f"Accepted {len(picks.selected)} of {len(ids)} source picks")
    result = model.run(ENTER)
    if name in PICK_THEN_CONTINUE:
        if not result.pending or result.prompt == initial.prompt:
            raise AssertionError(f"Source picks did not advance to the next step {result}")
        model.new()
        model.run(*setup, "SelAll")
        preselected = model.run(name)
        if not preselected.pending or preselected.prompt != result.prompt:
            raise AssertionError("Different next prompts after picking and preselection")
    elif result.pending:
        raise AssertionError(f"Command did not finish after picking {result}")


def check(model, name, counts, *, source=None, path="", expected=""):
    steps = path.split()
    initial = start(model, name, source, steps)
    if initial.errors:
        if source or steps or name not in ARGUMENTS or initial.pending:
            raise AssertionError(initial.errors)
        result = with_arguments(model, name)
        if result.pending or (name.startswith("Sel") and not result.selected):
            raise AssertionError(result)
        counts["arguments"] += 1
        return
    if not initial.pending:
        if source or steps or expected:
            raise AssertionError("Expected a prompt")
        counts["immediate"] += 1
        return
    if not initial.prompt or initial.prompt.startswith("Type a command"):
        raise AssertionError("Missing prompt")
    keys, overflow = actions(model)
    if (source or steps) and not keys:
        raise AssertionError("Missing mode shortcuts")
    missing = set(expected.split()) - {s.split()[0].partition("=")[0] for s in keys.values()}
    if missing:
        raise AssertionError(f"Missing {missing} in {list(keys.values())}")
    for _ in range(5):
        if not model.run(ESCAPE).pending:
            break
    else:
        raise AssertionError("Escape did not return to idle")
    for key, label in keys.items():
        clicks = [WidgetAction(label)]
        if label in overflow:
            clicks.insert(0, WidgetAction("More"))
        start(model, name, source, steps)
        click = model.run(*clicks)
        start(model, name, source, steps)
        shortcut = model.run(key)
        if outcome(click) != outcome(shortcut):
            raise AssertionError(f"{label} and its shortcut differ {click} {shortcut}")
        # A full typed option should release the editor for the next pick or key.
        # A boolean button can display its current value and send its opposite.
        token = label.split()[0]
        start(model, name, source, steps)
        typed = model.run(token)
        if not token.endswith(("=Yes", "=No")) and outcome(typed) != outcome(click):
            raise AssertionError(f"{label} and typed input differ {click} {typed}")
        if typed.pending and any(w.role == "TextInput" and w.value == token
                                 for w in model.widgets()):
            raise AssertionError(f"{token} remained in a text field after submission")
    category = "nested" if path else "selected" if source else "initial"
    counts[category] += 1
    counts[category + "_keys"] += len(keys)
    counts["overflow"] += len(overflow)


def audit(binary, names):
    counts = Counter()
    errors = []
    with TemporaryDirectory() as folder:
        os.chdir(folder)
        os.environ.update(XDG_CONFIG_HOME=folder, XDG_STATE_HOME=folder)
        with Session(executable=binary) as model:
            for name in names:
                if name in PICK_THEN_CONTINUE or name in PICK_THEN_APPLY:
                    try:
                        check_picker(model, name)
                        counts["pickers"] += 1
                    except Exception as error:
                        errors.append(f"{name} source picker {error}")
                cases = [dict(expected=REQUIRED.get(name, ""))]
                if name in SOURCES:
                    cases.append(dict(source=SOURCES[name]))
                for path, expected in STAGES.get(name, []):
                    cases.append(dict(source=SOURCES.get(name), path=path, expected=expected))
                for case in cases:
                    try:
                        check(model, name, counts, **case)
                    except Exception as error:
                        errors.append(f"{name} {case} {error}")
    return counts, errors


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
    counts = Counter()
    errors = []
    with ProcessPoolExecutor(workers) as pool:
        tasks = [pool.submit(audit, binary, names[i::workers]) for i in range(workers)]
        for task in tasks:
            result, failures = task.result()
            counts.update(result)
            errors.extend(failures)
    print(f"Checked {len(names)} names. {counts['initial']} interactive starts, "
          f"{counts['immediate']} immediate commands, {counts['arguments']} with arguments.")
    for kind in ("initial", "selected", "nested"):
        print(f"{counts[kind + '_keys']} shortcuts across {counts[kind]} {kind} prompts.")
    print(f"{counts['overflow']} shortcuts reached through More. "
          f"{counts['pickers']} source pickers checked with geometry.")
    if errors:
        raise SystemExit("\n".join(errors))


if __name__ == "__main__":
    main()
