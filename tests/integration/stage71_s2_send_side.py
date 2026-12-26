#!/usr/bin/env python3
"""Stage71 diagnosis of the Stage69 finding 2 (S2-P3 QUIC silent stall).

    python3 -B tests/integration/stage71_s2_send_side.py --rounds N
        --build main=DIR --build rc3=DIR [--keep-temp]

Diagnostic only: it gives no verdict and certifies nothing. Each round runs
the S2-P3 workload exactly as Stage70 did (the same seeds, 32 MiB QUIC Fang,
120 s bound, P3 netem on both ends of A's link, 35 s settle), on the builds
named by --build in turn, and adds what Stage70 could not see:

- nftables counters in A and B on the QUIC datagrams each daemon hands to
  the kernel (output hook, before any qdisc) and receives (input hook);
- `tc -s` on A's `va` and the router's `ra` (the two netem qdiscs): sent
  and dropped;
- a header-only capture on B's link (`vb`, no netem) as well as A's (`va`);
- `ss -uanmiH` (UDP sockets with memory and drops) and `ss -tniH` on A and
  B;
all sampled every 0.5 s.

Classes (as Stage70): COMPLETE; EARLY_END; CRAWL; SILENT_STALL. Also, fixed
before any run: a run has a LONG_SILENCE when the time from its last echo
(or its start, with no echo) to its end is at least 30 s, whatever its
class.

Results go to target/stage71/results/<stamp>-s2/.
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
from chaos import Sandbox, pair, payload, judge_leaks, SETTLE_S  # noqa: E402
from run import ROOT, write_json  # noqa: E402
from stage70_p3_diag import classify_s2, packets  # noqa: E402

RESULTS = ROOT / 'target/stage71/results'
PROFILE = 'P3'
SEEDS = (3010, 3020, 3030)
LONG_SILENCE_S = 30
NFT = '/usr/sbin/nft'
TC = '/usr/sbin/tc'
# QUIC datagrams between A's Fang and B's listener (B listens on 8443).
COUNTERS = {
    'a': {'out': 'udp dport 8443', 'in': 'udp sport 8443'},
    'b': {'out': 'udp sport 8443', 'in': 'udp dport 8443'},
}


def install_counters(box):
    for node, rules in COUNTERS.items():
        nft = lambda *a: box.in_net(node, NFT, *a)
        nft('add', 'table', 'inet', 's71')
        for hook, match in rules.items():
            nft('add', 'counter', 'inet', 's71', hook)
            nft('add', 'chain', 'inet', 's71', hook,
                f'{{ type filter hook {"output" if hook == "out" else "input"} priority 0; }}')
            nft('add', 'rule', 'inet', 's71', hook, *match.split(), 'counter', 'name', hook)


def read_counters(box, node):
    out = box.in_net(node, NFT, '-j', 'list', 'counters', 'table', 'inet', 's71',
                     check=False).stdout
    result = {}
    try:
        for item in json.loads(out)['nftables']:
            if 'counter' in item:
                c = item['counter']
                result[c['name']] = [c['packets'], c['bytes']]
    except (ValueError, KeyError):
        result['error'] = out[-200:]
    return result


def read_netem(box, ns, dev):
    out = box.in_net(ns, TC, '-s', '-j', 'qdisc', 'show', 'dev', dev, check=False).stdout
    try:
        for q in json.loads(out):
            if q.get('kind') == 'netem':
                return {'sent': q['packets'], 'dropped': q['drops'], 'backlog': q['qlen']}
    except ValueError:
        pass
    return None


class Sampler:
    """Captures on `va` and `vb`, and the counters and sockets every 0.5 s."""

    def __init__(self, box, work, n):
        self.box, self.samples, self.stop = box, [], threading.Event()
        self.pcaps = {'a': work / f'run{n}-a.pcap', 'b': work / f'run{n}-b.pcap'}
        self.dumps = [subprocess.Popen(
            ['nsenter', f'--net=/run/netns/{node}', 'tcpdump', '-Z', 'root', '-i', f'v{node}',
             '-s', '128', '-U', '-w', str(path), 'udp', 'port', '8443'],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            for node, path in self.pcaps.items()]
        self.thread = threading.Thread(target=self.watch)
        self.thread.start()
        time.sleep(.5)

    def watch(self):
        while not self.stop.is_set():
            row = {'t': round(time.time(), 3)}
            for node in ('a', 'b'):
                row[f'{node}_nft'] = read_counters(self.box, node)
                row[f'{node}_udp'] = self.box.in_net(node, 'ss', '-uanmiH', check=False).stdout
                row[f'{node}_tcp'] = self.box.in_net(node, 'ss', '-tniH', check=False).stdout
            row['va'] = read_netem(self.box, 'a', 'va')
            row['ra'] = read_netem(self.box, 'r', 'ra')
            self.samples.append(row)
            self.stop.wait(.5)

    def end(self):
        self.stop.set()
        self.thread.join()
        time.sleep(1)  # let the last packets reach the files
        for dump in self.dumps:
            dump.terminate()
            dump.wait(timeout=10)
        return self.samples


def silence_window(transfer, started):
    """[start, end] wall-clock of the time from the last echo to the end."""
    last = transfer.get('last_echo_s') or 0
    return started + last, started + (transfer.get('elapsed_s') or 0)


def deltas(samples, start, end):
    """Counter increases between the samples nearest to start + 1 s and end."""
    inside = [s for s in samples if start + 1 <= s['t'] <= end]
    if len(inside) < 2:
        return None
    first, last = inside[0], inside[-1]

    def d(get):
        try:
            return get(last) - get(first)
        except (KeyError, TypeError):
            return None
    return {
        'from_s': round(first['t'] - start, 1), 'to_s': round(last['t'] - start, 1),
        'a_out': d(lambda s: s['a_nft']['out'][0]), 'a_in': d(lambda s: s['a_nft']['in'][0]),
        'b_out': d(lambda s: s['b_nft']['out'][0]), 'b_in': d(lambda s: s['b_nft']['in'][0]),
        'va_sent': d(lambda s: s['va']['sent']), 'va_dropped': d(lambda s: s['va']['dropped']),
        'ra_sent': d(lambda s: s['ra']['sent']), 'ra_dropped': d(lambda s: s['ra']['dropped']),
    }


def s2_round(box, build, work):
    box.build_network(('a', 'b'))
    install_counters(box)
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
        sampler = Sampler(box, work, n)
        started = time.time()
        transfer = box.client('a', '127.0.0.1:17001', size, f'S2-{PROFILE}-{n}-quic', bound)
        ended = time.time()
        samples = sampler.end()
        box.close_fangs('a')
        start, end = silence_window(transfer, started)
        run.update({'fang': fang, 'transfer': transfer, 'wall_start': started,
                    'wall_end': ended, 'class': classify_s2(transfer, bound),
                    'silence_s': round(end - start, 1),
                    'long_silence': end - start >= LONG_SILENCE_S,
                    'silence_deltas': deltas(samples, start, end),
                    'packets_per_second_a': packets(sampler.pcaps['a']),
                    'packets_per_second_b': packets(sampler.pcaps['b'])})
        if run['long_silence'] or run['class'] in ('SILENT_STALL', 'CRAWL'):
            run['samples'] = samples
        else:
            run['samples'] = [{k: v for k, v in s.items() if not k.endswith(('_udp', '_tcp'))}
                              for s in samples]
            for path in sampler.pcaps.values():
                path.unlink(missing_ok=True)
        box.clear('a')
        time.sleep(SETTLE_S)
        run['after_settle'] = judge_leaks(box, baselines, [])
        runs.append(run)
        chaos.log(f'  {build} seed {seed}: {run["class"]} {transfer.get("elapsed_s")} s '
                  f'last echo {transfer.get("last_echo_s")} silence {run["silence_s"]} '
                  f'deltas {run["silence_deltas"]}')
    return runs


def inside(work, cert, build):
    box = Sandbox(pathlib.Path(work), pathlib.Path(cert), None)
    out = {'surface': 's2', 'build': build}
    try:
        out['sandbox'] = box.build_root()
        out['runs'] = s2_round(box, build, pathlib.Path(work))
    except Exception as error:  # every outcome is a record
        out['error'] = f'{type(error).__name__}: {error}'
    write_json(pathlib.Path(work) / 'round.json', out)
    for name in list(box.daemons):
        box.daemons[name].terminate()
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(*sys.argv[2:5])
    parser = argparse.ArgumentParser()
    parser.add_argument('--rounds', type=int, required=True)
    parser.add_argument('--build', action='append', required=True,
                        help='NAME=DIR holding werewolfd and werewolfctl')
    parser.add_argument('--keep-temp', action='store_true')
    args = parser.parse_args()
    builds = [b.split('=', 1) for b in args.build]
    stamp = time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())
    results = RESULTS / f'{stamp}-s2'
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
        work = pathlib.Path(tempfile.mkdtemp(prefix='wwp-s71-'))
        os.chmod(work, 0o755)
        chaos.log(f'--- round {r + 1} {name}')
        subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable,
                        '-B', __file__, '--inside', str(work),
                        str(pathlib.Path(directory).resolve()), name])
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
