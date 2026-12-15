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
    return [(rb is not None, "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "glibc program output matches Linux byte for byte",
             f"--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]
BUSYBOX_APPLET_LINKS = sorted(set(BUSYBOX_APPLETS + [
    "awk", "cut", "find", "xargs", "uniq", "tail", "od", "md5sum", "sha256sum",
    "gzip", "gunzip", "tar", "diff", "cmp", "expr", "basename", "dirname",
    "ln", "cp", "mv", "rm", "chmod", "stat", "readlink", "realpath", "env",
    "true", "false", "test"]))


def applet_script(seed):
    """A seeded shell script exercising 40+ busybox applets (task check-busybox-applets).

    Every line's output is deterministic on Linux: no dates, pids, addresses or times;
    readdir order is normalized with sort; gzip uses -n (no mtime)."""
    import random
    r = random.Random(seed)
    words = r.sample(["pear", "fig", "kiwi", "mango", "plum", "date", "lime"], 5)
    nums = [r.randint(-99, 99) for _ in range(10)]
    rows = [f"{r.choice(['a', 'b', 'c', 'd'])},{r.randint(0, 99)}" for _ in range(4)]
    L = ["set -u", "cd /scratch", "trap 'echo trap-exit' EXIT",
         "printf '%s\\n' " + " ".join(f"'{w}'" for w in words) + " > fruits.txt",
         "printf '%s\\n' " + " ".join(f"'{x}'" for x in rows) + " > csv.txt",
         # awk
         "awk -F, '{s+=$2} END{print s}' csv.txt",
         "awk '{print NR, $0}' fruits.txt | head -n 3",
         # cut
         "cut -d, -f1 csv.txt | sort",
         # sort -n / -r / -u
         "printf '%s\\n' " + " ".join(str(n) for n in nums) + " | sort -n | tr '\\n' ' '; echo",
         "printf '%s\\n' " + " ".join(str(n) for n in nums) + " | sort -rn | head -n 3",
         "printf '%s\\n' " + " ".join(str(abs(n)) for n in nums) + " | sort -u | tr '\\n' ' '; echo",
         # uniq -c
         "printf '%s\\n' aa aa bb bb bb cc | sort | uniq -c",
         # tail, od
         "tail -n 2 fruits.txt",
         "printf 'AB\\0CD' | od -c",
         # md5sum / sha256sum
         "md5sum csv.txt; sha256sum csv.txt",
         # gzip / gunzip round trip (-n: no timestamp)
         "gzip -n -c csv.txt | gunzip | diff - csv.txt && echo gzip-ok",
         # tar create / list / extract
         "mkdir -p td/sub; touch td/a.txt td/b.txt td/sub/c.txt",
         "tar cf td.tar td; tar tf td.tar | sort",
         "mkdir td2; tar xf td.tar -C td2; diff -r td td2/td && echo tar-ok",
         # diff / cmp
         "printf 'x\\ny\\n' > d1; printf 'x\\ny\\nz\\n' > d2",
         'diff d1 d2; echo "diff=$?"',
         'cmp d1 d2; echo "cmp=$?"',
         "diff d1 d1 && echo diff-same",
         # expr
         "expr 3 + 4; expr 6 \\* 7; expr length \"hello world\"; expr 10 / 3",
         # basename / dirname
         "basename /usr/bin/prog.sh .sh; basename /a/b/; dirname /a/b/c.txt",
         # test / [ and true / false
         "[ 5 -gt 3 ]; echo \"gt=$?\"; [ -d td ] && echo dir-yes; [ ! -e nofile ] && echo no-nofile",
         "true && echo t-yes; false || echo f-no",
         # find
         "mkdir -p find/a/b find/c; touch find/top find/a/x find/a/b/y find/c/z",
         "find find -type f | sort",
         "find find -name y | sort",
         # xargs
         "printf '%s\\n' 1 2 3 4 5 | xargs -n2 echo",
         "echo a b c | xargs echo X",
         # ln -s, readlink, realpath
         "ln -s csv.txt clink; readlink clink; realpath clink",
         # cp -r, mv, rm -r
         "cp -r td tdcopy; diff -r td tdcopy && echo cp-ok",
         "mv csv.txt data.csv; test -f data.csv && echo mv-ok",
         "rm -rf tdcopy; test ! -e tdcopy && echo rm-ok",
         # chmod, stat
         "chmod 640 data.csv; stat -c '%a %F %s' data.csv; stat -c '%s %a %F' fruits.txt",
         # env
         "env | sort",
         # nested functions
         'outer() { inner() { echo "inner $1"; }; inner go; echo "outer end"; }; outer run',
         # here-documents (quoted and expanding)
         "cat <<'EOT'\nline-one\nline-two\nEOT",
         "v=$(( 2 + 3 )); cat <<EOT\nsum=$v\nEOT",
         # case
         "for k in a b zz; do case $k in a) echo case-a;; b) echo case-b;; *) echo case-other;; esac; done"]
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
    return [(rb is not None, "Linux ran the script (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "busybox applets output matches Linux byte for byte",
             f"--- script\n{script}\n--- Linux\n{rb}\n--- rustkernel\n{cb if cb is not None else cand[-1500:]}")]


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
    printf("Z marker %d\\n", {seed & 0xffff});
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
    return [(rb is not None and "Z marker" in rb, "Linux ran the program (harness self-check)", ref[-800:]),
            (cb is not None and cb == rb, "dynamic program output matches Linux byte for byte",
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
