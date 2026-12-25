"""Stage67 transport fallback harness (docs/STAGE67_TRANSPORT_FALLBACK_SURVEY.md).

    python3 -B tests/integration/stage67_fallback.py [--m2] [--keep-temp]

M1 (reproduction on unchanged code): in a Stage32 sandbox (`unshare -rmnp`),
A opens a QUIC Fang and an encrypted TCP Fang to B. Ten sequential 1 KiB
echo sessions run on each Fang in three phases: baseline, UDP blackholed on
A's link (netem `loss 100%` on UDP only, both ends), and healed. It also
records how `fang.open` treats a transport list (`quic,tcp`) and an unknown
transport today. Results: target/stage32-chaos/results/<stamp>-stage67/.
Nothing outside the sandbox is touched.

M2 (`--m2`, the implemented fallback): a `quic,tcp` Fang through the same
phases. While UDP is blackholed every session must complete over encrypted
TCP (only the first pays the QUIC dial deadline, then the skip window
applies); after healing, sessions return to QUIC once the window ends. It
also checks that a list with `tcp-plain` and an unknown value are refused.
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
from chaos import Sandbox, judge_leaks, log, pair, write_json  # noqa: E402

SESSIONS = 10
SIZE = 1024
PORTS = {'quic': 17201, 'tcp': 17202}
BLACKHOLE = 'loss 100%'


def sessions(box, mode, phase):
    outcomes = []
    for i in range(SESSIONS):
        t = box.client('a', f'127.0.0.1:{PORTS[mode]}', SIZE, f'S67-{phase}-{mode}-{i}',
                       chaos.OPEN_BOUND_S)
        outcomes.append({k: t.get(k) for k in ('complete', 'match', 'elapsed_s', 'error',
                                               'harness')})
    done = [t for t in outcomes if t['complete'] and t['match']]
    times = sorted(t['elapsed_s'] for t in outcomes if t['elapsed_s'] is not None)
    errors = {}
    for t in outcomes:
        if not (t['complete'] and t['match']):
            errors[t['error']] = errors.get(t['error'], 0) + 1
    return {'sessions': len(outcomes), 'complete': len(done), 'errors': errors,
            'elapsed_s': {'min': times[0], 'median': times[len(times) // 2],
                          'max': times[-1]} if times else None,
            'outcomes': outcomes}


def health(box):
    return {f['local']: {k: f.get(k) for k in ('transport', 'state', 'sessions_failed',
                                                'last_failure')}
            for f in box.ctl('a', 'fang.list')}


def reproduction(box):
    box.build_network(('a', 'b'))
    echo = box.echo('b')
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    for mode, port in PORTS.items():
        box.fang('a', 'wolf-b', f'127.0.0.1:{port}', f'127.0.0.1:{echo}', mode)
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    record = {'phases': {}}
    chaos.PROFILES['BH'] = BLACKHOLE
    for phase in ('baseline', 'udp_blackhole', 'healed'):
        if phase == 'udp_blackhole':
            record['netem'] = box.impair('a', 'BH', 6700, udp_only=True)
        elif phase == 'healed':
            box.clear('a')
            healed_at = time.monotonic()
        result = {mode: sessions(box, mode, phase) for mode in PORTS}
        if phase == 'healed':
            result['first_quic_success_after_heal_s'] = next(
                (round(sum(o['elapsed_s'] for o in result['quic']['outcomes'][:i + 1]), 3)
                 for i, o in enumerate(result['quic']['outcomes']) if o['complete']), None)
            result['heal_to_phase_start_s'] = round(time.monotonic() - healed_at, 3)
        result['fang_list'] = health(box)
        record['phases'][phase] = result
        log(f'  {phase:14} ' + ', '.join(
            f'{m} {result[m]["complete"]}/{result[m]["sessions"]} '
            f'median {result[m]["elapsed_s"]["median"] if result[m]["elapsed_s"] else None} s'
            for m in PORTS))
    # How a transport list and an unknown transport are treated today.
    probes = {}
    for i, value in enumerate(('quic,tcp', 'tcp,quic', 'bogus')):
        local = f'127.0.0.1:{17210 + i}'
        probes[value] = box.try_ctl('a', 'fang.open', {'peer': 'wolf-b', 'local': local,
                                                       'remote': f'127.0.0.1:{echo}',
                                                       'transport': value}, timeout=30)
    listed = {f['local']: f.get('transport') for f in box.ctl('a', 'fang.list')}
    record['transport_probes'] = {v: {'response': r, 'listed_transport': listed.get(
        f'127.0.0.1:{17210 + i}')} for i, (v, r) in enumerate(probes.items())}
    log(f'  probes         {json.dumps(record["transport_probes"])[:400]}')
    # The probe Fangs opened after the baseline; close them before the leak check.
    for fang in box.ctl('a', 'fang.list'):
        if fang['local'] not in {f'127.0.0.1:{p}' for p in PORTS.values()}:
            box.ctl('a', 'fang.close', {'fang_id': fang['id']})
    time.sleep(chaos.SETTLE_S)
    reasons = []
    record['after_settle'] = judge_leaks(box, baselines, reasons)
    record['baselines'] = baselines
    record['leak_reasons'] = reasons
    return record


def selection(box, local):
    entry = next(f for f in box.ctl('a', 'fang.list') if f['local'] == local)
    return entry.get('transport'), (entry.get('transport_selection') or [None])[0]


def fallback(box):
    box.build_network(('a', 'b'))
    echo = box.echo('b')
    pair(box)
    box.ctl('b', 'target.allow', {'peer': 'wolf-a', 'target': f'127.0.0.1:{echo}'})
    local = '127.0.0.1:17220'
    record = {'open': box.ctl('a', 'fang.open', {'peer': 'wolf-b', 'local': local,
                                                 'remote': f'127.0.0.1:{echo}',
                                                 'transport': 'quic,tcp'}, timeout=30)}
    time.sleep(2)
    baselines = {n: box.sample(n) for n in ('a', 'b')}
    chaos.PROFILES['BH'] = BLACKHOLE

    def one(label):
        before = selection(box, local)[1]['sessions']
        t = box.client('a', local, SIZE, label, chaos.OPEN_BOUND_S)
        after = selection(box, local)[1]['sessions']
        used = [k for k in after if after[k] != before.get(k)]
        return {'complete': t.get('complete'), 'match': t.get('match'),
                'elapsed_s': t.get('elapsed_s'), 'error': t.get('error'),
                'via': used[0] if len(used) == 1 else used}

    phases = {}
    phases['baseline'] = [one(f'S67M2-base-{i}') for i in range(SESSIONS)]
    phases['baseline_state'] = selection(box, local)[1]
    record['netem'] = box.impair('a', 'BH', 6701, udp_only=True)
    phases['udp_blackhole'] = [one(f'S67M2-bh-{i}') for i in range(SESSIONS)]
    phases['blackhole_state'] = selection(box, local)[1]
    box.clear('a')
    healed_at = time.monotonic()
    healed = []
    while time.monotonic() - healed_at < 75:
        outcome = one(f'S67M2-heal-{len(healed)}')
        outcome['since_heal_s'] = round(time.monotonic() - healed_at, 1)
        healed.append(outcome)
        if outcome['via'] == 'quic' and sum(o['via'] == 'quic' for o in healed) >= 3:
            break
        time.sleep(2)
    phases['healed'] = healed
    phases['healed_state'] = selection(box, local)[1]
    record['phases'] = phases
    for name in ('baseline', 'udp_blackhole', 'healed'):
        rows = phases[name]
        log(f'  {name:14} {sum(1 for r in rows if r["complete"] and r["match"])}/{len(rows)} '
            f'via {[r["via"] for r in rows]} times {[r["elapsed_s"] for r in rows]}')
    refused = {}
    for i, value in enumerate(('quic,tcp-plain', 'tcp-plain,tcp', 'bogus', 'quic,quic')):
        refused[value] = box.try_ctl('a', 'fang.open', {'peer': 'wolf-b',
                                                        'local': f'127.0.0.1:{17230 + i}',
                                                        'remote': f'127.0.0.1:{echo}',
                                                        'transport': value})
    accepted = box.try_ctl('a', 'fang.open', {'peer': 'wolf-b', 'local': '127.0.0.1:17239',
                                              'remote': f'127.0.0.1:{echo}',
                                              'transport': 'tcp,quic'})
    record['refused'] = refused
    record['accepted_tcp_quic'] = accepted
    record['listed'] = {f['local']: f.get('transport') for f in box.ctl('a', 'fang.list')}
    log(f'  refused        {json.dumps(refused)[:300]}')
    log(f'  tcp,quic       {json.dumps(accepted)[:200]}')
    for fang in box.ctl('a', 'fang.list'):
        if fang['local'] != local:
            box.ctl('a', 'fang.close', {'fang_id': fang['id']})
    time.sleep(chaos.SETTLE_S)
    reasons = []
    record['after_settle'] = judge_leaks(box, baselines, reasons)
    record['baselines'] = baselines
    record['leak_reasons'] = reasons
    return record


def inside(work, cert, mode='m1'):
    box = Sandbox(pathlib.Path(work), pathlib.Path(cert), None)
    out = {}
    try:
        out['sandbox'] = box.build_root()
        out.update(fallback(box) if mode == 'm2' else reproduction(box))
        out['status'] = 'COMPLETE'
    except Exception as error:  # every outcome is a record
        out['status'], out['reason'] = 'HARNESS', f'{type(error).__name__}: {error}'
    write_json(box.work / 'cell.json', out)
    for name in list(box.daemons):
        box.daemons[name].terminate()
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(*sys.argv[2:5])
    parser = argparse.ArgumentParser()
    parser.add_argument('--m2', action='store_true', help='run the M2 fallback phases')
    parser.add_argument('--keep-temp', action='store_true')
    args = parser.parse_args()
    cert, provenance = chaos.build(chaos.CERT_TARGET, [])
    stamp = time.strftime('%Y%m%dT%H%M%SZ', time.gmtime())
    results = chaos.CERT_TARGET / 'results' / f'{stamp}-stage67'
    results.mkdir(parents=True)
    write_json(results / 'provenance-certification.json', provenance)
    write_json(results / 'host.json', chaos.host_facts())
    work = pathlib.Path(tempfile.mkdtemp(prefix='wwp-s67-'))
    os.chmod(work, 0o755)
    mode = 'm2' if args.m2 else 'm1'
    subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable, '-B',
                    __file__, '--inside', str(work), str(cert), mode])
    cell_file = work / 'cell.json'
    cell = (json.loads(cell_file.read_text()) if cell_file.exists()
            else {'status': 'HARNESS', 'reason': 'sandbox produced no result'})
    write_json(results / f'{mode}.json', cell)
    if cell['status'] != 'COMPLETE' or args.keep_temp:
        shutil.copytree(work, results / f'{mode}-work', symlinks=True,
                        ignore=shutil.ignore_patterns('root'))
    shutil.rmtree(work, ignore_errors=True)
    print(json.dumps({'status': cell['status'], 'reason': cell.get('reason'),
                      'results': str(results)}, indent=1))
    return 0 if cell['status'] == 'COMPLETE' else 1


if __name__ == '__main__':
    sys.exit(main())
