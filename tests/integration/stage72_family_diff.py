#!/usr/bin/env python3
"""Stage72 M1: prove the IPv4 harness commands are unchanged (S72-D1a).

    python3 -B tests/integration/stage72_family_diff.py [--base REV]

This script loads `chaos.py` twice: once from REV (default `main`) and once
from the working tree. For each copy it records every command the Sandbox
would run, without running any of them:

- `build_network` for A, B and Y;
- `impair` for every profile, node and seed base, with `udp_only` on and off;
- `start` for every node, on the default port and on another port;
- `pack_add` for every pair.

It also records `address()` for every node and port in the new copy against
the old f-string. The two recordings must be identical when the family is 4.
It prints the result and exits 0 only when they are. With the family set to
6, it prints the IPv6 commands for review.
"""
import argparse
import importlib.util
import json
import pathlib
import subprocess
import sys
import tempfile
import types

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True


class Done:
    def __init__(self, argv):
        self.returncode, self.stderr = 0, ''
        self.stdout = 'qdisc netem 1: root' if 'show' in argv else ''


def record(path, family, work):
    spec = importlib.util.spec_from_file_location(f'chaos_{abs(hash(str(path)))}', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if hasattr(module, 'set_family'):
        module.set_family(family)
    calls = []

    def sh(*argv, check=True, capture=True, env=None):
        calls.append(['sh', *map(str, argv)])
        return Done(argv)

    class Popen:
        def __init__(self, argv, **kwargs):
            calls.append(['popen', *map(str, argv)])
            self.pid, self.returncode = 0, None

        def poll(self):
            return None

    module.sh = sh
    module.subprocess = types.SimpleNamespace(Popen=Popen, STDOUT=subprocess.STDOUT,
                                              run=subprocess.run)
    box = module.Sandbox(work, work / 'bins', None)
    box.ctl = lambda name, cmd, args=None, timeout=10: (
        calls.append(['ctl', name, cmd, json.dumps(args, sort_keys=True)]) or {})
    (box.root / 'work').mkdir(parents=True, exist_ok=True)
    box.build_network(('a', 'b', 'y'))
    for profile in module.PROFILES:
        for node in ('a', 'b', 'y'):
            for udp_only in (False, True):
                box.impair(node, profile, 3010, udp_only=udp_only)
    for node in ('a', 'b', 'y'):
        for port in (module.PORT, 8444):
            name = f'{node}{port}'
            box.start(name, node, port=port)
            box.handles[-1].close()
    ident = {'fingerprint': 'F', 'public_key_b64': 'K'}
    for node in ('a', 'b', 'y'):
        for peer in ('a', 'b', 'y'):
            if peer != node:
                box.pack_add(node, f'wolf-{peer}', ident, peer)
    return module, calls


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--base', default='main')
    parser.add_argument('--family', type=int, choices=[4, 6], default=4)
    args = parser.parse_args()
    out = ROOT / 'target/stage72/family-diff'
    out.mkdir(parents=True, exist_ok=True)
    base = out / 'chaos_base.py'
    base.write_text(subprocess.check_output(
        ['git', 'show', f'{args.base}:tests/integration/chaos.py'], cwd=ROOT, text=True))
    with tempfile.TemporaryDirectory(dir=out) as a, tempfile.TemporaryDirectory(dir=out) as b:
        _, old = record(base, 4, pathlib.Path(a))
        new_module, new = record(HERE / 'chaos.py', args.family, pathlib.Path(b))
    old = [[c.replace(a, 'WORK') for c in call] for call in old]
    new = [[c.replace(b, 'WORK') for c in call] for call in new]
    (out / 'base.json').write_text(json.dumps(old, indent=0))
    (out / f'family{args.family}.json').write_text(json.dumps(new, indent=0))
    if args.family == 6:
        print(json.dumps({'commands': len(new), 'written': str(out / 'family6.json')}))
        return 0
    helper = [(n, p, new_module.address(n, p), f'{new_module.NODES[n]}.2:{p}')
              for n in ('a', 'b', 'y') for p in (new_module.PORT, 8444, '')]
    helper_diff = [h for h in helper if h[2] != h[3]]
    identical = old == new and not helper_diff
    first = next((i for i, (x, y) in enumerate(zip(old, new)) if x != y), None)
    print(json.dumps({'base': args.base, 'commands_base': len(old), 'commands_new': len(new),
                      'identical': identical, 'first_difference': first,
                      'address_helper_differences': helper_diff}, indent=1))
    return 0 if identical else 1


if __name__ == '__main__':
    sys.exit(main())
