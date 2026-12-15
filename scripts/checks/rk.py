#!/usr/bin/env python3
"""rustkernel check harness (protected: the board's checks run it).

Every check boots a VM with QEMU and reads the serial console. The same
initramfs boots on rustkernel ("cand") and on Linux 6.12 ("ref", from the
check image) so their answers can be compared.

  rk.py selftest                      TAP: the kernel builds and reaches its boot banner
  rk.py diff-gen <syscall>            differential generator: case files to $SWARM_OUT
  rk.py diff-run <cand|ref>           differential producer: boots once, <case>.out per case
  rk.py diff <syscall> [--seed S] [--cases N] [--show C]
                                      local convenience: generate, run both, compare
  rk.py milestone <name>              TAP: a milestone program on rustkernel vs Linux
  rk.py coverage                      custom:coverage judge input: which syscalls have parity items
  rk.py boot <cand|ref> [--init ELF]  run one VM and print its console (debugging)

Runs inside the check image (docker run ... <image>), where RK_REF=/opt/ref.
Locally it needs qemu-system-x86_64, an x86-64 gcc (x86_64-linux-gnu-gcc) and
RK_REF pointing at a directory holding vmlinuz and busybox.
"""
import hashlib
import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
REF = pathlib.Path(os.environ.get("RK_REF", "/opt/ref"))
SYSFUZZ = ROOT / "ref" / "sysfuzz"
BANNER = "rustkernel: boot ok"
LINUX_CMDLINE = "console=ttyS0 quiet loglevel=0 norandmaps panic=-1 random.trust_cpu=on rdinit=/init"
CAND_CMDLINE = "console=ttyS0 rdinit=/init"
TMP = pathlib.Path(tempfile.mkdtemp(prefix="rk-", dir=os.environ.get("TMPDIR", "/tmp")))


def log(*a):
    print(*a, file=sys.stderr, flush=True)


# ---------------------------------------------------------------- builds

def cc():
    for c in ("x86_64-linux-gnu-gcc", "gcc"):
        if shutil.which(c):
            return c
    raise SystemExit("no x86-64 C compiler (x86_64-linux-gnu-gcc)")


CFLAGS = ["-static", "-nostdlib", "-ffreestanding", "-fno-pie", "-no-pie", "-O1", "-mgeneral-regs-only",
          "-fno-stack-protector", "-fno-builtin", "-fno-asynchronous-unwind-tables", "-w"]


def generators():
    """{generator name: file} from every GEN(name) in ref/sysfuzz/gen/*.c."""
    out = {}
    for f in sorted((SYSFUZZ / "gen").glob("*.c")):
        for name in re.findall(r"^GEN\(([a-z0-9_]+)\)", f.read_text(), re.M):
            out[name] = f.name
    return out


def build_sysfuzz(cases):
    """cases: [(name, generator, seed)]. Returns the path of a static x86-64 ELF."""
    d = TMP / "sysfuzz"
    d.mkdir(exist_ok=True)
    files = sorted(set(generators().values()))
    (d / "gens.inc").write_text("".join(f'#include "gen/{f}"\n' for f in files))
    (d / "registry.inc").write_text("".join(f'{{"{g}", gen_{g}}},\n' for g in sorted(generators())))
    (d / "cases.inc").write_text("".join(f'{{"{n}", "{g}", {s}ull}},\n' for n, g, s in cases))
    out = d / "init"
    subprocess.run([cc(), *CFLAGS, "-I", str(d), "-I", str(SYSFUZZ), "-o", str(out), str(SYSFUZZ / "main.c")],
                   check=True)
    return out


def build_program(src, defines=()):
    """A freestanding test program from ref/programs/<src>.c, built with ref/sysfuzz/rt.h."""
    out = TMP / (pathlib.Path(src).stem + ".elf")
    subprocess.run([cc(), *CFLAGS, *[f"-D{d}" for d in defines], "-I", str(SYSFUZZ), "-o", str(out),
                    str(ROOT / "ref" / "programs" / src)], check=True)
    return out


