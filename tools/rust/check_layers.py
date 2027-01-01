#!/usr/bin/env python3
"""Fails when a crate stands outside the layers of docs/ARCHITECTURE.md, section 8, or depends on a higher one.

    python tools/rust/check_layers.py            exit 1 on a fault, one line per fault

The table of that section is the one list of the crates: a new crate is a name in its row. What is held:

- every crate of the workspace is named in the table once, and every name of it is a crate;
- a crate depends on its own layer and the lower ones only (tests may reach anywhere: `dev-dependencies`);
- a crate below the presentation names neither egui nor the window's graphics.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
PROGRAMS = 5                                   # above every layer
PRESENTATION = 4
DRAWING = re.compile(r'^(egui.*|eframe|winit|wgpu)$')
COMPUTES = {'gz-lc-gpu'}                       # a graphics runtime that draws nothing


def layers():
    section = (ROOT / 'docs/ARCHITECTURE.md').read_text(encoding='utf-8').split('## 8. The workspace')[1].split('\n## 9.')[0]
    found, twice = {}, []
    for name, crates in re.findall(r'^\| (\d|Programs) ?[^|]*\| (.*) \|\s*$', section, re.M):
        level = PROGRAMS if name == 'Programs' else int(name)
        while (bare := re.sub(r'\([^()]*\)', '', crates)) != crates:     # what a crate is, in brackets, may name others
            crates = bare
        for crate in re.findall(r'`([a-z][a-z0-9-]*)`', crates):
            if crate in found:
                twice.append(crate)
            found[crate] = level
    return found, twice


def dependencies(manifest):
    """What the crate itself is built of: the names in [dependencies] and [target.*.dependencies]."""
    table, names = '', set()
    for line in manifest.read_text(encoding='utf-8').splitlines():
        if head := re.match(r'^\[(.+)\]', line):
            table = head[1]
            if own := re.match(r'^(?:target\..+\.)?dependencies\.([\w-]+)$', table):
                names.add(own[1])
        elif re.match(r'^(target\..+\.)?dependencies$', table) and (key := re.match(r'^([\w-]+)', line)):
            names.add(key[1])
    return names


def main():
    known, twice = layers()
    faults = [f'{crate}: named twice in the table of the layers' for crate in twice]
    crates = {path.parent.name: dependencies(path) for path in sorted((ROOT / 'crates').glob('*/Cargo.toml'))}
    faults += [f'{crate}: stands in no layer of docs/ARCHITECTURE.md, section 8' for crate in crates if crate not in known]
    faults += [f'{crate}: the table of the layers names it, and there is no such crate' for crate in known if crate not in crates]
    for crate, needs in crates.items():
        level = known.get(crate, PROGRAMS)
        faults += [f'{crate} (layer {level}) depends on {need} (layer {known[need]})' for need in sorted(needs)
                   if known.get(need, 0) > level]
        if level < PRESENTATION and crate not in COMPUTES:
            faults += [f'{crate} (layer {level}) depends on {need}: only the presentation draws' for need in sorted(needs) if DRAWING.match(need)]
    for fault in faults:
        print(fault)
    print(f'layers: {len(crates)} crates, {len(faults)} faults')
    return 1 if faults else 0


if __name__ == '__main__':
    sys.exit(main())
