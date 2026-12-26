#!/usr/bin/env python3
"""Stage70 diagnosis of the Stage69 P3 findings 2 (S2-P3) and 4 (S4-P3).

    python3 -B tests/integration/stage70_p3_diag.py s2|s4 --rounds N
        --build main=DIR --build rc3=DIR [--keep-temp]

Diagnostic only: it gives no verdict and certifies nothing. Each round runs
one Stage32 cell's workload (S2-P3 or S4-P3, the same seeds, payload, Fang
setup, bounds and 35 s settle as `chaos.py`) in its own sandbox, on the
builds named by --build in turn (round 1 the first, round 2 the second, and
so on), and adds what the cell does not record:

- a packet capture (headers only) of A's link for the whole run;
- `ss -tniH` on A and B every 0.5 s while a transfer or session runs;
- for S4, every session's outcome and wall-clock start and end.

Classes, fixed before any run (Stage70 record):
- S2 run: COMPLETE; EARLY_END (ended with an error before the bound);
  CRAWL (at the bound, last echo in the final 30 s); SILENT_STALL (at the
  bound, no echo in the final 30 s or none at all).
- S4 session: OVER (did not end within the 20 s open bound); LONG (ended
  after more than 15 s); otherwise ordinary.

Results go to target/stage70/results/<stamp>-<surface>/.
"""
import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import chaos  # noqa: E402
from chaos import Sandbox, pair, payload, judge_leaks, OPEN_BOUND_S, SETTLE_S  # noqa: E402
from run import ROOT, write_json  # noqa: E402

RESULTS = ROOT / 'target/stage70/results'
PROFILE = 'P3'
SEEDS = (3010, 3020, 3030)
SILENT_S = 30


def classify_s2(transfer, bound):
    if transfer.get('complete'):
        return 'COMPLETE'
    if transfer.get('error') != 'outer bound exceeded':
        return 'EARLY_END'
    last = transfer.get('last_echo_s')
    if last is None or last < bound - SILENT_S:
        return 'SILENT_STALL'
    return 'CRAWL'


def classify_s4(session):
    if session.get('error') == 'outer bound exceeded':
        return 'OVER'
    if (session.get('elapsed_s') or 0) > 15:
        return 'LONG'
    return 'ordinary'


class Capture:
    """tcpdump on A's link, and `ss` on A and B every 0.5 s."""

    def __init__(self, box, path, filter_expr):
        self.box, self.samples, self.stop = box, [], threading.Event()
        self.pcap = path
        self.dump = subprocess.Popen(
            ['nsenter', '--net=/run/netns/a', 'tcpdump', '-Z', 'root', '-i', 'va', '-s', '128',
             '-U', '-w', str(path), *filter_expr.split()],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.thread = threading.Thread(target=self.watch)
        self.thread.start()
        time.sleep(.5)

    def watch(self):
        while not self.stop.is_set():
            at = time.time()
            row = {'t': round(at, 3)}
            for node in ('a', 'b'):
                row[node] = self.box.in_net(node, 'ss', '-tniH', check=False).stdout
            self.samples.append(row)
            self.stop.wait(.5)

    def end(self):
        self.stop.set()
        self.thread.join()
        time.sleep(1)  # let the last packets reach the file
        self.dump.terminate()
        self.dump.wait(timeout=10)
        return self.samples


def packets(pcap):
    """Per-second packet and byte counts, each direction, from a capture."""
    out = subprocess.run(['tcpdump', '-Z', 'root', '-r', str(pcap), '-tt', '-n', '-q'], capture_output=True,
                         text=True).stdout
    seconds = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) < 5:
            continue
        try:
            second = int(float(parts[0]))
        except ValueError:
            continue
        direction = 'a_to_b' if parts[2].startswith('10.32.1.2') else 'b_to_a'
        size = int(parts[-1]) if parts[-1].isdigit() else 0
        cell = seconds.setdefault(second, {'a_to_b': [0, 0], 'b_to_a': [0, 0]})
        cell[direction][0] += 1
        cell[direction][1] += size
    return [{'s': s, **seconds[s]} for s in sorted(seconds)]


def tcp_timeline(pcap, start, end):
    """Every packet of encrypted-TCP connections that began in [start, end]."""
    out = subprocess.run(['tcpdump', '-Z', 'root', '-r', str(pcap), '-tt', '-n', '-S', 'tcp'],
                         capture_output=True, text=True).stdout
    flows, rows = set(), []
    for line in out.splitlines():
        parts = line.split()
        if len(parts) < 5:
            continue
        t = float(parts[0])
        src, dst = parts[2], parts[4].rstrip(':')
        flow = src if src.startswith('10.32.1.2') else dst
        if '[S]' in line and start - 1 <= t <= end + 1 and src.startswith('10.32.1.2'):
            flows.add(flow)
        if flow in flows:
            rows.append(line)
    return {'flows': sorted(flows), 'packets': rows}


def s2_round(box, build, work):
    box.build_network(('a', 'b'))
    echo = box.echo('b')
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    size, bound = payload(PROFILE, 'direct'), 120
    runs = []
    for n, seed in enumerate(SEEDS, 1):
        run = {'run': n, 'seed': seed, 'build': build,
               'netem': box.impair('a', PROFILE, seed)}
        fang = box.fang('a', 'wolf-b', '127.0.0.1:17001', f'127.0.0.1:{echo}', 'quic')
        pcap = work / f'run{n}.pcap'
        capture = Capture(box, pcap, 'udp port 8443')
        started = time.time()
        transfer = box.client('a', '127.0.0.1:17001', size, f'S2-{PROFILE}-{n}-quic', bound)
        ended = time.time()
        samples = capture.end()
        box.close_fangs('a')
        run.update({'fang': fang, 'transfer': transfer, 'wall_start': started,
                    'wall_end': ended, 'class': classify_s2(transfer, bound),
                    'packets_per_second': packets(pcap)})
        if run['class'] in ('SILENT_STALL', 'CRAWL'):
            run['ss'] = samples
        else:
            pcap.unlink(missing_ok=True)
        box.clear('a')
        time.sleep(SETTLE_S)
        run['after_settle'] = judge_leaks(box, baselines, [])
        runs.append(run)
        chaos.log(f'  {build} seed {seed}: {run["class"]} {transfer.get("elapsed_s")} s '
                  f'last echo {transfer.get("last_echo_s")}')
    return runs


