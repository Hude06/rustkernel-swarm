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

import ext2fs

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


def build_glibc_program(src, static=True, defines=()):
    """A glibc program from ref/programs/<src>.c (phase-2 milestones: real libc)."""
    out = TMP / (pathlib.Path(src).stem + ".glibc.elf")
    cmd = [cc(), "-O1", "-w"]
    if static:
        cmd.append("-static")
    cmd += [f"-D{d}" for d in defines]
    cmd += ["-o", str(out), str(ROOT / "ref" / "programs" / src)]
    subprocess.run(cmd, check=True)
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


S_IFDIR, S_IFREG, S_IFLNK, S_IFCHR, S_IFBLK = 0o040000, 0o100000, 0o120000, 0o020000, 0o060000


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

def qemu(kind, initrd, timeout, stop=("@@done",), kernel=None, smp=1, drive=None):
    """Boot `kind` ("cand" or "ref") and return its console output (\\r removed).
    `drive`, if given, is attached as a virtio-blk raw disk."""
    if kind == "ref":
        kernel, cmdline = REF / "vmlinuz", LINUX_CMDLINE
    else:
        cmdline = CAND_CMDLINE
    args = ["qemu-system-x86_64", "-machine", "q35", "-cpu", "max", "-m", "512M", "-smp", str(smp),
            "-nographic", "-no-reboot", "-monitor", "none", "-serial", "stdio", "-nodefaults",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-kernel", str(kernel), "-initrd", str(initrd), "-append", cmdline]
    if drive is not None:
        args += ["-drive", f"file={drive},if=virtio,format=raw"]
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


def ran(body, *needles):
    """Harness self-check: Linux produced the body, the program really ran (no
    exec/fork failure) and printed its own final line(s). Without this, a run
    where both kernels fail to exec the program would compare equal and pass."""
    return (body is not None and "@@exec-failed" not in body and "@@fork-failed" not in body
            and all(n in body for n in needles))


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
def signals():
    """A seeded glibc-static program exercises signal delivery; output must equal Linux's."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    init = build_glibc_program("signals.c", defines=(f"SEED={seed}",))
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    ref = qemu("ref", initramfs(init), 120)
    cand = qemu("cand", initramfs(init), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@sig\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    return [(ran(rb, "depth_max="), "Linux ran the signal tests (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "signal output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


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


def libc_program(seed):
    """A C source using real glibc, generated from the seed: stdio (ints/strings/
    doubles), malloc/realloc/free loops, qsort/bsearch, string.h, file I/O with
    fopen/fprintf/fgets/fseek in /scratch, opendir/readdir (sorted before
    printing), getenv/setenv, atexit and a seed-derived exit code. Only stable
    values are printed: no addresses, times or pids."""
    import random
    r = random.Random(seed)
    words = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "42", "-7", "hello world", "rustkernel"]
    n_malloc = r.randint(4, 12)
    n_arr = r.randint(8, 40)
    n_file = r.randint(3, 9)
    n_keys = r.randint(2, 5)
    ints = [r.randint(-1000, 1000) for _ in range(4)]
    dbls = [round(r.uniform(-100, 100), 6) for _ in range(3)]
    s1, s2 = r.choice(words), r.choice(words)
    exit_code = r.randint(0, 250)
    env_val = r.choice(words)
    arr = [r.randint(-999, 999) for _ in range(n_arr)]
    keys = [r.randint(-999, 999) for _ in range(n_keys)]
    lines = "\n".join(f'    fprintf(f, "L{i} %d %s\\n", {r.randint(-99, 99)}, "{r.choice(words)}");' for i in range(n_file))
    return f'''#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>

static int cmp_int(const void *a, const void *b) {{
    int x = *(const int *)a, y = *(const int *)b;
    return (x > y) - (x < y);
}}

static int cmp_str(const void *a, const void *b) {{
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}}

static void fin(void) {{ printf("atexit fired\\n"); }}

int main(void) {{
    atexit(fin);
    printf("A ints %d %d %d %d\\n", {ints[0]}, {ints[1]}, {ints[2]}, {ints[3]});
    printf("B strs {s1}|{s2}\\n");
    printf("C dbl %g %.6f %.3e\\n", {dbls[0]}, {dbls[1]}, {dbls[2]});
    {{ /* malloc/realloc/free loop */
        unsigned st = {seed & 0xffffffff}u;
        size_t total = 0;
        for (int i = 0; i < {n_malloc}; i++) {{
            st = st * 1103515245u + 12345u;
            size_t sz = 1u + (st % 97u);
            char *p = malloc(sz);
            if (!p) {{ printf("D malloc-failed\\n"); return 90; }}
            for (size_t j = 0; j < sz; j++) p[j] = (char)(st >> (j % 24));
            st = st * 1103515245u + 12345u;
            p = realloc(p, sz + 1 + (st % 33u));
            if (!p) {{ printf("D realloc-failed\\n"); return 91; }}
            for (size_t j = 0; j < sz; j++) total += (unsigned char)p[j];
            free(p);
        }}
        printf("D malloc sum=%zu iters={n_malloc}\\n", total);
    }}
    {{ /* qsort + bsearch */
        int a[{n_arr}] = {{{", ".join(str(v) for v in arr)}}};
        int keys[{n_keys}] = {{{", ".join(str(v) for v in keys)}}};
        qsort(a, {n_arr}, sizeof(int), cmp_int);
        printf("E sorted");
        for (int i = 0; i < {n_arr}; i++) printf(" %d", a[i]);
        printf("\\n");
        for (int i = 0; i < {n_keys}; i++) {{
            int *f = bsearch(&keys[i], a, {n_arr}, sizeof(int), cmp_int);
            printf("F key %d %s\\n", keys[i], f ? "found" : "absent");
        }}
    }}
    {{ /* string.h */
        char buf[128];
        strcpy(buf, "{s1}");
        strcat(buf, "/");
        strcat(buf, "{s2}");
        printf("G str len=%zu cat=%s cmp=%d strstr=%d strchr=%d\\n",
               strlen(buf), buf, strcmp(buf, "{s1}"),
               strstr(buf, "{s2}") != NULL, strchr(buf, '/') != NULL);
    }}
    {{ /* file I/O in /scratch */
        FILE *f = fopen("/scratch/libc-static.dat", "w");
        if (!f) {{ printf("H fopen-w-failed\\n"); return 92; }}
        fprintf(f, "hdr %d\\n", {exit_code});
{lines}
        fclose(f);
        f = fopen("/scratch/libc-static.dat", "r");
        if (!f) {{ printf("H fopen-r-failed\\n"); return 93; }}
        char line[128];
        int n = 0;
        while (fgets(line, sizeof line, f)) {{ printf("H %s", line); n++; }}
        fseek(f, 0, SEEK_SET);
        int c = fgetc(f);
        printf("H rewind first=%c lines=%d\\n", c, n);
        fseek(f, -1, SEEK_END);
        c = fgetc(f);
        printf("H last=%c\\n", c);
        fclose(f);
    }}
    {{ /* opendir/readdir on /fixture, sorted before printing */
        DIR *d = opendir("/fixture");
        if (!d) {{ printf("I opendir-failed\\n"); return 94; }}
        char *names[16];
        int n = 0;
        struct dirent *e;
        while ((e = readdir(d)) != NULL && n < 16) names[n++] = strdup(e->d_name);
        closedir(d);
        qsort(names, n, sizeof(char *), cmp_str);
        printf("I dir");
        for (int i = 0; i < n; i++) printf(" %s", names[i]);
        printf("\\n");
    }}
    printf("J getenv %s %s\\n", getenv("RK_LC_TEST") ? getenv("RK_LC_TEST") : "(null)",
           getenv("PATH") ? getenv("PATH") : "(null)");
    printf("K unset %s\\n", getenv("RK_NO_SUCH_VAR") ? "set" : "unset");
    setenv("RK_LC_TEST", "{env_val}", 1);
    printf("L setenv %s\\n", getenv("RK_LC_TEST"));
    printf("M exit %d\\n", {exit_code});
    return {exit_code};
}}
'''


@milestone
def libc_static():
    """A seeded C program using real glibc (stdio, malloc, qsort, files, dirs)
    runs on rustkernel and prints what Linux prints, byte for byte."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = libc_program(seed)
    prog = TMP / "libc-prog"
    subprocess.run([cc(), "-static", "-O1", "-x", "c", "-o", str(prog), "-"], input=src, text=True, check=True)
    init = build_program("exec_prog.c")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None)]
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    return [(ran(rb, 'atexit fired'), "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "glibc program output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]
BUSYBOX_APPLET_LINKS = sorted(set(BUSYBOX_APPLETS + [
    "awk", "cut", "find", "xargs", "uniq", "tail", "od", "md5sum", "sha256sum",
    "gzip", "gunzip", "tar", "diff", "cmp", "expr", "basename", "dirname",
    "ln", "cp", "mv", "rm", "chmod", "stat", "readlink", "realpath", "env",
    "true", "false", "test"]))


def applet_script(seed):
    """A seeded shell script exercising 40+ busybox applets (task check-busybox-applets).

    v2: the script is a pool of self-contained blocks. Their order is shuffled from the
    seed and many blocks pick a seeded variant, so the check exercises a different shape
    per run instead of one fixed skeleton. Every block creates its own input files with
    unique names, so any order works. Every line's output is deterministic on Linux: no
    dates, pids, addresses or times; readdir order is normalized with sort; gzip uses -n
    (no mtime)."""
    import random
    r = random.Random(seed)
    blocks = []

    # awk: seeded csv rows, column sum and numbered head
    rows = [f"{r.choice(['a', 'b', 'c', 'd'])},{r.randint(0, 99)}" for _ in range(4)]
    blocks.append(("awk", [
        "printf '%s\\n' " + " ".join(f"'{x}'" for x in rows) + " > aw.csv",
        "awk -F, '{s+=$2} END{print s}' aw.csv",
        "awk '{print NR, $0}' aw.csv | head -n 3"]))

    # cut over its own file
    blocks.append(("cut", [
        "printf '%s\\n' 'x,1' 'y,2' 'z,3' | cut -d, -f1 | sort"]))

    # sort: seeded numbers, seeded variant
    nums = [r.randint(-99, 99) for _ in range(10)]
    sv = r.choice(["n", "rn", "u"])
    if sv == "n":
        sort_line = ("printf '%s\\n' " + " ".join(str(n) for n in nums)
                     + " | sort -n | tr '\\n' ' '; echo")
    elif sv == "rn":
        sort_line = ("printf '%s\\n' " + " ".join(str(n) for n in nums)
                     + " | sort -rn | head -n 3")
    else:
        sort_line = ("printf '%s\\n' " + " ".join(str(abs(n)) for n in nums)
                     + " | sort -u | tr '\\n' ' '; echo")
    blocks.append((f"sort-{sv}", [sort_line]))

    # uniq -c over seeded repeats
    ulet = r.choice(["aa", "bb", "cc", "dd"])
    blocks.append(("uniq", [
        f"printf '%s\\n' {ulet} {ulet} aa bb bb cc | sort | uniq -c"]))

    # tail with a seeded count, od
    blocks.append(("tail-od", [
        "printf '%s\\n' p q r s t > t5.txt",
        f"tail -n {r.randint(1, 3)} t5.txt",
        "printf 'AB\\0CD' | od -c"]))

    # md5sum / sha256sum over seeded content
    mwords = r.sample(["pear", "fig", "kiwi", "mango", "plum"], 3)
    blocks.append(("hash", [
        "printf '%s\\n' " + " ".join(f"'{w}'" for w in mwords) + " > h.txt",
        "md5sum h.txt; sha256sum h.txt"]))

    # gzip / gunzip round trip (-n: no timestamp)
    blocks.append(("gzip", [
        "printf '%s\\n' g1 g2 g3 > g.txt",
        "gzip -n -c g.txt | gunzip | diff - g.txt && echo gzip-ok"]))

    # tar create / list / extract over a seeded tree
    nsub = r.randint(1, 3)
    tar_lines = ["mkdir -p td/sub"]
    for i in range(nsub):
        tar_lines.append(f"touch td/f{i}.txt td/sub/s{i}.txt")
    tar_lines += ["tar cf td.tar td", "tar tf td.tar | sort",
                  "mkdir td2; tar xf td.tar -C td2; diff -r td td2/td && echo tar-ok"]
    blocks.append(("tar", tar_lines))

    # diff / cmp with seeded content
    d1 = [f"l{i}" for i in range(r.randint(2, 4))]
    d2 = d1 + [f"extra{r.randint(0, 9)}"]
    blocks.append(("diff-cmp", [
        "printf '%s\\n' " + " ".join(f"'{x}'" for x in d1) + " > d1",
        "printf '%s\\n' " + " ".join(f"'{x}'" for x in d2) + " > d2",
        'diff d1 d2; echo "diff=$?"',
        'cmp d1 d2; echo "cmp=$?"',
        "diff d1 d1 && echo diff-same"]))

    # expr with seeded operands
    a, b = r.randint(1, 20), r.randint(1, 9)
    ew = r.choice(["hello", "world", "pi", "xyz"])
    blocks.append(("expr", [
        f"expr {a} + {b}; expr {a} \\* {b}; expr length \"{ew}\"; expr {a * b} / {b}"]))

    # basename / dirname with seeded paths
    bp = r.choice(["/usr/bin/prog.sh", "/opt/tool.bin", "/a/b/c"])
    blocks.append(("basename-dirname", [
        f"basename {bp} .sh; basename /a/b/; dirname {bp}/d.txt"]))

    # test / [ and true / false with seeded numbers
    x, y = r.randint(0, 9), r.randint(0, 9)
    blocks.append(("test", [
        f"[ {x} -gt {y} ]; echo \"gt=$?\"; mkdir -p tdir; [ -d tdir ] && echo dir-yes; "
        "[ ! -e nofile ] && echo no-nofile",
        "true && echo t-yes; false || echo f-no"]))

    # find over a seeded tree
    fsub = r.sample(["x", "y", "z"], 2)
    blocks.append(("find", [
        "mkdir -p find/a/b find/c; touch find/top find/a/x find/a/b/" + fsub[0]
        + " find/c/" + fsub[1],
        "find find -type f | sort",
        "find find -name " + fsub[0] + " | sort"]))

    # xargs with a seeded width
    nx = r.choice([2, 3])
    blocks.append(("xargs", [
        f"printf '%s\\n' 1 2 3 4 5 6 | xargs -n{nx} echo",
        "echo a b c | xargs echo X"]))

    # ln -s, readlink, realpath with seeded names
    blocks.append(("ln", [
        "printf 'L\\n' > lnsrc.txt; ln -s lnsrc.txt lnk; readlink lnk; realpath lnk"]))

    # cp -r, mv, rm -r
    blocks.append(("cp-mv-rm", [
        "mkdir -p cm/src; touch cm/src/1 cm/src/2; cp -r cm cmcopy; "
        "diff -r cm cmcopy && echo cp-ok",
        "mv cm/src/1 cm/src/one; test -f cm/src/one && echo mv-ok",
        "rm -rf cmcopy; test ! -e cmcopy && echo rm-ok"]))

    # chmod, stat with a seeded mode
    mode = r.choice(["640", "600", "755"])
    blocks.append(("chmod-stat", [
        f"printf 's\\n' > cs.txt; chmod {mode} cs.txt; "
        "stat -c '%a %F %s' cs.txt; stat -c '%s %a %F' cs.txt"]))

    # env
    blocks.append(("env", ["env | sort"]))

    # nested functions
    fa = r.choice(["go", "run", "exec"])
    blocks.append(("funcs", [
        f'outer() {{ inner() {{ echo "inner $1"; }}; inner {fa}; echo "outer end"; }}; outer {fa}']))

    # here-documents (quoted and expanding)
    hl = [f"h{i}" for i in range(r.randint(2, 3))]
    hv = r.randint(1, 9)
    blocks.append(("heredoc", [
        "cat <<'EOT'\n" + "\n".join(hl) + "\nEOT",
        f"v=$(( {hv} + 3 )); cat <<EOT\nsum=$v\nEOT"]))

    # case over seeded words
    cw = r.sample(["a", "b", "zz", "qq"], 3)
    blocks.append(("case", [
        "for k in " + " ".join(cw)
        + "; do case $k in a) echo case-a;; b) echo case-b;; *) echo case-other;; esac; done"]))

    r.shuffle(blocks)
    L = ["set -u", "cd /scratch", "trap 'echo trap-exit' EXIT"]
    for name, lines in blocks:
        L.append(f"echo '== {name}'")
        L.extend(lines)
    return "\n".join(L) + "\n"


@milestone
def busybox_applets():
    """busybox runs a seeded script over 40+ applets and prints what Linux prints."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    script = applet_script(seed)
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/busybox", S_IFREG | 0o755, (REF / "busybox").read_bytes(), None),
             *[(f"bin/{a}", S_IFLNK | 0o777, b"busybox", None) for a in BUSYBOX_APPLET_LINKS],
             ("test.sh", S_IFREG | 0o755, script.encode(), None)]
    init = build_program("exec_sh.c")
    ref = qemu("ref", initramfs(init, extra), 180)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 180, kernel=kernel)

    def body(t):
        m = re.search(r"@@script\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, 'trap-exit'), "Linux ran the script (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "busybox applets output matches Linux byte for byte",
             f"--- script\n{script}\n--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def inet_program(seed):
    """A seeded C program using real glibc sockets over 127.0.0.1: a TCP echo,
    a bulk cross-process transfer with chunked partial reads and an FNV-1a
    checksum, error paths (ECONNREFUSED/EADDRINUSE/EPIPE), poll readiness before
    accept and after the peer closes, and UDP datagram-boundary preservation.
    Prints only stable values (labels, fixed ports, counts, checksums) — no
    heap addresses, no times, no pids."""
    import random
    r = random.Random(seed)
    port = 21000 + seed % 1000
    uport = port + 1          # UDP receiver
    usend = port + 2          # UDP sender (fixed port so recvfrom can print it)
    eport = port + 3          # ECONNREFUSED target (nothing bound)
    pport = port + 5          # EPIPE / poll-after-close pair
    bport = port + 6          # bulk transfer listener
    bulk = r.randint(100_000, 2_000_000)
    chunk = r.choice([3, 17, 131, 997, 1313, 4093])
    nudp = r.randint(3, 8)
    udpsizes = [r.randint(1, 300) for _ in range(nudp)]
    payload = " ".join(r.choice(["alpha", "beta", "gamma", "delta", "echo"]) for _ in range(r.randint(3, 8)))
    n = r.randint(2, 5)
    return f'''
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <errno.h>
#include <signal.h>
#include <poll.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <sys/ioctl.h>
#include <net/if.h>
#include <netinet/in.h>
#include <arpa/inet.h>
static void die(const char *m) {{ perror(m); exit(1); }}
static void lo_up(void) {{
  int d = socket(AF_INET, SOCK_DGRAM, 0);
  if (d < 0) die("lo-socket");
  struct ifreq ifr; memset(&ifr, 0, sizeof ifr);
  strcpy(ifr.ifr_name, "lo");
  if (ioctl(d, SIOCGIFFLAGS, &ifr) < 0) die("SIOCGIFFLAGS");
  ifr.ifr_flags |= IFF_UP;
  if (ioctl(d, SIOCSIFFLAGS, &ifr) < 0) die("SIOCSIFFLAGS");
  close(d);
}}
static struct sockaddr_in addr(int p) {{
  struct sockaddr_in a; memset(&a, 0, sizeof a);
  a.sin_family = AF_INET; a.sin_port = htons(p);
  a.sin_addr.s_addr = inet_addr("127.0.0.1");
  return a;
}}
static const char *eno(int e) {{
  switch (e) {{
    case ECONNREFUSED: return "ECONNREFUSED";
    case EADDRINUSE: return "EADDRINUSE";
    case EPIPE: return "EPIPE";
    default: return "OTHER";
  }}
}}
static unsigned long long fnv_upd(unsigned long long h, const unsigned char *p, size_t n) {{
  for (size_t i = 0; i < n; i++) {{ h ^= p[i]; h *= 1099511628211ULL; }}
  return h;
}}
int main(void) {{
  char buf[512];
  lo_up();
  signal(SIGPIPE, SIG_IGN);
  struct sockaddr_in a = addr({port}), u = addr({uport}), us = addr({usend});

  /* --- TCP echo (small messages, both directions) --- */
  int ls = socket(AF_INET, SOCK_STREAM, 0);
  if (ls < 0) die("socket");
  if (bind(ls, (struct sockaddr *)&a, sizeof a) < 0) die("bind");
  if (listen(ls, 1) < 0) die("listen");
  int cs = socket(AF_INET, SOCK_STREAM, 0);
  if (connect(cs, (struct sockaddr *)&a, sizeof a) < 0) die("connect");
  int as = accept(ls, 0, 0);
  if (as < 0) die("accept");
  printf("A tcp established\\n");
  for (int i = 0; i < {n}; i++) {{
    char msg[64];
    int m = snprintf(msg, sizeof msg, "msg%d:{payload}", i);
    if (write(cs, msg, m) != m) die("write");
    int k = read(as, buf, m);
    if (k != m) die("read-server");
    buf[m] = 0;
    printf("B s<-c %s\\n", buf);
    if (write(as, msg, m) != m) die("write2");
    k = read(cs, buf, m);
    if (k != m) die("read-client");
    buf[m] = 0;
    printf("C c<-s %s\\n", buf);
  }}
  struct sockaddr_in sa; socklen_t sl = sizeof sa;
  if (getsockname(as, (struct sockaddr *)&sa, &sl) < 0) die("getsockname");
  printf("D local %s %d\\n", inet_ntoa(sa.sin_addr), ntohs(sa.sin_port));
  if (getpeername(cs, (struct sockaddr *)&sa, &sl) < 0) die("getpeername");
  printf("E peer %s %d\\n", inet_ntoa(sa.sin_addr), ntohs(sa.sin_port));
  shutdown(cs, SHUT_RDWR); close(cs); close(as); close(ls);
  printf("F tcp closed\\n");

  /* --- Bulk transfer across processes: child writes, parent reads in chunks --- */
  size_t bsz = {bulk};
  unsigned char *bulkbuf = malloc(bsz);
  if (!bulkbuf) die("malloc");
  unsigned long lcg = 12345ul + {seed};
  for (size_t i = 0; i < bsz; i++) {{ lcg = lcg * 1664525ul + 1013904223ul; bulkbuf[i] = (unsigned char)(lcg >> 24); }}
  int bl = socket(AF_INET, SOCK_STREAM, 0);
  if (bl < 0) die("bulk-listen");
  struct sockaddr_in ba = addr({bport});
  if (bind(bl, (struct sockaddr *)&ba, sizeof ba) < 0) die("bulk-bind");
  if (listen(bl, 1) < 0) die("bulk-listen2");
  int bc = socket(AF_INET, SOCK_STREAM, 0);
  if (connect(bc, (struct sockaddr *)&ba, sizeof ba) < 0) die("bulk-connect");
  struct pollfd pf = {{ .fd = bl, .events = POLLIN }};
  int pr = poll(&pf, 1, 5000);
  if (pr <= 0) die("poll-listen");
  printf("P1 listen revents %d\\n", pf.revents);
  int bs = accept(bl, 0, 0);
  if (bs < 0) die("bulk-accept");
  pid_t bp = fork();
  if (bp == 0) {{
    size_t off = 0;
    while (off < bsz) {{
      ssize_t w = write(bc, bulkbuf + off, bsz - off);
      if (w <= 0) {{ if (w < 0 && errno == EINTR) continue; die("bulk-write"); }}
      off += (size_t)w;
    }}
    close(bc);
    _exit(0);
  }}
  close(bc);
  unsigned char *chunkbuf = malloc({chunk});
  if (!chunkbuf) die("malloc2");
  size_t total = 0; unsigned long long h = 1469598103934665603ULL;
  printf("BULKSIZE %zu chunk %d\\n", bsz, {chunk});
  while (total < bsz) {{
    size_t want = bsz - total; if (want > {chunk}) want = {chunk};
    ssize_t k = read(bs, chunkbuf, want);
    if (k == 0) break;
    if (k < 0) {{ if (errno == EINTR) continue; die("bulk-read"); }}
    total += (size_t)k;
    h = fnv_upd(h, chunkbuf, (size_t)k);
  }}
  printf("BULK total %zu fnv %016llx\\n", total, h);
  int bst = 0;
  if (bp > 0) waitpid(bp, &bst, 0);
  printf("BULKCHILD status %d\\n", bst);
  close(bs); close(bl); free(bulkbuf); free(chunkbuf);

  /* --- Errors --- */
  int ec = socket(AF_INET, SOCK_STREAM, 0);
  struct sockaddr_in ea = addr({eport});
  if (connect(ec, (struct sockaddr *)&ea, sizeof ea) < 0)
    printf("X refused %s\\n", eno(errno));
  else printf("X refused none\\n");
  close(ec);
  int d1 = socket(AF_INET, SOCK_STREAM, 0);
  if (bind(d1, (struct sockaddr *)&a, sizeof a) < 0) die("inuse-bind1");
  int d2 = socket(AF_INET, SOCK_STREAM, 0);
  if (bind(d2, (struct sockaddr *)&a, sizeof a) < 0)
    printf("X inuse %s\\n", eno(errno));
  else printf("X inuse none\\n");
  close(d1); close(d2);
  int pl = socket(AF_INET, SOCK_STREAM, 0);
  struct sockaddr_in pa = addr({pport});
  if (bind(pl, (struct sockaddr *)&pa, sizeof pa) < 0) die("pipe-bind");
  if (listen(pl, 1) < 0) die("pipe-listen");
  int pc = socket(AF_INET, SOCK_STREAM, 0);
  if (connect(pc, (struct sockaddr *)&pa, sizeof pa) < 0) die("pipe-connect");
  int ps = accept(pl, 0, 0);
  if (ps < 0) die("pipe-accept");
  close(ps);
  char t8;
  while (read(pc, &t8, 1) > 0) {{}}
  ssize_t w1 = write(pc, "x", 1);
  struct pollfd p3 = {{ .fd = pc, .events = POLLIN | POLLERR }};
  poll(&p3, 1, 1000);
  ssize_t w2 = write(pc, "y", 1);
  printf("X epipe %s\\n", w2 < 0 ? eno(errno) : (w1 < 0 ? eno(errno) : "none"));
  struct pollfd pf2 = {{ .fd = pc, .events = POLLIN }};
  pr = poll(&pf2, 1, 5000);
  printf("P2 closed revents %d\\n", pr > 0 ? pf2.revents : -1);
  close(pc); close(pl);

  /* --- UDP: message boundaries + sender port via recvfrom --- */
  int ur = socket(AF_INET, SOCK_DGRAM, 0);
  if (ur < 0) die("udp-recv");
  if (bind(ur, (struct sockaddr *)&u, sizeof u) < 0) die("udp-bind");
  int usd = socket(AF_INET, SOCK_DGRAM, 0);
  if (usd < 0) die("udp-send");
  if (bind(usd, (struct sockaddr *)&us, sizeof us) < 0) die("udp-send-bind");
  for (int i = 0; i < {nudp}; i++) {{
    char dg[300];
    int m = snprintf(dg, sizeof dg, "d%02d:{payload}", i);
    if (m > {max(udpsizes)}) m = {max(udpsizes)};
    if (sendto(usd, dg, m, 0, (struct sockaddr *)&u, sizeof u) < 0) die("udp-sendto");
  }}
  for (int i = 0; i < {nudp}; i++) {{
    ssize_t k = recv(ur, buf, sizeof buf, 0);
    if (k < 0) die("udp-recvfrom");
    buf[k] = 0;
    printf("U %d %s\\n", (int)k, buf);
  }}
  char dg2[64];
  int m2 = snprintf(dg2, sizeof dg2, "src:{payload}");
  if (sendto(usd, dg2, m2, 0, (struct sockaddr *)&u, sizeof u) < 0) die("udp-sendto2");
  struct sockaddr_in from; socklen_t fl = sizeof from;
  ssize_t k = recvfrom(ur, buf, sizeof buf, 0, (struct sockaddr *)&from, &fl);
  if (k < 0) die("udp-recvfrom3");
  buf[k] = 0;
  printf("S sender %s %d\\n", inet_ntoa(from.sin_addr), ntohs(from.sin_port));
  close(usd); close(ur);
  printf("H done\\n");
  return 0;
}}
'''


@milestone

def inet_loopback():
    """A seeded glibc program doing TCP and UDP over 127.0.0.1 prints what
    Linux prints, byte for byte."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = inet_program(seed)
    prog = TMP / "inet-prog"
    subprocess.run([cc(), "-static", "-O1", "-x", "c", "-o", str(prog), "-"], input=src, text=True, check=True)
    init = build_program("exec_prog_inet.c")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None)]
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, 'H done'), "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "inet loopback output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]



