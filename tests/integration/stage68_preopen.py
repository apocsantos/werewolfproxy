"""One connection to a Werewolf receiver that completes TLS 1.3 and sends no OPEN.

    python3 -I -B stage68_preopen.py tcp|quic HOST:PORT HOLD_S

This is the connection a Stage68 race leaves behind when it loses: the
transport phase is done, and the session phase (challenge, OPEN, ACK)
never starts. With HOLD_S 0 the connection is closed as soon as TLS
completes. Otherwise it stays open, sending nothing, for up to HOLD_S
seconds, and the time at which the receiver closes it is recorded. The
server certificate is not checked: what the receiver sees does not depend
on it. QUIC uses `tests/stage68_preopen_quic`, built by `stage68_race.py`.
Prints one JSON line.
"""
import json
import pathlib
import socket
import ssl
import subprocess
import sys
import time

QUIC_TOOL = (pathlib.Path(__file__).resolve().parents[2]
             / 'target/stage68/preopen-quic/release/stage68-preopen-quic')


def tcp(address, hold):
    host, port = address.rsplit(':', 1)
    started = time.monotonic()
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    context.minimum_version = ssl.TLSVersion.TLSv1_3
    raw = socket.create_connection((host, int(port)), timeout=5)
    tls = context.wrap_socket(raw, server_hostname=None)
    out = {'tls_ok': True, 'tls_s': round(time.monotonic() - started, 3), 'received': 0}
    if hold <= 0:
        tls.close()
        return out
    tls.settimeout(hold)
    try:
        while True:
            data = tls.recv(4096)
            if not data:
                break
            out['received'] += len(data)
        out['closed_by_receiver_s'] = round(time.monotonic() - started, 3)
    except (socket.timeout, TimeoutError):
        out['closed_by_receiver_s'] = None
    except (OSError, ssl.SSLError) as error:
        out['closed_by_receiver_s'] = round(time.monotonic() - started, 3)
        out['close'] = type(error).__name__
    tls.close()
    return out


def quic(address, hold):
    # A quinn client with Werewolf's own settings (no ALPN, the IP address as
    # server name); OpenSSL's QUIC client closes by itself when no ALPN is
    # selected, so it cannot stand in for a lost race.
    out = subprocess.run([str(QUIC_TOOL), address, str(hold)], capture_output=True, text=True,
                         timeout=hold + 15)
    return json.loads(out.stdout.strip().splitlines()[-1])


def main():
    mode, address, hold = sys.argv[1], sys.argv[2], float(sys.argv[3])
    try:
        out = {'tcp': tcp, 'quic': quic}[mode](address, hold)
    except Exception as error:  # every outcome is a record
        out = {'tls_ok': False, 'error': f'{type(error).__name__}: {error}'}
    print(json.dumps(out))


if __name__ == '__main__':
    main()
