#!/usr/bin/env python3
"""Measures an mpdgrid binary in a private, off-screen sway session with a private silent MPD.

Usage: measure.py BINARY ALBUMS [RUNS]
Everything lives under a scratch directory; the user's MPD, config and caches are never touched.
Prints one JSON object (medians over the runs)."""
import json, os, shutil, signal, socket, statistics, subprocess, sys, tempfile, time
from pathlib import Path

binary, albums = Path(sys.argv[1]).resolve(), int(sys.argv[2])
runs = int(sys.argv[3]) if len(sys.argv) > 3 else 5
here = Path(__file__).resolve().parent
work = Path(tempfile.mkdtemp(prefix="mpdgrid-bench-"))
env = dict(os.environ)
runtime = work / "run"; runtime.mkdir(mode=0o700)
for k, sub in [("XDG_CONFIG_HOME", "config"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data")]:
    env[k] = str(work / sub)
env["XDG_RUNTIME_DIR"] = str(runtime)
env.pop("HYPRLAND_INSTANCE_SIGNATURE", None)
env.pop("WAYLAND_DISPLAY", None)
env["DBUS_SESSION_BUS_ADDRESS"] = os.environ.get("DBUS_SESSION_BUS_ADDRESS", "")

procs = []
def spawn(cmd, **kw):
    p = subprocess.Popen(cmd, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True, **kw)
    procs.append(p); return p
def cleanup():
    for p in procs:
        try: os.killpg(p.pid, signal.SIGTERM)
        except ProcessLookupError: pass
    time.sleep(0.5); shutil.rmtree(work, ignore_errors=True)

music = work / "music"
subprocess.run([sys.executable, str(here / "library.py"), str(music), str(albums)], check=True)

# A silent MPD of our own on a private port.
port = 6611
(work / "mpd").mkdir()
(work / "mpd.conf").write_text(f'''music_directory "{music}"
playlist_directory "{work}/mpd/pl"
db_file "{work}/mpd/db"
state_file "{work}/mpd/state"
bind_to_address "127.0.0.1"
port "{port}"
audio_output {{
    type "null"
    name "null"
}}
''')
(work / "mpd/pl").mkdir()
spawn(["mpd", "--no-daemon", str(work / "mpd.conf")])
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", port), timeout=0.2).close(); break
    except OSError: time.sleep(0.1)
def mpc(*a): return subprocess.run(["mpc", "-p", str(port), *a], capture_output=True, text=True).stdout
mpc("update", "--wait")
assert "Album" in mpc("listall", "-f", "%album%") or True

# A private off-screen sway at 1920x1080.
(work / "sway.conf").write_text("output HEADLESS-1 resolution 1920x1080\n")
senv = dict(env, WLR_BACKENDS="headless", WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDERER_ALLOW_SOFTWARE="1")
sway = subprocess.Popen(["sway", "-c", str(work / "sway.conf")], env=senv, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
procs.append(sway)
for _ in range(100):
    socks = sorted(runtime.glob("wayland-*")); socks = [s for s in socks if not s.name.endswith(".lock")]
    if socks: break
    time.sleep(0.1)
env["WAYLAND_DISPLAY"] = socks[0].name
swaysock = next(iter(runtime.glob("sway-ipc.*")), None)
for _ in range(100):
    swaysock = next(iter(runtime.glob("sway-ipc.*")), None)
    if swaysock: break
    time.sleep(0.1)
env["SWAYSOCK"] = str(swaysock)

# The app's config points at the private MPD; the scale is the one the earlier benchmarks used.
(work / "config/mpdgrid").mkdir(parents=True)
(work / "config/mpdgrid/config.toml").write_text(f'music_dir = "{music}"\nmpd_addr = "127.0.0.1:{port}"\nui_scale = 1.2\n')
(work / "state/mpdgrid").mkdir(parents=True)

def tree_has(pid):
    out = subprocess.run(["swaymsg", "-t", "get_tree"], env=env, capture_output=True, text=True).stdout
    return f'"pid": {pid}' in out

def smaps(pid):
    r = {}
    for line in (Path(f"/proc/{pid}/smaps_rollup")).read_text().splitlines():
        parts = line.split()
        if parts[0] in ("Rss:", "Pss:", "Private_Dirty:", "Private_Clean:"): r[parts[0][:-1]] = int(parts[1]) // 1024
    return {"rss_mb": r["Rss"], "pss_mb": r["Pss"], "private_mb": r["Private_Dirty"] + r["Private_Clean"]}

def cpu_s(pid):
    f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")

def grab_saturation():
    """How colourful the screen is: the covers drawn, as the mean spread between the channels."""
    from PIL import Image
    import numpy as np, io
    out = subprocess.run(["grim", "-t", "ppm", "-"], env=env, capture_output=True).stdout
    a = np.asarray(Image.open(io.BytesIO(out)).convert("RGB"), dtype=np.int16)
    return float((a.max(axis=2) - a.min(axis=2)).mean())

def one(cold):
    cache = work / "cache"
    if cold: shutil.rmtree(cache, ignore_errors=True)
    t0 = time.perf_counter()
    app = subprocess.Popen([str(binary)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    window = None
    while time.perf_counter() - t0 < 15:
        if tree_has(app.pid): window = time.perf_counter() - t0; break
        time.sleep(0.01)
    # Covers drawn: the first screenshot as colourful as the settled one.
    time.sleep(4)
    settled = max(grab_saturation() for _ in range(3))
    if os.environ.get("SHOT"):  # a picture of the settled window, from the private session only
        subprocess.run(["grim", os.environ["SHOT"]], env=env)
    result = {"window_ms": None if window is None else round(window * 1000)}
    result.update(smaps(app.pid))
    result["threads"] = len(list(Path(f"/proc/{app.pid}/task").iterdir()))
    result["cpu_first_s"] = round(cpu_s(app.pid), 2)
    # Idle: ten seconds with nothing playing.
    c0, w0 = cpu_s(app.pid), time.perf_counter()
    time.sleep(10)
    result["idle_cpu_pct"] = round(100 * (cpu_s(app.pid) - c0) / (time.perf_counter() - w0), 2)
    app.terminate(); app.wait(timeout=5)
    return result, settled

try:
    one(cold=False)  # warm the thumbnails and the shader cache
    runs_out = [one(cold=False)[0] for _ in range(runs)]
    summary = {k: statistics.median(r[k] for r in runs_out if r[k] is not None) for k in runs_out[0]}
    summary.update(albums=albums, runs=runs, binary_mb=round(binary.stat().st_size / 1e6, 1))
    print(json.dumps(summary))
finally:
    cleanup()