BUSYBOX_APPLET_LINKS = sorted(set(BUSYBOX_APPLETS + [
    "awk", "cut", "find", "xargs", "uniq", "tail", "od", "md5sum", "sha256sum",
    "gzip", "gunzip", "tar", "diff", "cmp", "expr", "basename", "dirname",
    "ln", "cp", "mv", "rm", "chmod", "stat", "readlink", "realpath", "env",
    "true", "false", "test"]))


def libc_dynamic_program(seed):
    """A dynamically linked C program generated from the seed: stdio, bulk
    malloc/realloc with checksums, bulk file I/O with partial reads and an
    EOF read, dlopen of libm + cos(), a dlopen failure path, atexit and a
    seed-derived exit code. Only stable values are printed."""
    import random
    r = random.Random(seed)
    n_bulk = r.randint(2048, 8192)
    chunk = r.randint(7, 64)
    ints = [r.randint(-1000, 1000) for _ in range(3)]
    dbl = round(r.uniform(-10, 10), 6)
    exit_code = r.randint(0, 250)
    return f'''#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dlfcn.h>

static void fin(void) {{ printf("atexit fired\\n"); }}

int main(void) {{
    atexit(fin);
    printf("A ints %d %d %d\\n", {ints[0]}, {ints[1]}, {ints[2]});
    printf("B dbl %.6f\\n", {dbl});
    {{ /* bulk malloc/realloc with checksums */
        unsigned st = {seed & 0xffffffff}u;
        size_t n = {n_bulk};
        unsigned char *b = malloc(n);
        if (!b) {{ printf("C malloc-failed\\n"); return 90; }}
        unsigned long long sum = 0;
        for (size_t i = 0; i < n; i++) {{
            st = st * 1103515245u + 12345u;
            b[i] = (unsigned char)(st >> 16);
            sum += b[i];
        }}
        size_t n2 = n * 2;
        unsigned char *b2 = realloc(b, n2);
        if (!b2) {{ printf("C realloc-failed\\n"); return 91; }}
        for (size_t i = n; i < n2; i++) {{
            st = st * 1103515245u + 12345u;
            b2[i] = (unsigned char)(st >> 8);
            sum += b2[i];
        }}
        free(b2);
        printf("C bulk sum=%llu n=%zu n2=%zu\\n", sum, n, n2);
    }}
    {{ /* bulk file I/O, partial reads, read past EOF */
        unsigned st = {(seed >> 8) & 0xffffffff}u;
        size_t n = {n_bulk};
        FILE *f = fopen("/scratch/libc-dyn.dat", "w");
        if (!f) {{ printf("D fopen-w-failed\\n"); return 92; }}
        unsigned char buf[{chunk}];
        size_t written = 0;
        while (written < n) {{
            size_t k = n - written < {chunk} ? n - written : {chunk};
            for (size_t i = 0; i < k; i++) {{
                st = st * 1103515245u + 12345u;
                buf[i] = (unsigned char)(st >> 20);
            }}
            if (fwrite(buf, 1, k, f) != k) {{ printf("D fwrite-short\\n"); return 93; }}
            written += k;
        }}
        fclose(f);
        f = fopen("/scratch/libc-dyn.dat", "r");
        if (!f) {{ printf("D fopen-r-failed\\n"); return 94; }}
        unsigned long long sum = 0;
        size_t got = 0;
        while (got < n) {{
            size_t k = fread(buf, 1, {chunk}, f);
            if (k == 0) break;
            for (size_t i = 0; i < k; i++) sum += buf[i];
            got += k;
        }}
        int eof = fgetc(f);
        printf("D file sum=%llu got=%zu eof=%d\\n", sum, got, eof);
        fseek(f, 0, SEEK_SET);
        int c = fgetc(f);
        printf("D rewind first=%d\\n", c);
        fclose(f);
    }}
    {{ /* dlopen libm, call cos; then a dlopen failure path */
        void *h = dlopen("libm.so.6", RTLD_NOW);
        if (!h) {{ printf("E dlopen-failed %s\\n", dlerror()); return 95; }}
        double (*cosf)(double) = (double (*)(double))dlsym(h, "cos");
        if (!cosf) {{ printf("E dlsym-failed\\n"); return 96; }}
        printf("E cos %.17g\\n", cosf({dbl}));
        void *h2 = dlopen("libnope.so.9", RTLD_NOW);
        printf("F dlopen-missing %s\\n", h2 ? "loaded" : "failed");
        if (h2) dlclose(h2);
        dlclose(h);
    }}
    printf("G exit %d\\n", {exit_code});
    return {exit_code};
}}
'''


