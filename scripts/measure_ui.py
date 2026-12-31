#!/usr/bin/env python3
"""Measure GTK startup, idle resources and graceful shutdown on Linux.

Build the hook with:
  cc -O2 -shared -fPIC scripts/gtk_performance_probe.c -o /tmp/bellbird-probe.so \
    $(pkg-config --cflags --libs gtk4) -ldl
Then run:
  python3 scripts/measure_ui.py --hook /tmp/bellbird-probe.so target/release/bellbird

The process uses a private D-Bus session. GPU counters are reported when the
Linux DRM driver exposes per-client engine statistics in /proc.
"""
import argparse
import json
import os
import select
import signal
import subprocess
import tempfile
import time
from pathlib import Path


def process_sample(pid):
    base = Path("/proc") / str(pid)
    stat = (base / "stat").read_text().rsplit(")", 1)[1].split()
    status = (base / "status").read_text().splitlines()
    rss = next(int(line.split()[1]) for line in status if line.startswith("VmRSS:"))
    engines = {}
    for info in (base / "fdinfo").iterdir():
        try:
            fields = dict(line.split(":", 1) for line in info.read_text().splitlines() if ":" in line)
        except OSError:
            continue
        if "drm-driver" not in fields or "drm-client-id" not in fields:
            continue
        client = (fields["drm-driver"].strip(), fields.get("drm-pdev", "").strip(), fields["drm-client-id"].strip())
        for key, value in fields.items():
            parts = value.split()
            if key.startswith("drm-engine-") and not key.startswith("drm-engine-capacity-") and len(parts) == 2 and parts[1] == "ns":
                engines[(*client, key)] = int(parts[0])
    return int(stat[11]) + int(stat[12]), rss, engines


def gpu_delta(before, after):
    if not after:
        return None
    return round(sum(max(0, value - before.get(key, 0)) for key, value in after.items()) / 1e6, 3)


def run_once(binary, hook_fd, env, idle_seconds, settle_seconds):
    started = time.monotonic_ns()
    app_env = dict(env, LD_PRELOAD=f"/proc/self/fd/{hook_fd}")
    process = subprocess.Popen([binary], env=app_env, pass_fds=(hook_fd,), stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    markers, messages, pending = {}, [], b""
    settle_end = idle_start = idle_end = None
    paint_sample = initial = final = None
    sent = False
    deadline = time.monotonic() + 20 + idle_seconds + settle_seconds
    try:
        while True:
            now = time.monotonic()
            if now >= deadline:
                raise RuntimeError("timed out waiting for GTK paint or shutdown")
            if settle_end is not None and now >= settle_end and initial is None:
                initial = process_sample(process.pid)
                idle_start = now
                idle_end = now + idle_seconds
            if idle_end is not None and now >= idle_end and not sent:
                final = process_sample(process.pid)
                os.kill(process.pid, signal.SIGUSR1)
                sent = True
            ready, _, _ = select.select([process.stderr], [], [], 0.02)
            if ready:
                data = os.read(process.stderr.fileno(), 65536)
                if not data:
                    break
                pending += data
                lines = pending.split(b"\n")
                pending = lines.pop()
                for raw in lines:
                    line = raw.decode(errors="replace")
                    if line.startswith("BELLBIRD_BENCH "):
                        _, event, stamp = line.split()
                        markers[event] = int(stamp)
                        if event == "paint" and settle_end is None:
                            paint_sample = process_sample(process.pid)
                            settle_end = time.monotonic() + settle_seconds
                    elif len(messages) < 20:
                        messages.append(line[:500])
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        ended = time.monotonic_ns()
        if process.returncode or not {"map", "paint", "close"} <= markers.keys():
            raise RuntimeError(f"app exited {process.returncode}; markers={markers}; logs={messages}")
        ticks = os.sysconf("SC_CLK_TCK")
        idle_elapsed = (markers["close"] - markers["paint"]) / 1e9 - settle_seconds
        return {
            "map_ms": round((markers["map"] - started) / 1e6, 3),
            "paint_ms": round((markers["paint"] - started) / 1e6, 3),
            "close_ms": round((ended - markers["close"]) / 1e6, 3),
            "rss_paint_kib": paint_sample[1],
            "rss_idle_kib": final[1],
            "peak_rss_kib": usage.ru_maxrss,
            "cpu_total_ms": round((usage.ru_utime + usage.ru_stime) * 1000, 3),
            "idle_cpu_ms": round((final[0] - initial[0]) * 1000 / ticks, 3),
            "idle_seconds": round(idle_elapsed, 3),
            "gpu_at_paint_ms": gpu_delta({}, paint_sample[2]),
            "gpu_idle_ms": gpu_delta(initial[2], final[2]),
        }
    finally:
        if process.returncode is None:
            process.kill()
            process.wait()
        process.stderr.close()


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--hook", required=True, type=Path)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--idle-seconds", type=float, default=2)
    parser.add_argument("--settle-seconds", type=float, default=1)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    if args.runs < 1 or args.idle_seconds <= 0 or args.settle_seconds < 0:
        parser.error("runs and idle-seconds must be positive")
    with tempfile.TemporaryDirectory(prefix="bellbird-bus-") as temp:
        config = Path(temp) / "bus.conf"
        config.write_text(f"""<busconfig><type>session</type><listen>unix:abstract=bellbird-bench-{os.getpid()}</listen>
<policy context="default"><allow own="*"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>""")
        bus = subprocess.Popen(["dbus-daemon", "--nofork", f"--config-file={config}", "--print-address=1"],
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            address = bus.stdout.readline().strip()
            if not address:
                raise RuntimeError(f"private bus failed: {bus.stderr.read()}")
            env = dict(os.environ, DBUS_SESSION_BUS_ADDRESS=address, GSETTINGS_BACKEND="memory",
                       GTK_USE_PORTAL="0", GIO_USE_VFS="local")
            with args.hook.open("rb") as hook:
                for run in range(args.runs):
                    result = run_once(str(args.binary.resolve()), hook.fileno(), env, args.idle_seconds, args.settle_seconds)
                    print(json.dumps({"run": run + 1, **result}), flush=True)
        finally:
            bus.terminate()
            try:
                bus.wait(timeout=5)
            except subprocess.TimeoutExpired:
                bus.kill()
                bus.wait()
            bus.stdout.close()
            bus.stderr.close()


if __name__ == "__main__":
    main()
