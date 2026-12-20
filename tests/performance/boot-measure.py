#!/usr/bin/env python3
"""Boot an OMNIS ISO in QEMU and measure idle guest RAM.

The ISO is attached as USB mass storage or as a CD-ROM. Memory statistics are
read through QEMU's virtio-balloon stats channel. The script uses only Python's
standard library and requires qemu-system-x86_64 on PATH.

Outputs in --out: result.json, summary.md, shots/*.png, qemu.log, serial.log.
Exit codes: 0 = booted and within limit (or limit enforcement disabled),
            1 = could not measure, 2 = over limit with --fail-over-limit.
"""
import argparse
import json
import os
import shutil
import socket
import statistics
import struct
import subprocess
import sys
import time
import zlib

MIB = 1024 * 1024
BAD = 1 << 62


class Qmp:
    """Small QMP client (JSON over a Unix socket)."""

    def __init__(self, path, timeout=30):
        deadline = time.time() + timeout
        while True:
            s = socket.socket(socket.AF_UNIX)
            try:
                s.connect(path)
                break
            except OSError:
                s.close()
                if time.time() > deadline:
                    raise
                time.sleep(0.2)
        s.settimeout(60)
        self.sock = s
        self.f = s.makefile("rw", encoding="utf-8", newline="\n")
        self.f.readline()
        self.cmd("qmp_capabilities")

    def cmd(self, name, **args):
        msg = {"execute": name}
        if args:
            msg["arguments"] = args
        self.f.write(json.dumps(msg) + "\n")
        self.f.flush()
        while True:
            line = self.f.readline()
            if not line:
                raise ConnectionError("QMP connection closed")
            reply = json.loads(line)
            if "return" in reply:
                return reply["return"]
            if "error" in reply:
                raise RuntimeError(reply["error"].get("desc", str(reply["error"])))

    def close(self):
        try:
            self.f.close()
            self.sock.close()
        except OSError:
            pass


def guest_stats(q):
    """Return guest RAM statistics in MiB, or None until available."""
    r = q.cmd("qom-get", path="/machine/peripheral/balloon", property="guest-stats")
    if not r.get("last-update"):
        return None
    st = r.get("stats", {})

    def g(key):
        v = st.get(key)
        return None if v is None or v < 0 or v >= BAD else v

    total, free, avail, cache = (g("stat-total-memory"), g("stat-free-memory"),
                                 g("stat-available-memory"), g("stat-disk-caches"))
    if total is None or avail is None:
        return None
    return {
        "total": total / MIB,
        "free": (free or 0) / MIB,
        "available": avail / MIB,
        "cached": (cache or 0) / MIB,
        "used": (total - avail) / MIB,
    }


def ppm_to_png(ppm_path, png_path):
    """Convert QEMU P6 PPM screendump to PNG without third-party libraries."""
    with open(ppm_path, "rb") as f:
        data = f.read()
    pos, fields = 2, []
    while len(fields) < 3:
        while data[pos:pos + 1].isspace():
            pos += 1
        if data[pos:pos + 1] == b"#":
            while data[pos:pos + 1] != b"\n":
                pos += 1
            continue
        start = pos
        while not data[pos:pos + 1].isspace():
            pos += 1
        fields.append(int(data[start:pos]))
    pos += 1
    w, h, _maxval = fields
    raw = data[pos:pos + w * h * 3]
    rows = b"".join(b"\x00" + raw[y * w * 3:(y + 1) * w * 3] for y in range(h))

    def chunk(tag, payload):
        body = tag + payload
        return struct.pack(">I", len(payload)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    png = (b"\x89PNG\r\n\x1a\n"
           + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(rows, 6))
           + chunk(b"IEND", b""))
    with open(png_path, "wb") as f:
        f.write(png)


def screenshot(q, out_dir, name):
    ppm = os.path.join(out_dir, "shots", name + ".ppm")
    try:
        q.cmd("screendump", filename=os.path.abspath(ppm))
        ppm_to_png(ppm, ppm[:-4] + ".png")
    except Exception as e:
        print(f"  (screenshot {name} failed: {e})", flush=True)
    finally:
        if os.path.exists(ppm):
            os.remove(ppm)