@milestone

def libc_dynamic():
    """A seeded dynamically linked C program (ld-linux, libc.so.6, libm for
    dlopen) runs on rustkernel and prints what Linux prints, byte for byte."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = libc_dynamic_program(seed)
    prog = TMP / "libc-dyn-prog"
    subprocess.run([cc(), "-O1", "-x", "c", "-o", str(prog), "-"], input=src, text=True, check=True)
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None)]
    # Every library ldd lists (plus libm for dlopen) goes into the initramfs at
    # its real path, so the dynamic loader finds it like on Linux.
    seen = set()
    ldd = subprocess.run(["ldd", str(prog)], capture_output=True, text=True).stdout
    paths = []
    for l in ldd.splitlines():
        for tok in l.split():
            if tok.startswith("/"):
                paths.append(tok)
                break
    paths += ["/lib/x86_64-linux-gnu/libm.so.6", "/lib64/libm.so.6"]
    for p in paths:
        q = pathlib.Path(p)
        if p in seen or not q.exists():
            continue
        seen.add(p)
        parts = p.strip("/").split("/")
        for i in range(len(parts) - 1):
            d = "/".join(parts[:i + 1])
            if d not in seen:
                seen.add(d)
                extra.append((d, S_IFDIR | 0o755, None, None))
        extra.append((p, S_IFREG | 0o755, q.read_bytes(), None))
    init = build_program("exec_prog.c")
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    return [(ran(rb, 'G exit', 'atexit fired'), "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "dynamic program output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


@milestone
def pthreads():
    """A seeded static glibc pthreads program (clone threads, TLS, pthread_once,
    barrier, mutex/condvar phases, rwlock, pthread_kill+sigwaitinfo, a detached
    thread) plus v2 contention: a contended mutex/atomic counter, a producer/
    consumer bounded queue, concurrent rwlock readers against a writer (tear
    check), per-thread join values, and 64 batched short-lived threads. Runs on
    rustkernel and prints what Linux prints, byte for byte. Every value is
    stored per thread or accumulated under a lock and printed by main in a
    fixed order, so the output is deterministic regardless of scheduling."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    prog = TMP / "pthreads-prog"
    src = (ROOT / "ref" / "programs" / "pthreads.c").read_text()
    subprocess.run([cc(), "-static", "-pthread", "-O1", "-x", "c", f"-DSEED={seed}",
                    "-o", str(prog), "-"], input=src, text=True, check=True)
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None)]
    init = build_program("exec_prog.c")
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, 'PT-DONE'), "Linux ran the pthreads program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "pthreads program output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def procfs_program(seed):
    """A C source for milestone procfs, generated from the seed. Reads
    /proc/self/* (comm, cmdline, stat state/threads, status Name/Uid/Gid/
    Threads, exe/cwd/fd readlinks, sorted self dir), forks a named child and
    reads /proc/<pid>/comm and its state, then lists /sys. Only stable values
    are printed: no pids, addresses, times or dates."""
    import random
    r = random.Random(seed)
    child_name = r.choice(["pchild", "psleeper", "pworker", "pchildx"])
    nap_ms = 150 + r.randrange(4) * 50
    return f'''#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <dirent.h>
#include <fcntl.h>
#include <signal.h>
#include <sys/prctl.h>
#include <sys/mount.h>
#include <time.h>
#include <sys/wait.h>

#define CHILD_NAME "{child_name}"
#define NAP_MS {nap_ms}

static int cmp_str(const void *a, const void *b) {{
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}}

static void read_small(const char *path, char *out, size_t n) {{
    out[0] = 0;
    int fd = open(path, O_RDONLY);
    if (fd < 0) {{ snprintf(out, n, "<open-failed>"); return; }}
    ssize_t k = read(fd, out, n - 1);
    close(fd);
    if (k < 0) k = 0;
    out[k] = 0;
}}

static void rlink(const char *path, char *out, size_t n) {{
    ssize_t k = readlink(path, out, n - 1);
    if (k < 0) {{ snprintf(out, n, "<readlink-failed>"); return; }}
    out[k] = 0;
}}

int main(void) {{
    char buf[512];
    /* The initramfs has no /proc or /sys mounted; mount them here so the same
     * program works on Linux and rustkernel. The kernel must support mounting
     * procfs and sysfs to pass this milestone. */
    mount("proc", "/proc", "proc", 0, NULL);
    mount("sysfs", "/sys", "sysfs", 0, NULL);
    /* P: /proc/self basics */
    read_small("/proc/self/comm", buf, sizeof buf);
    buf[strcspn(buf, "\\n")] = 0;
    printf("P comm %s\\n", buf);
    read_small("/proc/self/cmdline", buf, sizeof buf);
    for (char *p = buf; *p; p++) if (*p == 0) *p = ' ';
    printf("P cmdline %s\\n", buf);
    read_small("/proc/self/stat", buf, sizeof buf);
    {{ /* state = field after last ')'; threads = field 20 */
        char *sp = strrchr(buf, ')');
        char state = '?', threads = '?';
        if (sp) {{
            sp += 2; /* "S " */
            state = *sp;
            int field = 3; /* state is field 3 */
            for (char *q = sp; *q; q++) {{
                if (*q == ' ') field++;
                if (field == 20 && *q != ' ') {{ threads = *q; break; }}
            }}
        }}
        printf("P stat state=%c threads=%c\\n", state, threads);
    }}
    {{ /* status: Name/Uid/Gid/Threads lines */
        FILE *f = fopen("/proc/self/status", "r");
        if (!f) printf("P status open-failed\\n");
        else {{
            char line[256];
            while (fgets(line, sizeof line, f)) {{
                if (!strncmp(line, "Name:", 5) || !strncmp(line, "Uid:", 4) ||
                    !strncmp(line, "Gid:", 4) || !strncmp(line, "Threads:", 8))
                    fputs(line, stdout);
            }}
            fclose(f);
        }}
    }}
    rlink("/proc/self/exe", buf, sizeof buf); printf("P exe %s\\n", buf);
    rlink("/proc/self/cwd", buf, sizeof buf); printf("P cwd %s\\n", buf);
    rlink("/proc/self/fd/1", buf, sizeof buf); printf("P fd1 %s\\n", buf);
    {{ /* sorted listing of /proc/self */
        DIR *d = opendir("/proc/self");
        if (!d) printf("P selfdir open-failed\\n");
        else {{
            char *names[64]; int n = 0;
            struct dirent *e;
            while ((e = readdir(d)) != NULL && n < 64) names[n++] = strdup(e->d_name);
            closedir(d);
            qsort(names, n, sizeof(char *), cmp_str);
            printf("P selfdir");
            for (int i = 0; i < n; i++) printf(" %s", names[i]);
            printf("\\n");
        }}
    }}
    /* Q: a named child, read through /proc/<pid>. The child signals it is
     * alive on qpipe, then blocks reading qblock (the parent holds no write
     * end, so the read sleeps and yields the CPU) instead of pausing or
     * sleeping, which this cooperative kernel would spin on. The parent reads
     * the child's comm and state, then leaves it blocked; no signals or
     * timers are needed. */
    int qpipe[2], qblock[2];
    if (pipe(qpipe) != 0 || pipe(qblock) != 0) return 96;
    pid_t p = fork();
    if (p == 0) {{
        close(qpipe[0]);
        prctl(PR_SET_NAME, CHILD_NAME, 0, 0, 0);
        char c = 'k';
        ssize_t w = write(qpipe[1], &c, 1);
        (void)w;
        char d;
        for (;;) {{ /* block here until the VM shuts down */
            ssize_t r = read(qblock[0], &d, 1);
            if (r <= 0) break;
        }}
        _exit(0);
    }}
    close(qpipe[1]);
    close(qblock[1]); /* parent holds no write end: the child's read stays blocked */
    {{ char c; ssize_t n = read(qpipe[0], &c, 1); (void)n; }}
    close(qpipe[0]);
    close(qblock[0]);
    char path[64];
    snprintf(path, sizeof path, "/proc/%d/comm", (int)p);
    read_small(path, buf, sizeof buf);
    buf[strcspn(buf, "\\n")] = 0;
    printf("Q childcomm %s\\n", buf);
    snprintf(path, sizeof path, "/proc/%d/stat", (int)p);
    /* Poll the child's state until it is observably S (it blocks almost at
     * once, so this settles in a couple of reads) for deterministic output. */
    char cstate = '?';
    for (int tries = 0; tries < 400; tries++) {{
        read_small(path, buf, sizeof buf);
        char *sp = strrchr(buf, ')');
        cstate = sp ? *(sp + 2) : '?';
        if (cstate == 'S') break;
    }}
    printf("Q childstate %c\\n", cstate);
    /* R: /sys basics */
    {{
        DIR *d = opendir("/sys");
        if (!d) printf("R sysdir open-failed\\n");
        else {{
            char *names[32]; int n = 0;
            struct dirent *e;
            while ((e = readdir(d)) != NULL && n < 32) names[n++] = strdup(e->d_name);
            closedir(d);
            qsort(names, n, sizeof(char *), cmp_str);
            printf("R sysdir");
            for (int i = 0; i < n; i++) printf(" %s", names[i]);
            printf("\\n");
        }}
    }}
    /* PS: busybox ps -o comm over the live process table (task check-procfs-ps).
     * Kernel worker thread names vary between runs, so the program captures the
     * ps output through a pipe and prints only the stable entries (init, prog,
     * ps), sorted. Flush the parent's stdio buffer first so ordering holds. */
    fflush(NULL);
    {{
        int ppipe[2];
        if (pipe(ppipe) != 0) printf("PS-pipe-failed\\n");
        else {{
            pid_t q = fork();
            if (q == 0) {{
                close(ppipe[0]);
                dup2(ppipe[1], 1);
                close(ppipe[1]);
                char *psargv[] = {{"ps", "-o", "comm", 0}};
                execve("/bin/ps", psargv, 0);
                _exit(97);
            }}
            close(ppipe[1]);
            static char pbuf[65536];
            size_t off = 0, c;
            while (off < sizeof pbuf && (c = read(ppipe[0], pbuf + off, sizeof pbuf - off)) > 0)
                off += c;
            close(ppipe[0]);
            pbuf[off] = 0;
            char *names[8];
            int nn = 0;
            char *p = pbuf;
            while (*p) {{
                char *nl = strchr(p, '\\n');
                if (nl) *nl = 0;
                if (strcmp(p, "init") == 0 || strcmp(p, "prog") == 0 || strcmp(p, "ps") == 0) {{
                    if (nn < 8) names[nn++] = p;
                }}
                if (!nl) break;
                p = nl + 1;
            }}
            qsort(names, nn, sizeof(names[0]), cmp_str);
            for (int i = 0; i < nn; i++) printf("PS name %s\\n", names[i]);
            int st;
            if (q > 0) {{ wait4(q, &st, 0, NULL); printf("PS-wait status=%d\\n", st); }}
        }}
    }}
    printf("PS-DONE\\n");
    printf("Z done\\n");
    return 0;
}}
'''