def build_kernel():
    """cargo build --release --offline. Returns (ELF path, None) or (None, error text)."""
    env = dict(os.environ)
    target = TMP / "target"
    env["CARGO_TARGET_DIR"] = str(target)
    cargo = "cargo"
    if os.environ.get("RUSTUP_HOME") and os.path.isdir(os.environ["RUSTUP_HOME"]):
        # In the image: call the pinned toolchain directly; its home is read-only.
        env["CARGO_HOME"] = str(TMP / "cargo-home")
        tc = sorted(pathlib.Path(os.environ["RUSTUP_HOME"], "toolchains").glob("*"))
        if tc:
            cargo = str(tc[0] / "bin" / "cargo")
            env["RUSTC"] = str(tc[0] / "bin" / "rustc")
            env["PATH"] = str(tc[0] / "bin") + os.pathsep + env["PATH"]
    # cwd=kernel/ so cargo reads kernel/.cargo/config.toml (target, linker script).
    p = subprocess.run([cargo, "build", "--release", "--offline"], cwd=ROOT / "kernel",
                       env=env, capture_output=True, text=True)
    elf = target / "x86_64-unknown-none" / "release" / "rustkernel"
    if p.returncode != 0 or not elf.exists():
        return None, (p.stderr or p.stdout)[-4000:]
    return elf, None


# ---------------------------------------------------------------- initramfs (newc cpio)

def cpio(entries):
    """entries: [(path, mode, data bytes | None, (major, minor) | None)] → newc archive bytes."""
    out = bytearray()
    ino = 1000

    def rec(name, mode, data=b"", rdev=(0, 0)):
        nonlocal ino
        ino += 1
        nb = name.encode() + b"\0"
        hdr = "070701" + "".join(f"{v:08x}" for v in (
            ino, mode, 0, 0, 1, 0, len(data), 0, 0, rdev[0], rdev[1], len(nb), 0))
        out.extend(hdr.encode() + nb)
        out.extend(b"\0" * ((4 - len(out) % 4) % 4))
        out.extend(data)
        out.extend(b"\0" * ((4 - len(out) % 4) % 4))

    for path, mode, data, dev in entries:
        rec(path.lstrip("/"), mode, data or b"", dev or (0, 0))
    rec("TRAILER!!!", 0)
    out.extend(b"\0" * ((512 - len(out) % 512) % 512))
    return bytes(out)


S_IFDIR, S_IFREG, S_IFLNK, S_IFCHR = 0o040000, 0o100000, 0o120000, 0o020000


def fixture():
    """The tree sysfuzz's file-system generators expect (see ref/sysfuzz/gen/fs.c)."""
    return [
        ("dev", S_IFDIR | 0o755, None, None),
        ("dev/console", S_IFCHR | 0o600, None, (5, 1)),
        ("dev/null", S_IFCHR | 0o666, None, (1, 3)),
        ("fixture", S_IFDIR | 0o755, None, None),
        ("fixture/a.txt", S_IFREG | 0o644, b"hello, rustkernel\n" * 5, None),
        ("fixture/b.bin", S_IFREG | 0o600, bytes(range(256)), None),
        ("fixture/empty", S_IFREG | 0o644, b"", None),
        ("fixture/link", S_IFLNK | 0o777, b"a.txt", None),
        ("fixture/dir", S_IFDIR | 0o755, None, None),
        ("fixture/dir/x", S_IFREG | 0o644, b"x\n", None),
        ("fixture/dir/y", S_IFREG | 0o755, b"#!/bin/sh\necho y\n", None),
        ("fixture/dir/sub", S_IFDIR | 0o700, None, None),
        ("scratch", S_IFDIR | 0o777, None, None),
        ("root", S_IFDIR | 0o700, None, None),
        ("tmp", S_IFDIR | 0o1777, None, None),
    ]


def initramfs(init_elf, extra=()):
    entries = fixture() + [("init", S_IFREG | 0o755, pathlib.Path(init_elf).read_bytes(), None)] + list(extra)
    p = TMP / f"initrd-{hashlib.sha256(repr(entries).encode()).hexdigest()[:12]}.cpio"
    p.write_bytes(cpio(entries))
    return p


# ---------------------------------------------------------------- QEMU