def build_qemu_cmd(args, sock_path, use_kvm):
    cmd = [args.qemu, "-name", "omnis-test", "-no-reboot",
           "-machine", "pc", "-m", str(args.mem), "-smp", "4",
           "-display", "none", "-vga", "std",
           "-qmp", f"unix:{sock_path},server=on,wait=off",
           "-serial", "file:" + os.path.join(args.out, "serial.log"),
           "-nic", "user",
           "-device", f"virtio-balloon-pci,id=balloon,guest-stats-polling-interval={args.poll}"]
    cmd += ["-accel", "kvm", "-cpu", "host"] if use_kvm else ["-accel", "tcg", "-cpu", "max"]
    if args.mode == "usb":
        cmd += ["-drive", f"if=none,id=stick,file={args.iso},format=raw,readonly=on",
                "-device", "qemu-xhci,id=xhci",
                "-device", "usb-storage,bus=xhci.0,drive=stick,bootindex=1"]
    elif args.mode == "cd":
        cmd += ["-cdrom", args.iso, "-boot", "order=d"]
    cmd += args.qemu_extra
    return cmd


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--iso", help="ISO to boot (not needed with --mode none)")
    ap.add_argument("--mode", choices=["usb", "cd", "none"], default="usb")
    ap.add_argument("--out", default="boot-test-out")
    ap.add_argument("--mem", type=int, default=2048, help="guest RAM in MiB")
    ap.add_argument("--limit-mb", type=float, default=400, help="idle-RAM goal: <400 MiB is the OMNIS spec")
    ap.add_argument("--fail-over-limit", action="store_true")
    ap.add_argument("--timeout", type=int, default=900)
    ap.add_argument("--min-settle", type=int, default=90)
    ap.add_argument("--window", type=int, default=12)
    ap.add_argument("--stable-mb", type=float, default=10)
    ap.add_argument("--poll", type=int, default=5)
    ap.add_argument("--no-enter", action="store_true")
    ap.add_argument("--qemu", default="qemu-system-x86_64")
    ap.add_argument("--qemu-extra", nargs=argparse.REMAINDER, default=[])
    args = ap.parse_args()

    if args.mode != "none":
        if not args.iso or not os.path.isfile(args.iso):
            sys.exit(f"ISO not found: {args.iso}")
        args.iso = os.path.abspath(args.iso)
    if shutil.which(args.qemu) is None:
        sys.exit(f"{args.qemu} not found on PATH")

    os.makedirs(os.path.join(args.out, "shots"), exist_ok=True)
    sock_path = os.path.abspath(os.path.join(args.out, "qmp.sock"))
    if os.path.exists(sock_path):
        os.remove(sock_path)

    use_kvm = os.access("/dev/kvm", os.R_OK | os.W_OK)
    cmd = build_qemu_cmd(args, sock_path, use_kvm)
    print(("KVM" if use_kvm else "TCG (no /dev/kvm - will be slow)"), "|", " ".join(cmd), flush=True)

    qlog = open(os.path.join(args.out, "qemu.log"), "w")
    proc = subprocess.Popen(cmd, stdout=qlog, stderr=subprocess.STDOUT)
    t0 = time.time()
    samples, first_stats_at, last_shot, last_enter = [], None, 0, 0
    result = {"mode": args.mode, "kvm": use_kvm, "mem_mb": args.mem, "limit_mb": args.limit_mb,
              "booted": False, "settled": False}
    q = None
    try:
        q = Qmp(sock_path)
        while time.time() - t0 < args.timeout:
            now = time.time() - t0
            if proc.poll() is not None:
                print("QEMU exited early - see qemu.log", flush=True)
                break
            if not args.no_enter and first_stats_at is None and now - last_enter >= 8:
                try:
                    q.cmd("send-key", keys=[{"type": "qcode", "data": "ret"}])
                except RuntimeError:
                    pass
                last_enter = now
            st = guest_stats(q)
            if st:
                if first_stats_at is None:
                    first_stats_at = now
                    print(f"[{now:5.0f}s] guest kernel is up (first balloon report)", flush=True)
                st["t"] = round(now, 1)
                samples.append(st)
                print(f"[{now:5.0f}s] used={st['used']:7.1f}  cached={st['cached']:7.1f}  "
                      f"free={st['free']:7.1f}  total={st['total']:7.1f} MiB", flush=True)
                win = [s["used"] for s in samples[-args.window:]]
                if (now - first_stats_at >= args.min_settle and len(win) >= args.window
                        and max(win) - min(win) <= args.stable_mb):
                    result["settled"] = True
                    break
            if now - last_shot >= 60:
                screenshot(q, args.out, f"t{int(now):04d}")
                last_shot = now
            time.sleep(args.poll)
        screenshot(q, args.out, "final")
    except Exception as e:
        result["error"] = f"{type(e).__name__}: {e}"
        print("ERROR:", result["error"], flush=True)
    finally:
        if q:
            try:
                q.cmd("quit")
            except Exception:
                pass
            q.close()
        try:
            proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            proc.kill()
        qlog.close()

    result["booted"] = first_stats_at is not None
    result["first_stats_s"] = None if first_stats_at is None else round(first_stats_at, 1)
    result["elapsed_s"] = round(time.time() - t0, 1)
    result["samples"] = samples
    exit_code = 1
    if samples:
        tail = samples[-args.window:]
        med = {k: round(statistics.median(s[k] for s in tail), 1)
               for k in ("used", "cached", "free", "total")}
        result.update(med)
        result["used_plus_cache"] = round(med["used"] + med["cached"], 1)
        result["within_limit"] = med["used"] <= args.limit_mb
        exit_code = 0 if result["within_limit"] or not args.fail_over_limit else 2

    with open(os.path.join(args.out, "result.json"), "w") as f:
        json.dump(result, f, indent=2)

    if result["booted"]:
        verdict = "PASS" if result["within_limit"] else "OVER LIMIT"
        md = [f"### Boot + idle RAM ({args.mode}, {args.mem} MiB guest, {'KVM' if use_kvm else 'TCG'})", "",
              "| Metric | MiB |", "|---|---|",
              f"| **Used (total - available)** | **{result['used']}** |",
              f"| Disk cache (reclaimable) | {result['cached']} |",
              f"| Free | {result['free']} |",
              f"| Guest total | {result['total']} |", "",
              f"Goal: OS idle < {args.limit_mb:g} MiB -> **{verdict}**. "
              f"Memory {'settled' if result['settled'] else 'did NOT fully settle before timeout'}; "
              f"guest kernel reported in after {result['first_stats_s']} s. See shots/ for the screen."]
    else:
        md = [f"### Boot FAILED ({args.mode})", "",
              "The guest never reported memory statistics, so it did not boot far enough to load its "
              "balloon driver. Look at `shots/final.png` and `qemu.log` in the artifact."]
        if "error" in result:
            md += ["", f"`{result['error']}`"]
    summary = "\n".join(md) + "\n"
    with open(os.path.join(args.out, "summary.md"), "w") as f:
        f.write(summary)
    print("\n" + summary)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write(summary + "\n")
    sys.exit(exit_code)


if __name__ == "__main__":
    main()