@milestone
def procfs():
    """A seeded glibc-static program reads /proc/self/*, /proc/<pid>/* and /sys,
    then runs busybox ps -o comm over the live process table, and prints what
    Linux prints, byte for byte. The kernel needs procfs and a minimal sysfs
    to pass."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = procfs_program(seed)
    prog = TMP / "proc-prog"
    subprocess.run([cc(), "-static", "-O1", "-x", "c", "-o", str(prog), "-"], input=src, text=True, check=True)
    init = build_program("exec_prog.c")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None),
             ("bin/busybox", S_IFREG | 0o755, (REF / "busybox").read_bytes(), None),
             ("bin/ps", S_IFLNK | 0o777, b"busybox", None),
             ("proc", S_IFDIR | 0o755, None, None),
             ("sys", S_IFDIR | 0o755, None, None)]
    ref = qemu("ref", initramfs(init, extra), 120)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, 'Z done', 'PS-DONE'), "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "procfs output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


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


@milestone
def smp():
    """A seeded static glibc -pthread program run on -smp 4: the affinity
    masks report the real CPU count, barrier-synchronized workers and a
    detached racer produce deterministic per-slot values, and a fork child
    does mmap/munmap churn while the parent waits. rustkernel must print what
    Linux prints, byte for byte."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    prog = TMP / "smp-prog"
    src = (ROOT / "ref" / "programs" / "smp_prog.c").read_text()
    subprocess.run([cc(), "-static", "-pthread", "-O1", "-x", "c", f"-DSEED={seed}",
                    "-o", str(prog), "-"], input=src, text=True, check=True)
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None)]
    init = build_program("exec_prog.c")
    ref = qemu("ref", initramfs(init, extra), 120, smp=4)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", initramfs(init, extra), 120, kernel=kernel, smp=4)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, 'S-DONE'), "Linux ran the smp program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "smp program output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def virtio_blk_ext2_program(seed):
    """A C source for milestone virtio-blk-ext2. Loads the ext4/virtio-blk
    modules from the initramfs (silently, before the compared body), mknods
    /dev/vda, mounts it ext4 at /mnt, runs a seeded write workload (nested
    mkdirs, an indirect-block file, a double-indirect file, an append, a cross
    directory rename, an unlink+rmdir, a truncate, a marker), walks the tree
    printing a stable FNV-1a hash of every file, then syncs and unmounts. Only
    deterministic values are printed."""
    return f'''#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <dirent.h>
#include <sys/stat.h>
#include <sys/mount.h>
#include <sys/syscall.h>
#include <sys/sysmacros.h>
#include <errno.h>

#define SEED {seed}

static unsigned long long fnv(const unsigned char *p, size_t n) {{
    unsigned long long h = 0xcbf29ce484222325ULL;
    for (size_t i = 0; i < n; i++) {{ h ^= p[i]; h *= 0x100000001b3ULL; }}
    return h;
}}

static unsigned long long rs;
static unsigned char rnd(void) {{
    rs = rs * 6364136223846793005ULL + 1442695040888963407ULL;
    return (unsigned char)(rs >> 33);
}}

static int insmod(const char *path) {{
    static unsigned char buf[3 * 1024 * 1024];
    int fd = open(path, O_RDONLY);
    if (fd < 0) return -100000 + fd;
    ssize_t n = read(fd, buf, sizeof buf);
    close(fd);
    if (n < 0) return -200000;
    return (int)syscall(SYS_init_module, buf, n, "");
}}

static int cmp_str(const void *a, const void *b) {{
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}}

static void walk(const char *dir, const char *rel) {{
    DIR *d = opendir(dir);
    if (!d) {{ printf("E %s <opendir>\\n", rel[0] ? rel : "."); return; }}
    struct dirent *e;
    char **names = NULL; size_t nn = 0, cap = 0;
    while ((e = readdir(d))) {{
        if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
        if (nn == cap) {{ cap = cap ? cap * 2 : 16; names = realloc(names, cap * sizeof *names); }}
        names[nn++] = strdup(e->d_name);
    }}
    closedir(d);
    qsort(names, nn, sizeof *names, cmp_str);
    for (size_t i = 0; i < nn; i++) {{
        char path[512], nrel[512];
        snprintf(path, sizeof path, "%s/%s", dir, names[i]);
        if (rel[0]) snprintf(nrel, sizeof nrel, "%s/%s", rel, names[i]);
        else snprintf(nrel, sizeof nrel, "%s", names[i]);
        struct stat st;
        if (stat(path, &st) < 0) {{ printf("E %s <stat %d>\\n", nrel, errno); continue; }}
        if (S_ISDIR(st.st_mode)) {{
            printf("D %s %o %ld\\n", nrel, st.st_mode & 07777, (long)st.st_size);
            walk(path, nrel);
        }} else {{
            unsigned char buf[1 << 20];
            int fd = open(path, O_RDONLY);
            unsigned long long h = 0;
            ssize_t k;
            if (fd >= 0) {{
                while ((k = read(fd, buf, sizeof buf)) > 0) h = fnv(buf, k) ^ (h * 31 + 7);
                close(fd);
            }}
            printf("F %s %o %ld %016llx\\n", nrel, st.st_mode & 07777, (long)st.st_size, h);
        }}
        free(names[i]);
    }}
    free(names);
}}

static int write_file(const char *path, int size) {{
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd < 0) return fd;
    static unsigned char buf[4096];
    int left = size;
    while (left > 0) {{
        int n = left < (int)sizeof buf ? left : (int)sizeof buf;
        for (int i = 0; i < n; i++) buf[i] = rnd();
        ssize_t w = write(fd, buf, n);
        if (w <= 0) {{ close(fd); return -1; }}
        left -= (int)w;
    }}
    close(fd);
    return 0;
}}

int main(void) {{
    mount("proc", "/proc", "proc", 0, NULL);
    const char *mods[] = {{"crc16", "libcrc32c", "crc32c_generic", "mbcache", "jbd2", "ext4", "virtio_blk"}};
    for (int i = 0; i < 7; i++) {{
        char p[64]; snprintf(p, sizeof p, "/lib/%s.ko", mods[i]);
        insmod(p);  /* results are not compared: rustkernel may answer ENOSYS */
    }}
    unlink("/dev/vda");
    mknod("/dev/vda", S_IFBLK | 0600, makedev(254, 0));
    printf("@@prog\\n");
    int mo = mount("/dev/vda", "/mnt", "ext4", 0, NULL);
    printf("mount %d\\n", mo);
    if (mo == 0) {{
        rs = (unsigned long long)SEED * 2862933555777941757ULL + 3037000493ULL;
        walk("/mnt", "");
        /* Unlink the file inside the seeded subdirectory, then rmdir it,
         * before creating anything of our own. */
        DIR *sd = opendir("/mnt");
        char sub[64] = {{0}};
        if (sd) {{
            struct dirent *e;
            while ((e = readdir(sd))) {{
                struct stat st;
                char p[128]; snprintf(p, sizeof p, "/mnt/%s", e->d_name);
                if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..") || stat(p, &st) || !S_ISDIR(st.st_mode))
                    continue;
                if (st.st_nlink > 2) continue;  /* only the seeded subdir has one child */
                snprintf(sub, sizeof sub, "%s", e->d_name);
                break;
            }}
            closedir(sd);
        }}
        if (sub[0]) {{
            char sp[192]; snprintf(sp, sizeof sp, "/mnt/%s", sub);
            DIR *d2 = opendir(sp);
            struct dirent *e2;
            char victim[64] = {{0}};
            while (d2 && (e2 = readdir(d2)))
                if (strcmp(e2->d_name, ".") && strcmp(e2->d_name, "..")) {{ snprintf(victim, sizeof victim, "%s", e2->d_name); break; }}
            if (d2) closedir(d2);
            if (victim[0]) {{
                char vp[256]; snprintf(vp, sizeof vp, "%s/%s", sp, victim);
                printf("unlink %d\\n", unlink(vp));
                printf("rmdir %d\\n", rmdir(sp));
            }}
        }}
        /* Seeded sizes: one file over 12 blocks (single indirect), one over
         * 268 blocks (double indirect at 1 KiB blocks). */
        int sz_ind = 12 * 1024 + 1 + (rnd() << 8 | rnd());
        int sz_big = 269 * 1024 + (rnd() << 8 | rnd());
        printf("mkdir w1 %d\\n", mkdir("/mnt/w1", 0755));
        printf("mkdir w1/w2 %d\\n", mkdir("/mnt/w1/w2", 0755));
        printf("mkdir w1/w2/w3 %d\\n", mkdir("/mnt/w1/w2/w3", 0755));
        printf("write indirect %d (%d bytes)\\n", write_file("/mnt/w1/indirect.bin", sz_ind), sz_ind);
        printf("write big %d (%d bytes)\\n", write_file("/mnt/w1/big.bin", sz_big), sz_big);
        int fa = open("/mnt/alpha.txt", O_WRONLY | O_APPEND);
        static unsigned char ap[512];
        for (int i = 0; i < 512; i++) ap[i] = rnd();
        printf("append %d\\n", fa >= 0 && write(fa, ap, sizeof ap) == 512 ? 0 : -1);
        if (fa >= 0) close(fa);
        printf("rename %d\\n", rename("/mnt/gamma.dat", "/mnt/w1/w2/renamed.log"));
        printf("truncate %d\\n", truncate("/mnt/beta.bin", 64 + rnd() % 256));
        int fd = open("/mnt/marker", O_WRONLY | O_TRUNC, 0644);
        if (fd >= 0) {{
            char m[64]; int n = snprintf(m, sizeof m, "rustkernel virtio-blk-ext2 seed %d\\n", SEED);
            write(fd, m, n); close(fd);
        }}
        printf("marker-write %d\\n", fd);
        int fd2 = open("/mnt/marker", O_RDONLY);
        char rb[128]; ssize_t k = fd2 >= 0 ? read(fd2, rb, sizeof rb - 1) : -1;
        if (fd2 >= 0) {{ rb[k > 0 ? k : 0] = 0; close(fd2); }} else rb[0] = 0;
        printf("marker-read %s\\n", rb);
        walk("/mnt", "");
        sync();
        printf("umount %d\\n", umount("/mnt"));
    }}
    printf("Z done\\n");
    printf("@@done\\n");
    return 0;
}}
'''