def qemu(kind, initrd, timeout, stop=("@@done",), kernel=None):
    """Boot `kind` ("cand" or "ref") and return its console output (\\r removed)."""
    if kind == "ref":
        kernel, cmdline = REF / "vmlinuz", LINUX_CMDLINE
    else:
        cmdline = CAND_CMDLINE
    args = ["qemu-system-x86_64", "-machine", "q35", "-cpu", "max", "-m", "512M", "-smp", "1",
            "-nographic", "-no-reboot", "-monitor", "none", "-serial", "stdio", "-nodefaults",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-kernel", str(kernel), "-initrd", str(initrd), "-append", cmdline]
    p = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                         start_new_session=True)
    os.set_blocking(p.stdout.fileno(), False)
    buf, end = bytearray(), time.monotonic() + timeout
    try:
        while time.monotonic() < end:
            try:
                chunk = p.stdout.read()
            except BlockingIOError:
                chunk = None
            if chunk:
                buf.extend(chunk)
                text = buf.decode("utf-8", "replace")
                if any(s in text for s in stop):
                    time.sleep(0.2)
                    break
            elif p.poll() is not None:
                break
            else:
                time.sleep(0.05)
    finally:
        if p.poll() is None:
            os.killpg(p.pid, signal.SIGKILL)
        p.wait()
        try:
            rest = p.stdout.read()
            if rest:
                buf.extend(rest)
        except (BlockingIOError, ValueError):
            pass
    # SeaBIOS and Linux clear the screen with escape sequences; programs under test never print ESC.
    text = buf.decode("utf-8", "replace").replace("\r", "")
    return re.sub(r"\x1b(\[[0-9;?]*[A-Za-z]|c)", "", text)


def split_cases(text, names):
    """{case name: its lines}. A case the kernel never finished ends with @@incomplete."""
    out = {}
    for n in names:
        m = re.search(rf"@@case {re.escape(n)} .*\n", text)  # not anchored: firmware text may precede it
        if not m:
            out[n] = "@@missing\n"
            continue
        rest = text[m.end():]
        e = re.search(rf"^@@end {re.escape(n)}$", rest, re.M)
        out[n] = rest[:e.start()] if e else rest + "\n@@incomplete\n"
    return out


# ---------------------------------------------------------------- commands

def tap(results):
    print(f"1..{len(results)}")
    for i, (ok, name, note) in enumerate(results, 1):
        print(f"{'ok' if ok else 'not ok'} {i} - {name}")
        for line in (note or "").splitlines()[-30:]:
            print(f"# {line}")
    return 0 if all(r[0] for r in results) else 1


def cmd_selftest(_args):
    elf, err = build_kernel()
    res = [(elf is not None, "kernel builds (cargo build --release --offline)", err)]
    if elf is None:
        res.append((False, "boots to the banner", "not built"))
        return tap(res)
    init = build_program("hello.c", ["TOKEN=\"selftest\""])
    out = qemu("cand", initramfs(init), 60, stop=(BANNER + "\n",), kernel=elf)
    res.append((BANNER in out, f"boots to '{BANNER}' on the serial console", out[-2000:]))
    return tap(res)


def case_seed(seed, gen, i):
    return int.from_bytes(hashlib.sha256(f"{seed}:{gen}:{i}".encode()).digest()[:8], "little") >> 1


def cmd_diff_gen(args):
    gen = args[0]
    if gen not in generators():
        raise SystemExit(f"no generator {gen} in ref/sysfuzz/gen")
    out = pathlib.Path(os.environ["SWARM_OUT"])
    n = int(os.environ.get("SWARM_CASES_COUNT", "20"))
    seed = os.environ.get("SWARM_SEED", "0")
    for i in range(n):
        (out / f"c{i:03d}").write_text(f"{gen} {case_seed(seed, gen, i)}\n")
    return 0


def read_cases(d):
    cases = []
    for f in sorted(pathlib.Path(d).iterdir()):
        gen, seed = f.read_text().split()
        cases.append((f.name, gen, int(seed)))
    return cases


def run_cases(kind, cases, kernel=None):
    init = build_sysfuzz(cases)
    timeout = 60 + 3 * len(cases)
    text = qemu(kind, initramfs(init), timeout, kernel=kernel)
    return split_cases(text, [c[0] for c in cases]), text


def cmd_diff_run(args):
    kind = args[0]
    cases = read_cases(os.environ["SWARM_CASES"])
    out = pathlib.Path(os.environ["SWARM_OUT"])
    kernel = None
    if kind == "cand":
        kernel, err = build_kernel()
        if kernel is None:
            for n, _, _ in cases:
                (out / f"{n}.out").write_text("@@build-failed\n")
            log(err)
            return 0
    per, _ = run_cases(kind, cases, kernel)
    for n, body in per.items():
        (out / f"{n}.out").write_text(body)
    return 0


