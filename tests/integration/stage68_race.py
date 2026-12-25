"""Stage68 transport race harness (docs/STAGE68_TRANSPORT_RACE_SURVEY.md).

    python3 -B tests/integration/stage68_race.py [--keep-temp]

M1 (measure, on unchanged code), in a Stage32 sandbox (`unshare -rmnp`):

Part A, the cost to remove. A `quic,tcp` Fang from A to B; three baseline
sessions; then UDP is blackholed on A's link (netem `loss 100%`, UDP only)
and a 1 KiB echo session runs every 2 s for 115 s. Each session's time and
transport are recorded. Stage67 predicts a 5 s session at the start and at
each skip-window end: the window is 30 s, then 60 s, so about 35 s and
100 s in (each probe adds its own 5 s).

Part B, what a lost race leaves on the receiver. From A, connections to B's
receiver complete TLS 1.3 and send no OPEN (`stage68_preopen.py`), over
both transports:
- B1: 20 in a row, each closed as soon as TLS completes;
- B2: one held open, sending nothing, to see when B closes it;
- B3: 16 held at once (the per-peer handshake limit), while an ordinary
  session runs over a QUIC and a TCP Fang.
For each, B's descriptors, threads, new log lines and A's Fang health are
recorded, and after settle both daemons must be within the Stage32 leak
margins. Results: target/stage32-chaos/results/<stamp>-stage68/.
Nothing outside the sandbox is touched.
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
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import chaos  # noqa: E402
from chaos import NODES, PORT, Sandbox, judge_leaks, log, pair, write_json  # noqa: E402

SIZE = 1024
BLACKHOLE = 'loss 100%'
RECEIVER = f'{NODES["b"]}.2:{PORT}'


def selection(box, local):
    entry = next(f for f in box.ctl('a', 'fang.list') if f['local'] == local)
    return entry


def session(box, local, label):
    before = (selection(box, local).get('transport_selection') or [{}])[0].get('sessions')
    t = box.client('a', local, SIZE, label, chaos.OPEN_BOUND_S)
    after = (selection(box, local).get('transport_selection') or [{}])[0].get('sessions')
    via = None
    if before is not None:
        used = [k for k in after if after[k] != before.get(k)]
        via = used[0] if len(used) == 1 else used
    return {'ok': bool(t.get('complete') and t.get('match')), 'elapsed_s': t.get('elapsed_s'),
            'error': t.get('error'), 'harness': t.get('harness'), 'via': via}


def cost(box, echo):
    local = '127.0.0.1:17401'
    box.ctl('a', 'fang.open', {'peer': 'wolf-b', 'local': local,
                               'remote': f'127.0.0.1:{echo}', 'transport': 'quic,tcp'},
            timeout=30)
    time.sleep(1)
    base = [session(box, local, f'S68-base-{i}') for i in range(3)]
    chaos.PROFILES['BH'] = BLACKHOLE
    netem = box.impair('a', 'BH', 6801, udp_only=True)
    start = time.monotonic()
    rows = []
    while time.monotonic() - start < 115:
        at = round(time.monotonic() - start, 1)
        row = session(box, local, f'S68-bh-{len(rows)}')
        row['at_s'] = at
        rows.append(row)
        time.sleep(2)
    box.clear('a')
    slow = [{'at_s': r['at_s'], 'elapsed_s': r['elapsed_s'], 'via': r['via']}
            for r in rows if (r['elapsed_s'] or 0) > 2]
    fast = sorted(r['elapsed_s'] for r in rows if r['ok'] and (r['elapsed_s'] or 0) <= 2)
    state = selection(box, local)
    box.ctl('a', 'fang.close', {'fang_id': state['id']})
    return {'baseline': base, 'netem': netem, 'sessions': rows, 'slow': slow,
            'all_ok': all(r['ok'] for r in rows), 'count': len(rows),
            'fast_max_s': fast[-1] if fast else None,
            'transport_selection': state.get('transport_selection')}


def preopen_argv(mode, hold):
    return ['nsenter', f'--net=/run/netns/a', sys.executable, '-I', '-B',
            str(HERE / 'stage68_preopen.py'), mode, RECEIVER, str(hold)]


def preopen(mode, hold):
    out = subprocess.run(preopen_argv(mode, hold), capture_output=True, text=True,
                         timeout=hold + 30)
    try:
        return json.loads(out.stdout.strip().splitlines()[-1])
    except (IndexError, ValueError):
        return {'tls_ok': False, 'error': (out.stdout + out.stderr)[-300:]}


class Log:
    def __init__(self, box, name):
        self.path = box.work / f'{name}.log'
        self.mark()

    def mark(self):
        self.offset = self.path.stat().st_size

    def new(self):
        with self.path.open('rb') as handle:
            handle.seek(self.offset)
            text = handle.read().decode(errors='replace')
        self.mark()
        lines = [line for line in text.splitlines() if line.strip()]
        distinct = {}
        for line in lines:
            distinct[line[:160]] = distinct.get(line[:160], 0) + 1
        return {'lines': len(lines), 'distinct': distinct}


def fang_health(box):
    return {f['local']: {k: f.get(k) for k in ('transport', 'sessions_failed', 'last_failure')}
            for f in box.ctl('a', 'fang.list')}


def receiver_effect(box, echo):
    record = {}
    blog, alog = Log(box, 'b'), Log(box, 'a')
    fangs = {'quic': '127.0.0.1:17411', 'tcp': '127.0.0.1:17412'}
    for mode, local in fangs.items():
        box.fang('a', 'wolf-b', local, f'127.0.0.1:{echo}', mode)
    time.sleep(1)
    blog.mark()
    alog.mark()
    for mode in ('tcp', 'quic'):
        part = {}
        before = box.sample('b')
        legs = [preopen(mode, 0) for _ in range(20)]
        time.sleep(1)
        part['b1_close_at_once'] = {
            'tls_ok': sum(1 for leg in legs if leg.get('tls_ok')), 'of': len(legs),
            'first': legs[0], 'b_before': before, 'b_after_1s': box.sample('b'),
            'b_log': blog.new()}
        held = preopen(mode, 15)
        part['b2_held'] = {'leg': held, 'b_log': blog.new()}
        before = box.sample('b')
        holders = [subprocess.Popen(preopen_argv(mode, 12), stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE, text=True) for _ in range(16)]
        time.sleep(1.5)
        during = box.sample('b')
        ordinary = {m: session(box, local, f'S68-B3-{mode}-{m}') for m, local in fangs.items()}
        results = []
        for holder in holders:
            stdout, _ = holder.communicate(timeout=60)
            try:
                results.append(json.loads(stdout.strip().splitlines()[-1]))
            except (IndexError, ValueError):
                results.append({'tls_ok': False, 'error': stdout[-200:]})
        part['b3_sixteen_held'] = {
            'tls_ok': sum(1 for r in results if r.get('tls_ok')), 'of': len(results),
            'closed_by_receiver_s': sorted(r.get('closed_by_receiver_s') or -1 for r in results),
            'ordinary_sessions': ordinary, 'b_before': before, 'b_during': during,
            'b_after': box.sample('b'), 'b_log': blog.new()}
        record[mode] = part
        log(f'  {mode}: B1 TLS {part["b1_close_at_once"]["tls_ok"]}/20, B log '
            f'{part["b1_close_at_once"]["b_log"]["lines"]} lines; B2 closed by receiver at '
            f'{held.get("closed_by_receiver_s")} s; B3 TLS '
            f'{part["b3_sixteen_held"]["tls_ok"]}/16, ordinary '
            f'{ {m: (s["ok"], s["elapsed_s"]) for m, s in ordinary.items()} }')
    record['a_log'] = alog.new()
    record['a_fang_health'] = fang_health(box)
    box.close_fangs('a')
    return record


def m1(box):
    box.build_network(('a', 'b'))
    echo = box.echo('b')
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    record = {'baselines': baselines}
    record['part_a'] = cost(box, echo)
    a = record['part_a']
    log(f'  part A: {a["count"]} sessions, all ok {a["all_ok"]}; slow {a["slow"]}; '
        f'others max {a["fast_max_s"]} s')
    record['part_b'] = receiver_effect(box, echo)
    time.sleep(chaos.SETTLE_S)
    reasons = []
    record['after_settle'] = judge_leaks(box, baselines, reasons)
    record['leak_reasons'] = reasons
    log(f'  after settle: {record["after_settle"]}; {reasons or "within margins"}')
    return record


def inside(work, cert):
    box = Sandbox(pathlib.Path(work), pathlib.Path(cert), None)
    out = {}
    try:
        out['sandbox'] = box.build_root()
        out.update(m1(box))
        out['status'] = 'COMPLETE'
    except Exception as error:  # every outcome is a record
        out['status'], out['reason'] = 'HARNESS', f'{type(error).__name__}: {error}'
    write_json(box.work / 'cell.json', out)
    for name in list(box.daemons):
        box.daemons[name].terminate()
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(*sys.argv[2:4])
    parser = argparse.ArgumentParser()
    parser.add_argument('--keep-temp', action='store_true')
    args = parser.parse_args()
    cert, provenance = chaos.build(chaos.CERT_TARGET, [])
    subprocess.run(['cargo', 'build', '--release', '--locked', '--offline', '--quiet',
                    '--target-dir', str(chaos.ROOT / 'target/stage68/preopen-quic')],
                   cwd=HERE.parent / 'stage68_preopen_quic', check=True)
    stamp = time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())
    results = chaos.CERT_TARGET / 'results' / f'{stamp}-stage68'
    results.mkdir(parents=True)
    write_json(results / 'provenance-certification.json', provenance)
    write_json(results / 'host.json', chaos.host_facts())
    work = pathlib.Path(tempfile.mkdtemp(prefix='wwp-s68-'))
    os.chmod(work, 0o755)
    subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable, '-B',
                    __file__, '--inside', str(work), str(cert)])
    cell_file = work / 'cell.json'
    cell = (json.loads(cell_file.read_text()) if cell_file.exists()
            else {'status': 'HARNESS', 'reason': 'sandbox produced no result'})
    write_json(results / 'm1.json', cell)
    if cell['status'] != 'COMPLETE' or args.keep_temp:
        shutil.copytree(work, results / 'm1-work', symlinks=True,
                        ignore=shutil.ignore_patterns('root'))
    shutil.rmtree(work, ignore_errors=True)
    print(json.dumps({'status': cell['status'], 'reason': cell.get('reason'),
                      'results': str(results)}, indent=1))
    return 0 if cell['status'] == 'COMPLETE' else 1


if __name__ == '__main__':
    sys.exit(main())