def s4_round(box, build, work):
    box.build_network(('a', 'b'))
    echo = box.echo('b')
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    ports = {'quic': 17001, 'tcp': 17002}
    for mode, port in ports.items():
        box.fang('a', 'wolf-b', f'127.0.0.1:{port}', f'127.0.0.1:{echo}', mode)
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    runs = []
    for n, seed in enumerate(SEEDS, 1):
        run = {'run': n, 'seed': seed, 'build': build,
               'netem': box.impair('a', PROFILE, seed), 'sessions': {}}
        pcap = work / f'run{n}.pcap'
        capture = Capture(box, pcap, 'port 8443')
        for mode, port in ports.items():
            sessions = []
            for i in range(50):
                started = time.time()
                t = box.client('a', f'127.0.0.1:{port}', 1024, f'S4-{PROFILE}-{n}-{mode}-{i}',
                               OPEN_BOUND_S)
                t.update({'i': i, 'wall_start': started, 'wall_end': time.time()})
                t['class'] = classify_s4(t)
                sessions.append(t)
            run['sessions'][mode] = sessions
        samples = capture.end()
        unusual = [s for m in run['sessions'].values() for s in m if s['class'] != 'ordinary']
        for s in run['sessions']['tcp']:
            if s['class'] != 'ordinary':
                s['tcp_timeline'] = tcp_timeline(pcap, s['wall_start'], s['wall_end'])
        if unusual:
            run['ss'] = [r for r in samples if any(
                s['wall_start'] - 1 <= r['t'] <= s['wall_end'] + 1 for s in unusual)]
        else:
            pcap.unlink(missing_ok=True)
        box.clear('a')
        time.sleep(SETTLE_S)
        run['after_settle'] = judge_leaks(box, baselines, [])
        runs.append(run)
        chaos.log(f'  {build} seed {seed}: ' + ', '.join(
            f'{m} ' + ','.join(f'{c}={sum(1 for s in v if s["class"] == c)}'
                               for c in ('OVER', 'LONG'))
            for m, v in run['sessions'].items()))
    return runs


def inside(work, cert, surface, build):
    box = Sandbox(pathlib.Path(work), pathlib.Path(cert), None)
    out = {'surface': surface, 'build': build}
    try:
        out['sandbox'] = box.build_root()
        out['runs'] = (s2_round if surface == 's2' else s4_round)(box, build, pathlib.Path(work))
    except Exception as error:  # every outcome is a record
        out['error'] = f'{type(error).__name__}: {error}'
    write_json(pathlib.Path(work) / 'round.json', out)
    for name in list(box.daemons):
        box.daemons[name].terminate()
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(*sys.argv[2:6])
    parser = argparse.ArgumentParser()
    parser.add_argument('surface', choices=['s2', 's4'])
    parser.add_argument('--rounds', type=int, required=True)
    parser.add_argument('--build', action='append', required=True,
                        help='NAME=DIR holding werewolfd and werewolfctl')
    parser.add_argument('--keep-temp', action='store_true')
    args = parser.parse_args()
    builds = [b.split('=', 1) for b in args.build]
    stamp = time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())
    results = RESULTS / f'{stamp}-{args.surface}'
    results.mkdir(parents=True)
    provenance = {}
    for name, directory in builds:
        provenance[name] = {'dir': directory, **{
            b: subprocess.run(['sha256sum', f'{directory}/{b}'], capture_output=True,
                              text=True).stdout.split()[0] for b in ('werewolfd', 'werewolfctl')}}
    provenance['commit'] = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=ROOT,
                                          capture_output=True, text=True).stdout.strip()
    provenance['dirty'] = subprocess.run(['git', 'status', '--porcelain'], cwd=ROOT,
                                         capture_output=True, text=True).stdout
    write_json(results / 'provenance.json', provenance)
    for r in range(args.rounds):
        name, directory = builds[r % len(builds)]
        work = pathlib.Path(tempfile.mkdtemp(prefix='wwp-s70-'))
        os.chmod(work, 0o755)
        chaos.log(f'--- round {r + 1} {name}')
        subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable,
                        '-B', __file__, '--inside', str(work), str(pathlib.Path(directory)
                                                              .resolve()),
                        args.surface, name])
        round_file = work / 'round.json'
        data = (json.loads(round_file.read_text()) if round_file.exists()
                else {'error': 'sandbox produced no result'})
        data['round'] = r + 1
        write_json(results / f'round{r + 1:02d}-{name}.json', data)
        for pcap in work.glob('run*.pcap'):
            shutil.copy(pcap, results / f'round{r + 1:02d}-{name}-{pcap.name}')
        if args.keep_temp or data.get('error'):
            shutil.copytree(work, results / f'round{r + 1:02d}-{name}-work', symlinks=True,
                            ignore=shutil.ignore_patterns('root'))
        shutil.rmtree(work, ignore_errors=True)
    print(json.dumps({'results': str(results)}))
    return 0


if __name__ == '__main__':
    sys.exit(main())
