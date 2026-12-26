#!/usr/bin/env python3
"""Stage72 M1 smoke: does the UDP-only impairment act on IPv6 (S72-D6)?

    python3 -B tests/integration/stage72_udp_smoke.py

Builds the Stage32 network on IPv6 in a sandbox. Applies `impair(...,
udp_only=True)` with 100% loss on A's link. Sends 200 UDP datagrams and
opens 20 TCP connections from A to B. It passes only when:

- every UDP datagram is dropped by netem (none reaches B);
- every TCP connection succeeds;
- netem's own counters show the drops.

The same check on IPv4 runs first as a control. No daemon is started.
Prints one JSON result and exits 0 only when both families behave.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import chaos  # noqa: E402

PROBE = r'''
import socket, sys, time
family, host, mode = int(sys.argv[1]), sys.argv[2], sys.argv[3]
af = socket.AF_INET6 if family == 6 else socket.AF_INET
if mode == "listen":
    u = socket.socket(af, socket.SOCK_DGRAM); u.bind((host, 9001)); u.settimeout(4)
    t = socket.socket(af, socket.SOCK_STREAM); t.bind((host, 9002)); t.listen(64)
    t.settimeout(4); got, conns = 0, 0
    print("ready", flush=True)
    end = time.monotonic() + 8
    while time.monotonic() < end:
        try:
            c, _ = t.accept(); conns += 1; c.close()
        except OSError:
            break
    try:
        while True:
            u.recv(2048); got += 1
    except OSError:
        pass
    print(got, conns, flush=True)
else:
    u = socket.socket(af, socket.SOCK_DGRAM)
    for _ in range(200):
        u.sendto(b"x" * 100, (host, 9001))
    ok = 0
    for _ in range(20):
        try:
            socket.create_connection((host, 9002), timeout=3).close(); ok += 1
        except OSError:
            pass
    print(ok, flush=True)
'''


def check(box, family):
    chaos.set_family(family)
    box.build_network(('a', 'b'))
    chaos.PROFILES['BH'] = 'loss 100%'
    box.impair('a', 'BH', 7201, udp_only=True)
    b = chaos.host('b')
    listen = subprocess.Popen(['nsenter', '--net=/run/netns/b', sys.executable, '-c', PROBE,
                               str(family), b, 'listen'], stdout=subprocess.PIPE, text=True)
    listen.stdout.readline()
    sent = chaos.sh('nsenter', '--net=/run/netns/a', sys.executable, '-c', PROBE, str(family),
                    b, 'send').stdout.split()
    got, conns = listen.communicate(timeout=30)[0].split()
    stats = [json.loads(box.in_net(ns, '/usr/sbin/tc', '-s', '-j', 'qdisc', 'show', 'dev',
                                   dev).stdout) for ns, dev, _ in box.ends('a', 0)]
    netem = [q for qs in stats for q in qs if q.get('kind') == 'netem']
    result = {'family': family, 'udp_received_by_b': int(got), 'tcp_accepted_by_b': int(conns),
              'tcp_connected_from_a': int(sent[0]),
              'netem_drops': [q['drops'] for q in netem]}
    result['ok'] = (result['udp_received_by_b'] == 0 and result['tcp_connected_from_a'] == 20
                    and netem and netem[0]['drops'] >= 200)
    for ns in ('a', 'b', 'r'):
        chaos.sh('ip', 'netns', 'del', ns)
    return result


def inside(work):
    box = chaos.Sandbox(pathlib.Path(work), pathlib.Path(work), None)
    chaos.sh('mount', '-t', 'proc', 'proc', '/proc')
    chaos.sh('mount', '-t', 'tmpfs', 'none', '/run')
    os.makedirs('/run/netns')
    results = [check(box, 4), check(box, 6)]
    (pathlib.Path(work) / 'smoke.json').write_text(json.dumps(results))
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == '--inside':
        return inside(sys.argv[2])
    with tempfile.TemporaryDirectory(dir=chaos.ROOT / 'target') as work:
        subprocess.run(['unshare', '-rmnp', '--fork', '--kill-child', '--', sys.executable,
                        '-B', __file__, '--inside', work], check=True)
        results = json.loads((pathlib.Path(work) / 'smoke.json').read_text())
    print(json.dumps(results, indent=1))
    return 0 if all(r['ok'] for r in results) else 1


if __name__ == '__main__':
    sys.exit(main())
