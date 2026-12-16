import sys, subprocess, importlib.util
sys.path.insert(0,"scripts/checks")
spec = importlib.util.spec_from_file_location("rk", "scripts/checks/rk.py")
rk = importlib.util.module_from_spec(spec); spec.loader.exec_module(rk)
prog = rk.TMP / "pdbg"
subprocess.run([rk.cc(), "-static", "-pthread", "-O1", "-x", "c", "-DSEED=28021", "-o", str(prog), "-"], input=open("pdbg.c").read(), text=True, check=True)
extra = [("bin", rk.S_IFDIR|0o755, None, None), ("bin/prog", rk.S_IFREG|0o755, prog.read_bytes(), None)]
init = rk.build_program("exec_prog.c")
kernel, err = rk.build_kernel()
out = rk.qemu("cand", rk.initramfs(init, extra), 60, kernel=kernel)
sys.stderr.write(out[-2500:])