def cmd_diff(args):
    """Local: rk.py diff <gen> [--seed S] [--cases N] [--show CASE] [--ref-only]"""
    gen = args[0]
    opts = dict(zip(args[1::2], args[2::2]))
    seed, n = opts.get("--seed", "1"), int(opts.get("--cases", "10"))
    cases = [(f"c{i:03d}", gen, case_seed(seed, gen, i)) for i in range(n)]
    ref, rtext = run_cases("ref", cases)
    if "--ref-only" in args or opts.get("--against") == "ref":
        ref2, _ = run_cases("ref", cases)
        bad = [c for c in ref if ref[c] != ref2[c] or "@@" in ref[c]]
        print(f"{gen}: Linux vs Linux, {n - len(bad)}/{n} identical")
        for c in bad[:3]:
            print(f"--- {c} run 1\n{ref[c]}--- {c} run 2\n{ref2[c]}")
        return 1 if bad else 0
    kernel, err = build_kernel()
    if kernel is None:
        print(err)
        return 1
    cand, ctext = run_cases("cand", cases, kernel)
    bad = [c for c in ref if ref[c] != cand[c]]
    print(f"{gen}: {n - len(bad)}/{n} cases match Linux (seed {seed})")
    show = opts.get("--show") or (bad[0] if bad else None)
    if show:
        print(f"--- Linux, case {show}\n{ref[show]}--- rustkernel, case {show}\n{cand[show]}")
        if cand[show] in ("@@missing\n",):
            print("--- rustkernel console (tail)\n" + ctext[-1500:])
    return 1 if bad else 0


def cmd_boot(args):
    kind = args[0]
    opts = dict(zip(args[1::2], args[2::2]))
    init = opts.get("--init") or build_program("hello.c", ['TOKEN="boot"'])
    kernel = None
    if kind == "cand":
        kernel, err = build_kernel()
        if kernel is None:
            print(err)
            return 1
    print(qemu(kind, initramfs(init), int(opts.get("--timeout", "60")), stop=("@@done", "PANIC"), kernel=kernel))
    return 0


MILESTONES = {}


def milestone(fn):
    MILESTONES[fn.__name__.replace("_", "-")] = fn
    return fn


@milestone
def run_init():
    """/init (a static ELF) runs in user mode, writes a line built from a per-run token, and exits."""
    seed = os.environ.get("SWARM_SEED", str(time.time_ns()))
    token = hashlib.sha256(seed.encode()).hexdigest()[:16]
    init = build_program("hello.c", [f'TOKEN="{token}"'])
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    out = qemu("cand", initramfs(init), 60, stop=("@@done", "PANIC"), kernel=kernel)
    want = f"hello from userspace {token}"
    return [(BANNER in out, "boots", None),
            (want in out, f"/init printed '{want}'", out[-1500:]),
            ("@@done" in out, "/init ran to its end (write, then exit_group)", None)]


BUSYBOX_APPLETS = ["sh", "cat", "echo", "grep", "head", "ls", "mkdir", "printf", "sed", "seq", "sort", "touch", "tr",
                   "wc"]


