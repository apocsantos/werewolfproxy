#!/usr/bin/env python3
"""Stage72 path-MTU cells over IPv6 (docs/STAGE72_IPV6_IMPAIRED_SURVEY.md, S72-D3a).

    python3 -B tests/integration/stage72_mtu.py [--cells M-1280,M-BH] [--keep-temp]
        [--bins DIR]

These cells are informational. They have no certified verdict and are
reported as outcomes, never as PASS or FAIL. Each cell runs S1 (encrypted
TCP), S2 (QUIC) and, since Stage73 M1, a plain-TCP leg (S73-D5), three
runs each, with the P0 workload: a 32 MiB echo within the 120 s bound,
and no netem. The plain-TCP Fang dials B's echo directly, so that echo
listens on B's IPv6 address.

`--bins DIR` runs prebuilt `werewolfd` and `werewolfctl` from DIR instead
of building the tree (the Stage73 M2 A/B); their hashes are recorded.

The Stage32 network is used on IPv6 (`chaos.set_family(6)`), with A's link
narrowed to 1280 bytes, the IPv6 minimum, on both ends (`va`, `ra`). A's
default route advertises an MSS of 1440, as a host does when the narrow
link is further along its path, so B learns the 1280 limit only from the
path:

- M-1280: the router sends ICMPv6 Packet Too Big (PTB) to B as usual.
- M-BH: the router's own PTB messages are dropped (nftables, output hook).
  This is a path-MTU black hole.

The nftables counters in the router record how many PTB messages it sent
(M-1280) or dropped (M-BH), so a cell that never met the limit is visible.
Results go to target/stage72/results/<stamp>-mtu/.
"""
import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import chaos  # noqa: E402
from chaos import Sandbox, judge_leaks, log, pair, payload, write_json, SETTLE_S  # noqa: E402

RESULTS = chaos.ROOT / 'target/stage72/results'
NFT = '/usr/sbin/nft'
CELLS = {'M-1280': 'accept', 'M-BH': 'drop'}
LINK_MTU = 1280
ADVMSS = 1440
BOUND_S = 120
LEGS = (('S1', 'encrypted tcp', 'tcp'), ('S2', 'quic', 'quic'),
        ('PLAIN', 'plain tcp', 'tcp-plain'))


def narrow(box, verdict):
    """A's link at 1280 on both ends, MSS 1440 advertised, PTB counted in r."""
    for ns, dev in (('a', 'va'), ('r', 'ra')):
        box.in_net(ns, 'ip', 'link', 'set', 'dev', dev, 'mtu', str(LINK_MTU))
    box.in_net('a', 'ip', '-6', 'route', 'change', 'default', 'via',
               f'{chaos.NODES6["a"]}::1', 'advmss', str(ADVMSS))
    nft = lambda *a: box.in_net('r', NFT, *a)
    nft('add', 'table', 'inet', 's72')
    nft('add', 'counter', 'inet', 's72', 'ptb')
    nft('add', 'chain', 'inet', 's72', 'out', '{ type filter hook output priority 0; }')
    nft('add', 'rule', 'inet', 's72', 'out', 'icmpv6', 'type', 'packet-too-big',
        'counter', 'name', 'ptb', verdict)
    return {'mtu': {dev: box.in_net(ns, 'ip', '-o', 'link', 'show', 'dev', dev).stdout.strip()
                    for ns, dev in (('a', 'va'), ('r', 'ra'))},
            'route': box.in_net('a', 'ip', '-6', 'route', 'show', 'default').stdout.strip()}


ECHO6 = '''
import socket, sys
sys.path.insert(0, sys.argv[1])
import chaos_echo
chaos_echo.Server.address_family = socket.AF_INET6
sys.argv = ['chaos_echo.py', *sys.argv[2:]]
chaos_echo.main()
'''


def direct_echo(box):
    """`chaos_echo.py` on B's IPv6 link address, for the plain-TCP leg: a
    plain-TCP Fang dials its target directly, across the narrow link."""
    directory = box.work / 'echo-direct-b'
    directory.mkdir()
    handle = (box.work / 'echo-direct-b.log').open('ab')
    box.handles.append(handle)
    subprocess.Popen(['nsenter', '--net=/run/netns/b', sys.executable, '-I', '-B', '-c', ECHO6,
                      str(chaos.HERE), str(directory), chaos.host('b')],
                     stdout=handle, stderr=subprocess.STDOUT)
    deadline = time.monotonic() + 15
    while not (directory / 'ready.json').exists():
        chaos.require(time.monotonic() < deadline, 'direct echo not ready')
        time.sleep(.1)
    return json.loads((directory / 'ready.json').read_text())['echo']


