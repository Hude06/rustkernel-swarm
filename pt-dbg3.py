import sys, os, subprocess
sys.path.insert(0, "scripts/checks")
os.environ.setdefault("SWARM_SEED","28021")
import importlib.util
spec = importlib.util.spec_from_file_location("rk", "scripts/checks/rk.py")
rk = importlib.util.module_from_spec(spec)
sys.path.insert(0,"scripts/checks"); spec.loader.exec_module(rk)
from pathlib import Path
seed = 28021
prog = rk.TMP / "pthreads-prog"
src = (rk.ROOT / "ref" / "programs" / "pthreads.c").read_text()
subprocess.run([rk.cc(), "-static", "-pthread", "-O1", "-x", "c", f"-DSEED={seed}", "-o", str(prog), "-"], input=src, text=True, check=True)
extra = [("bin", rk.S_IFDIR | 0o755, None, None), ("bin/prog", rk.S_IFREG | 0o755, prog.read_bytes(), None)]
init = rk.build_program("exec_prog.c")
kernel, err = rk.build_kernel()
out = rk.qemu("cand", rk.initramfs(init, extra), 240, kernel=kernel)
sys.stderr.write("=== FULL CAND SERIAL ===\n")
sys.stderr.write(out[-4000:])