@milestone
def busybox_sh():
    """busybox sh runs a seeded script (pipes, loops, files) and prints what Linux prints."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    script = shell_script(seed)
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/busybox", S_IFREG | 0o755, (REF / "busybox").read_bytes(), None),
             *[(f"bin/{a}", S_IFLNK | 0o777, b"busybox", None) for a in BUSYBOX_APPLETS],
             ("test.sh", S_IFREG | 0o755, script.encode(), None)]
    init = build_program("exec_sh.c")
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@script\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    return [(rb is not None, "Linux ran the script (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "busybox sh output matches Linux byte for byte",
             f"--- script\n{script}\n--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def shell_script(seed):
    import random
    r = random.Random(seed)
    words = ["alpha", "beta", "gamma", "delta", "x", "42", "-7", "hello world"]
    lines = ["set -u", "cd /scratch"]
    for i in range(r.randint(6, 14)):
        k = r.randrange(10)
        w = r.choice(words)
        if k == 0:
            lines.append(f"echo '{w}' | tr a-z A-Z")
        elif k == 1:
            lines.append(f"i=0; while [ $i -lt {r.randint(1, 5)} ]; do echo \"n=$i\"; i=$((i+1)); done")
        elif k == 2:
            lines.append(f"printf '%s\\n' {' '.join(r.sample(words[:6], 4))} | sort | head -n {r.randint(1, 4)}")
        elif k == 3:
            lines.append(f"echo '{w}' > f{i}; cat f{i}; wc -c < f{i}")
        elif k == 4:
            lines.append(f"mkdir -p d{i}/e && touch d{i}/e/z && ls d{i}/e")
        elif k == 5:
            lines.append(f"echo $(( {r.randint(-50, 50)} * {r.randint(-9, 9)} + {r.randint(0, 99)} ))")
        elif k == 6:
            lines.append(f"for w in {' '.join(r.sample(words[:6], 3))}; do echo \"[$w]\"; done")
        elif k == 7:
            lines.append(f"( echo sub; exit {r.randint(0, 3)} ); echo \"status=$?\"")
        elif k == 8:
            lines.append(f"seq 1 {r.randint(2, 30)} | grep {r.randint(0, 9)} | wc -l")
        else:
            lines.append("cat /fixture/a.txt | head -n 2 | sed 's/hello/bye/'")
    return "\n".join(lines) + "\n"


def preempt_timer_program(seed):
    """A C source for milestone preempt-timer, generated from the seed.
    Phase A: N CPU-bound children each spin ITER LCG iterations and send their
    deterministic checksum through a pipe; the parent collects and prints them
    in child order. Phase B: N children nap distinct seeded amounts and report
    through pipes; the parent polls and prints the wake order. Phase C: a child
    spins ~ITER2 iterations then prints 'C child'; the parent naps 30 ms then
    prints 'C parent' — the parent's line must come FIRST, which only happens
    with timer-driven preemption (a cooperative kernel runs the child to its
    end first). Only stable values are printed: no pids, addresses or times."""
    import random
    r = random.Random(seed)
    n_cpu = 2 + r.randrange(3)          # 2..4
    iter_a = 1_000_000 + r.randrange(5) * 400_000
    aseed = r.randrange(1 << 30)
    n_sleep = 3 + r.randrange(3)        # 3..5
    sbase, sstep = 40, 60
    jit = r.randrange(25)
    iter_c = 200_000_000
    cseed = r.randrange(1 << 30)
    return f'''#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <poll.h>
#include <time.h>
#include <sys/wait.h>

#define N_CPU {n_cpu}
#define ITER_A {iter_a}L
#define N_SLEEP {n_sleep}
#define S_BASE {sbase}
#define S_STEP {sstep}
#define S_JIT {jit}
#define ITER_C {iter_c}L

static void nap(long ms) {{
    struct timespec ts = {{ ms / 1000, (ms % 1000) * 1000000L }};
    while (nanosleep(&ts, &ts) == -1) {{}}
}}

int main(void) {{
    /* Phase A: CPU-bound children, deterministic checksums through pipes. */
    int apipe[N_CPU][2];
    pid_t cpids[N_CPU];
    for (int i = 0; i < N_CPU; i++) {{
        if (pipe(apipe[i]) != 0) return 90;
        pid_t p = fork();
        if (p < 0) return 91;
        if (p == 0) {{
            close(apipe[i][0]);
            unsigned st = {aseed}u + (unsigned)i * 2654435761u;
            unsigned sum = 0;
            for (long k = 0; k < ITER_A; k++) {{ st = st * 1103515245u + 12345u; sum += st; }}
            char buf[64];
            int n = snprintf(buf, sizeof buf, "A %d %u\\n", i, sum);
            ssize_t w = write(apipe[i][1], buf, (size_t)n);
            (void)w;
            close(apipe[i][1]);
            _exit(0);
        }}
        close(apipe[i][1]);
        cpids[i] = p;
    }}
    for (int i = 0; i < N_CPU; i++) {{
        char buf[64];
        ssize_t n = read(apipe[i][0], buf, sizeof buf - 1);
        if (n > 0) {{ buf[n] = 0; fputs(buf, stdout); }}
        else printf("A %d read-failed\\n", i);
        close(apipe[i][0]);
        int status;
        if (wait4(cpids[i], &status, 0, NULL) < 0) printf("A %d wait-failed\\n", i);
    }}
    fflush(stdout);

    /* Phase B: sleep ordering; children nap distinct amounts, parent polls. */
    int spipe[N_SLEEP][2];
    for (int i = 0; i < N_SLEEP; i++) {{
        if (pipe(spipe[i]) != 0) return 92;
        pid_t p = fork();
        if (p < 0) return 93;
        if (p == 0) {{
            close(spipe[i][0]);
            nap(S_BASE + i * S_STEP + S_JIT);
            char c = (char)('0' + i);
            ssize_t w = write(spipe[i][1], &c, 1);
            (void)w;
            close(spipe[i][1]);
            _exit(0);
        }}
        close(spipe[i][1]);
    }}
    struct pollfd pf[N_SLEEP];
    int left = N_SLEEP;
    for (int i = 0; i < N_SLEEP; i++) {{ pf[i].fd = spipe[i][0]; pf[i].events = POLLIN; }}
    while (left > 0) {{
        int rv = poll(pf, N_SLEEP, 5000);
        if (rv < 0) {{ printf("B poll-failed\\n"); break; }}
        for (int i = 0; i < N_SLEEP && left > 0; i++) {{
            if (pf[i].revents & POLLIN) {{
                char c;
                ssize_t n = read(pf[i].fd, &c, 1);
                if (n == 1) printf("B %c\\n", c);
                else printf("B %d read-failed\\n", i);
                left--;
                pf[i].fd = -1;
            }}
        }}
    }}
    for (int i = 0; i < N_SLEEP; i++) if (pf[i].fd >= 0) close(pf[i].fd);
    fflush(stdout);

    /* Phase C: the parent must wake from its nap BEFORE the spinner finishes.
     * Without timer preemption the child's line comes first and the check fails. */
    int cpipe[2];
    if (pipe(cpipe) != 0) return 94;
    pid_t sp = fork();
    if (sp < 0) return 95;
    if (sp == 0) {{
        close(cpipe[0]);
        unsigned st = {cseed}u;
        unsigned long sum = 0;
        for (long k = 0; k < ITER_C; k++) {{ st = st * 1103515245u + 12345u; sum += st; }}
        (void)sum;
        printf("C child\\n");
        fflush(stdout);
        close(cpipe[1]);
        _exit(0);
    }}
    close(cpipe[1]);
    nap(30);
    printf("C parent\\n");
    fflush(stdout);
    char c;
    ssize_t n = read(cpipe[0], &c, 1);
    (void)n;
    int status;
    wait4(sp, &status, 0, NULL);
    close(cpipe[0]);
    return 0;
}}
'''


@milestone
def preempt_timer():
    """A seeded glibc-static program forks CPU-bound children and sleepers; the
    output (checksums, wake order, parent-before-child ordering) must match
    Linux byte for byte. A kernel without timer preemption fails phase C."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = preempt_timer_program(seed)
    prog = TMP / "pt-prog"
    subprocess.run([cc(), "-static", "-O1", "-x", "c", "-o", str(prog), "-"], input=src, text=True, check=True)
    init = build_program("exec_pt.c")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/ptprog", S_IFREG | 0o755, prog.read_bytes(), None)]
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    return [(rb is not None, "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "preempt-timer output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def cmd_milestone(args):
    name = args[0]
    if name not in MILESTONES:
        raise SystemExit(f"unknown milestone {name}; known: {', '.join(MILESTONES)}")
    return tap(MILESTONES[name]())


def cmd_coverage(_args):
    """Prints JSON: syscalls in ref/syscall_64.tbl, which have a generator, which swarm.yaml excludes."""
    names = []
    for line in (ROOT / "ref" / "syscall_64.tbl").read_text().splitlines():
        f = line.split()
        if f and not line.startswith("#") and f[1] != "x32":
            names.append(f[2])
    gens = generators()
    print(json.dumps({"syscalls": len(names), "with_generator": sorted(n for n in names if n in gens),
                      "without": sorted(n for n in names if n not in gens)}))
    return 0


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    cmd, args = sys.argv[1], sys.argv[2:]
    fn = {"selftest": cmd_selftest, "diff-gen": cmd_diff_gen, "diff-run": cmd_diff_run, "diff": cmd_diff,
          "milestone": cmd_milestone, "coverage": cmd_coverage, "boot": cmd_boot}.get(cmd)
    if not fn:
        print(__doc__)
        return 2
    try:
        return fn(args)
    finally:
        shutil.rmtree(TMP, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