@milestone
def virtio_blk_ext2():
    """A seeded ext2 image (1 KiB blocks) on a virtio-blk disk: the kernel
    loads the ext4 and virtio-blk modules, mounts the image, runs a seeded
    write workload (nested mkdirs, single- and double-indirect files, append,
    cross-directory rename, unlink+rmdir, truncate, marker) and reproduces
    Linux's tree walks byte for byte. After each VM exits the harness parses
    both disk images and compares the resulting trees. Needs init_module,
    mknod, virtio-blk and ext4 mount support."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = virtio_blk_ext2_program(seed)
    prog = TMP / "vbe-prog"
    subprocess.run([cc(), "-static", "-O1", "-x", "c", "-o", str(prog), "-"],
                   input=src, text=True, check=True)
    init = build_program("exec_prog.c")
    mods = ROOT / "scripts" / "checks" / "ext2mods"
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/prog", S_IFREG | 0o755, prog.read_bytes(), None),
             ("lib", S_IFDIR | 0o755, None, None),
             ("mnt", S_IFDIR | 0o755, None, None),
             ("dev", S_IFDIR | 0o755, None, None)]
    for m in ["crc16", "libcrc32c", "crc32c_generic", "mbcache", "jbd2", "ext4", "virtio_blk"]:
        extra.append((f"lib/{m}.ko", S_IFREG | 0o644, (mods / f"{m}.ko").read_bytes(), None))
    ir = initramfs(init, extra)
    disk = TMP / f"vbe-{seed}.img"
    ext2fs.mkfs(str(disk), seed)
    disk_ref = TMP / f"vbe-{seed}-ref.img"
    disk_cand = TMP / f"vbe-{seed}-cand.img"
    shutil.copyfile(disk, disk_ref)
    shutil.copyfile(disk, disk_cand)
    ref = qemu("ref", ir, 180, drive=str(disk_ref))
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", ir, 180, kernel=kernel, drive=str(disk_cand))

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    ref_tree = ext2fs.tree(str(disk_ref))
    cand_tree = ext2fs.tree(str(disk_cand))
    return [(rb is not None and "Z done" in rb, "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "virtio-blk ext2 output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}"),
            (ref_tree and ref_tree == cand_tree, "disk images match after the guest writes (name, mode, size, content hash)",
             f"--- ref disk\n{ref_tree}\n--- cand disk\n{cand_tree}")]


def python_script(seed):
    """A Python source for milestone python, generated from the seed: ints,
    floats, dicts, classes, exceptions, json, re, os.listdir, a subprocess of
    busybox and threading. Only deterministic values are printed (everything
    that could vary — dict order, thread order, hash order — is sorted)."""
    import random
    r = random.Random(seed)
    n_int = r.randint(8, 20)
    n_float = r.randint(6, 14)
    n_dict = r.randint(4, 9)
    n_files = r.randint(3, 6)
    n_seq = r.randint(5, 25)
    n_threads = r.randint(3, 6)
    words = ["alpha", "beta", "gamma", "delta", "rustkernel", "python", "kernel", "x"]
    names = r.sample(words, min(len(words), r.randint(4, 6)))
    pat = r.choice([r"[a-z]+", r"\w+\d*", r"(alpha|beta|gamma)", r"[aeiou]{2,}"])
    text = " ".join(r.choice(words) + (str(r.randrange(100)) if r.randrange(2) else "") for _ in range(r.randint(6, 12)))
    cls_a = r.choice(["Circle", "Square", "Rect"])
    cls_b = r.choice(["Square", "Rect", "Circle"])
    return f'''import json, os, random, re, subprocess, threading

SEED = {seed}
R = random.Random(SEED)

# --- ints
ns = [R.randint(-1000000, 1000000) for _ in range({n_int})]
print("ints", sum(ns), min(ns), max(ns))
print("squares", sorted(x * x for x in ns)[:8])
print("mod", [x % {r.randint(2, 97)} for x in ns])

# --- floats
fs = [R.uniform(-100, 100) for _ in range({n_float})]
print("floats", " ".join("{{:.6f}}".format(x) for x in sorted(fs)))
print("fsum", repr(round(sum(fs), 6)))
print("fdiv", repr(fs[0] / fs[1] if abs(fs[1]) > 1e-9 else 0.0))

# --- dicts + json
d = {{}}
for k in {names!r}:
    d[k] = {{"n": R.randint(0, 10 ** 6), "l": [R.randrange(100) for _ in range(3)]}}
print("json", json.dumps(d, sort_keys=True))
print("dictsorted", sorted(d.items(), key=lambda kv: kv[0]))

# --- classes
class Shape:
    kind = "shape"
    def area(self):
        return 0.0
    def name(self):
        return self.kind

class Circle(Shape):
    kind = "circle"
    def __init__(self, w, h):
        self.rad = w
    def area(self):
        return 3.141592653589793 * self.rad * self.rad

class Square(Shape):
    kind = "square"
    def __init__(self, w, h):
        self.side = w
    def area(self):
        return float(self.side * self.side)

class Rect(Shape):
    kind = "rect"
    def __init__(self, w, h):
        self.w, self.h = w, h
    def area(self):
        return float(self.w * self.h)

shapes = [{cls_a}({r.randint(1, 50)}, {r.randint(1, 50)}), {cls_b}({r.randint(1, 50)}, {r.randint(1, 50)})]
print("classes", [(s.name(), round(s.area(), 6)) for s in shapes])
print("subclass", issubclass({cls_a}, Shape), isinstance(shapes[0], Shape))

# --- exceptions
class AppError(Exception):
    pass

try:
    try:
        raise AppError("inner {r.randrange(100)}")
    except AppError as e:
        raise ValueError(str(e)) from e
except ValueError as e:
    print("exc", type(e).__name__, str(e))
finally:
    print("fin", "ran")
try:
    int("notanint{r.randrange(10)}")
except ValueError as e:
    print("exc2", type(e).__name__)

# --- re
matches = re.findall({pat!r}, {text!r})
print("re", matches)
print("resub", re.sub({pat!r}, "X", {text!r}))

# --- os
os.makedirs("/scratch/pywork", exist_ok=True)
for i in range({n_files}):
    p = f"/scratch/pywork/f{{i}}.dat"
    with open(p, "wb") as f:
        f.write(bytes([R.randrange(256) for _ in range(R.randint(1, 200))]))
    os.chmod(p, 0o644)
print("listdir", sorted(os.listdir("/scratch/pywork")))
st = os.stat("/scratch/pywork/f0.dat")
print("stat", st.st_size > 0, st.st_mode & 0o777 == 0o644)

# --- subprocess of busybox
r1 = subprocess.run(["/bin/busybox", "seq", "1", "{n_seq}"], capture_output=True, text=True)
print("sub-seq", r1.stdout, r1.returncode)
r2 = subprocess.run(["/bin/sh", "-c", f"echo {{' '.join({names!r})}} | tr a-z A-Z"],
                    capture_output=True, text=True)
print("sub-sh", r2.stdout.strip(), r2.returncode)

# --- threading
lock = threading.Lock()
results = []

def worker(i):
    wr = random.Random(SEED * 1000 + i)
    acc = sum(wr.randrange(1000) for _ in range(200))
    with lock:
        results.append((i, acc))

ths = [threading.Thread(target=worker, args=(i,)) for i in range({n_threads})]
for t in ths:
    t.start()
for t in ths:
    t.join()
print("threads", sorted(results))
print("PYOK", SEED)
'''


def python_tree():
    """[(path, mode, data, dev)] for every file under $RK_REF/python, packed
    as /py in the guest initramfs (symlinks keep their target as data)."""
    root = REF / "python"
    entries = [("py", S_IFDIR | 0o755, None, None)]
    for p in sorted(root.rglob("*")):
        rel = f"py/{p.relative_to(root)}"
        st = p.lstat()
        import stat as _stat
        if _stat.S_ISLNK(st.st_mode):
            entries.append((rel, S_IFLNK | 0o777, os.readlink(p).encode(), None))
        elif _stat.S_ISDIR(st.st_mode):
            entries.append((rel, S_IFDIR | 0o755, None, None))
        else:
            entries.append((rel, S_IFREG | (st.st_mode & 0o777), p.read_bytes(), None))
    return entries


@milestone
def python():
    """A pinned static-ish Python userland (from the image's /opt/ref/python,
    plus its glibc runtime pieces) runs a seeded generated script — ints,
    floats, dicts, classes, exceptions, json, re, os.listdir, a busybox
    subprocess and threading — and must print what Linux prints, byte for
    byte. Needs execve of a dynamic ELF (PT_INTERP), fork, threads/futex and
    everything the script's syscalls touch."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    script = python_script(seed)
    wrapper = ("#!/bin/sh\n"
               "export PYTHONHASHSEED=0\n"
               "export PYTHONDONTWRITEBYTECODE=1\n"
               "exec /py/bin/python3.11 /gen.py\n")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/busybox", S_IFREG | 0o755, (REF / "busybox").read_bytes(), None),
             ("bin/sh", S_IFLNK | 0o777, b"busybox", None),
             *[(f"bin/{a}", S_IFLNK | 0o777, b"busybox", None)
               for a in ["tr", "echo", "cat", "seq", "head", "wc"]],
             ("bin/prog", S_IFREG | 0o755, wrapper.encode(), None),
             ("gen.py", S_IFREG | 0o644, script.encode(), None),
             ("lib64", S_IFDIR | 0o755, None, None),
             ("lib64/ld-linux-x86-64.so.2", S_IFREG | 0o755,
              (REF / "pylibs" / "ld-linux-x86-64.so.2").read_bytes(), None),
             ("lib", S_IFDIR | 0o755, None, None),
             ("lib/x86_64-linux-gnu", S_IFDIR | 0o755, None, None)]
    for lib in ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "libutil.so.1"]:
        extra.append((f"lib/x86_64-linux-gnu/{lib}", S_IFREG | 0o755,
                      (REF / "pylibs" / lib).read_bytes(), None))
    extra += python_tree()
    init = build_program("exec_prog.c")
    ir = initramfs(init, extra)
    ref = qemu("ref", ir, 600)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", ir, 600, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, "PYOK"), "Linux ran the script (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "python output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


def gcc_program(seed):
    """A C source for milestone gcc, generated from the seed: integer LCG
    accumulation, a float series, snprintf and string work. Only deterministic
    values are printed."""
    import random
    r = random.Random(seed)
    n_loop = r.randint(50, 400)
    n_pi = r.randint(20, 200)
    word = r.choice(["rustkernel", "gcc", "static", "kernel", "hello"])
    return f'''#include <stdio.h>
#include <string.h>

int main(void) {{
    unsigned s = {seed & 0x7fffffff}u;
    long acc = 0;
    for (int i = 0; i < {n_loop}; i++) {{
        s = s * 1103515245u + 12345u;
        acc = acc * 31 + (long)(s % 97u);
    }}
    printf("acc %ld\\n", acc);
    double x = 0.0;
    for (int i = 1; i <= {n_pi}; i++) x += 1.0 / ((double)i * (double)i);
    printf("series %.10f\\n", x);
    char buf[64];
    snprintf(buf, sizeof buf, "n=%u mod %d", s, {r.randint(2, 99)});
    puts(buf);
    char w[32];
    strcpy(w, "{word}");
    for (int i = 0; w[i]; i++) w[i] = (w[i] >= 'a' && w[i] <= 'z') ? (char)(w[i] - 32) : w[i];
    printf("up %s len %zu\\n", w, strlen(w));
    printf("GCCOK\\n");
    return 0;
}}
'''


def gcc_tree():
    """[(path, mode, data, dev)] for the staged toolchain under $RK_REF/gcc,
    keeping the absolute paths the gcc driver expects (usr/bin, usr/lib/gcc,
    usr/include, usr/lib/x86_64-linux-gnu); libs/ goes to /lib/x86_64-linux-gnu."""
    root = REF / "gcc"
    entries = []
    import stat as _stat
    for p in sorted(root.rglob("*")):
        rel = str(p.relative_to(root))
        if rel == "libs":
            continue
        st = p.lstat()
        if _stat.S_ISLNK(st.st_mode):
            entries.append((rel, S_IFLNK | 0o777, os.readlink(p).encode(), None))
        elif _stat.S_ISDIR(st.st_mode):
            entries.append((rel, S_IFDIR | 0o755, None, None))
        else:
            entries.append((rel, S_IFREG | (st.st_mode & 0o777), p.read_bytes(), None))
    return entries


@milestone
def gcc():
    """The image's x86-64 gcc toolchain (driver, as, ld, cc1/collect2 tree,
    C headers, libc.a/libm.a and the crt files) packed at their absolute paths
    in the guest: /init's child compiles a seeded C file with gcc -O1 -static,
    runs it and prints its output plus the sha256 of the produced binary.
    Needs execve of dynamic ELFs, fork, wait4 and everything gcc and the
    compiled program call."""
    seed = int(os.environ.get("SWARM_SEED", str(time.time_ns())))
    src = gcc_program(seed)
    wrapper = ("#!/bin/sh\n"
               "export PATH=/usr/bin:/bin\n"
               "cd /scratch\n"
               "gcc -O1 -static -o prog /prog.c || { echo gcc-failed; exit 1; }\n"
               "./prog\n"
               "/bin/busybox sha256sum prog\n")
    extra = [("bin", S_IFDIR | 0o755, None, None),
             ("bin/busybox", S_IFREG | 0o755, (REF / "busybox").read_bytes(), None),
             *[(f"bin/{a}", S_IFLNK | 0o777, b"busybox", None)
               for a in ["sh", "sha256sum", "echo", "cat"]],
             ("bin/prog", S_IFREG | 0o755, wrapper.encode(), None),
             ("prog.c", S_IFREG | 0o644, src.encode(), None),
             ("lib64", S_IFDIR | 0o755, None, None),
             ("lib64/ld-linux-x86-64.so.2", S_IFREG | 0o755,
              (REF / "pylibs" / "ld-linux-x86-64.so.2").read_bytes(), None),
             ("lib", S_IFDIR | 0o755, None, None),
             ("lib/x86_64-linux-gnu", S_IFDIR | 0o755, None, None)]
    for lib in ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "libutil.so.1"]:
        extra.append((f"lib/x86_64-linux-gnu/{lib}", S_IFREG | 0o755,
                      (REF / "pylibs" / lib).read_bytes(), None))
    for p in sorted((REF / "gcc" / "libs").iterdir()):
        extra.append((f"lib/x86_64-linux-gnu/{p.name}", S_IFREG | 0o755, p.read_bytes(), None))
    extra += gcc_tree()
    init = build_program("exec_prog.c")
    ir = initramfs(init, extra)
    ref = qemu("ref", ir, 600)
    kernel, err = build_kernel()
    if kernel is None:
        return [(False, "kernel builds", err)]
    cand = qemu("cand", ir, 600, kernel=kernel)

    def body(t):
        m = re.search(r"@@prog\n(.*?)^@@done", t, re.S | re.M)
        return m.group(1) if m else None
    rb, cb = body(ref), body(cand)
    if os.environ.get("RK_MILESTONE_DUMP"):
        print("--- linux body ---", file=sys.stderr)
        print(rb or "", file=sys.stderr)
    return [(ran(rb, "GCCOK"), "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "gcc output matches Linux byte for byte",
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