def ptb(box):
    out = box.in_net('r', NFT, '-j', 'list', 'counter', 'inet', 's72', 'ptb').stdout
    for item in json.loads(out)['nftables']:
        if 'counter' in item:
            return item['counter']['packets']
    return None


def cell(box, name):
    box.build_network(('a', 'b'))
    record = {'cell': name, 'ptb_verdict': CELLS[name], 'network': narrow(box, CELLS[name])}
    echo = box.echo('b')
    direct = direct_echo(box)
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    remotes = {'tcp': f'127.0.0.1:{echo}', 'quic': f'127.0.0.1:{echo}',
               'tcp-plain': chaos.address('b', direct)}
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    record['baselines'], record['runs'] = baselines, []
    size = payload('P0', 'direct')
    for surface, label, mode in LEGS:
        for n in (1, 2, 3):
            before = ptb(box)
            fang = box.fang('a', 'wolf-b', '127.0.0.1:17001', remotes[mode], mode)
            transfer = box.client('a', '127.0.0.1:17001', size, f'{name}-{surface}-{n}', BOUND_S)
            box.close_fangs('a')
            time.sleep(SETTLE_S)
            run = {'surface': surface, 'leg': label, 'run': n, 'fang': fang,
                   'transfer': transfer, 'ptb': ptb(box) - before,
                   'after_settle': judge_leaks(box, baselines, [])}
            record['runs'].append(run)
            log(f'  {name} {surface} run {n}: complete={transfer.get("complete")} '
                f'match={transfer.get("match")} {transfer.get("elapsed_s")} s '
                f'error={transfer.get("error")} ptb={run["ptb"]}')
    return record


def inside(work, cert, name):
    chaos.set_family(6)
    box = Sandbox(pathlib.Path(work), pathlib.Path(cert), None)
    out = {'cell': name}
    try:
        out['sandbox'] = box.build_root()
        out.update(cell(box, name))
        out['status'] = 'COMPLETE'
    except Exception as error:  # every outcome is a record
        out['status'], out['reason'] = 'HARNESS', f'{type(error).__name__}: {error}'
    write_json(pathlib.Path(work) / 'cell.json', out)
    for daemon in list(box.daemons):
        box.daemons[daemon].terminate()
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(*sys.argv[2:5])
    parser = argparse.ArgumentParser()
    parser.add_argument('--cells', default=','.join(CELLS))
    parser.add_argument('--keep-temp', action='store_true')
    parser.add_argument('--bins', type=pathlib.Path)
    args = parser.parse_args()
    names = args.cells.split(',')
    for name in names:
        if name not in CELLS:
            parser.error(f'unknown cell {name}')
    chaos.set_family(6)
    if args.bins:
        cert = args.bins.resolve()
        provenance = {'build': 'prebuilt', 'bins': str(cert),
                      'werewolfd_sha256': chaos.digest(cert / 'werewolfd'),
                      'werewolfctl_sha256': chaos.digest(cert / 'werewolfctl')}
    else:
        cert, provenance = chaos.build(chaos.CERT_TARGET, [])
    stamp = time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())
    results = RESULTS / f'{stamp}-mtu'
    results.mkdir(parents=True)
    write_json(results / 'provenance-certification.json', provenance)
    write_json(results / 'host.json', {**chaos.host_facts(), 'family': 6})
    for name in names:
        work = pathlib.Path(tempfile.mkdtemp(prefix='wwp-s72-'))
        os.chmod(work, 0o755)
        log(f'--- {name}')
        subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable,
                        '-B', __file__, '--inside', str(work), str(cert), name])
        cell_file = work / 'cell.json'
        data = (json.loads(cell_file.read_text()) if cell_file.exists()
                else {'cell': name, 'status': 'HARNESS', 'reason': 'sandbox produced no result'})
        write_json(results / f'{name}.json', data)
        if data['status'] != 'COMPLETE' or args.keep_temp:
            shutil.copytree(work, results / f'{name}-work', symlinks=True,
                            ignore=shutil.ignore_patterns('root'))
        shutil.rmtree(work, ignore_errors=True)
    print(json.dumps({'results': str(results)}))
    return 0


if __name__ == '__main__':
    sys.exit(main())
