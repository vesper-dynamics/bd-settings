"""Drive the Sound page's slider inside sound-smoke's private namespace."""
import json, os, pathlib, re, signal, socket, subprocess, time
root = pathlib.Path(os.environ["TMPROOT"])
assert root.name.startswith("bd-daily-driver-smoke.sound.") and os.environ["BD_DAILY_SMOKE"] == "private"
repo = pathlib.Path(os.environ["ROOT"])
state = pathlib.Path("/tmp/sound")
host = dict(os.environ, WAYLAND_DISPLAY="bd-host")
nested = dict(os.environ, WAYLAND_DISPLAY="bd-dragon-1")
started = []


def start(name, args, env):
    started.append(subprocess.Popen(args, env=env, stdout=open(root / f"{name}.log", "w"), stderr=subprocess.STDOUT))
    return started[-1]


def wait(test, label, timeout=8):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        try:
            if result := test():
                return result
        except (OSError, ValueError, KeyError, StopIteration):
            pass
        time.sleep(.05)
    raise AssertionError(f"timed out: {label}")


def pointer(command, *args):
    subprocess.run([str(repo / "../bd-desktop/target/debug/examples/overview-input"), command, *map(str, args)], env=host, check=True, timeout=5)


def volume():
    return round(float((state / "volume").read_text()) * 100)


try:
    start("host", ["kwin_wayland", "--virtual", "--no-lockscreen", "--no-global-shortcuts", "--no-kactivities", "--socket", "bd-host", "--width", "1440", "--height", "900"], os.environ)
    wait(lambda: (root / "run/bd-host").is_socket(), "private host")
    comp = start("comp", [str(repo / "../bd-compositor/target/debug/bd-compositor"), "--nested", "--screencopy", "on", "--shell-program", "/usr/bin/sleep", "--shell-arg", "60"], host)
    wait(lambda: (root / "run/bd-dragon-1").is_socket(), "nested compositor")

    def credentials():
        for child in pathlib.Path(f"/proc/{comp.pid}/task/{comp.pid}/children").read_text().split():
            env = dict(x.split(b"=", 1) for x in pathlib.Path(f"/proc/{child}/environ").read_bytes().split(b"\0") if b"=" in x)
            if b"BD_CONTROL_TOKEN" in env:
                return env[b"BD_CONTROL_SOCKET"], env[b"BD_CONTROL_TOKEN"].decode()

    path, token = wait(credentials, "control socket")

    def snapshot():
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(1)
            stream.connect(path)
            stream.sendall(json.dumps({"version": 1, "token": token, "action": {"kind": "snapshot"}}).encode() + b"\n")
            return json.loads(stream.makefile("rb").readline())

    start("app", [str(repo / "target/debug/bd-settings"), "--page", "audio"], nested)
    window = wait(lambda: next(w for w in snapshot()["windows"] if w.get("committed_geometry")), "Settings window")["committed_geometry"]
    # Ask the private host where it placed the nested desktop.
    query = subprocess.Popen(["busctl", "--address", os.environ["DBUS_SESSION_BUS_ADDRESS"], "call", "org.kde.KWin", "/KWin", "org.kde.KWin", "queryWindowInfo"], stdout=subprocess.PIPE)
    time.sleep(.3)
    pointer("click", 720, 600)
    info = query.communicate(timeout=3)[0].decode()
    placed = {k: float(re.search(rf'"{k}" d (-?[0-9.]+)', info)[1]) for k in ("x", "y", "height")}
    left = placed["x"] + window["x"]
    top = placed["y"] + placed["height"] - snapshot()["output_height"] + window["y"]
    time.sleep(.5)

    # The track spans x 260–1150 at y 211 in the default window.
    pointer("drag", left + 400, top + 211, left + 1040, top + 211)
    wait(lambda: volume() == 88, f"the released value, 88, not {volume()}")
    time.sleep(.6)
    log = (state / "log").read_text().split()
    assert volume() == 88 and log[-1] == "0.88", ("an older value was applied last", log)
    assert 2 < len(log) < 12, ("expected the newest values only", log)
    # Straying above and past the track still follows, and stops at the end.
    pointer("drag", left + 1000, top + 211, left + 1200, top + 100)
    wait(lambda: volume() == 100, "drag beyond the end reaches 100")
    assert all(p.poll() is None for p in started)
    print("PASS Sound slider follows a drag, keeps only the newest value and ends where released", log)
finally:
    for process in reversed(started):
        process.send_signal(signal.SIGTERM)
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
