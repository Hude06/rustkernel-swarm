"""Coverage judge (check `coverage`): how many of the 375 x86-64 syscalls in
ref/syscall_64.tbl the parity list reaches, either with a check or as an
explicit exclusion. Reports reference_coverage (0..1) and the syscalls no item
names yet. Runs in the referee's copy, so it reads the frozen swarm.yaml."""
import json
import os
import re

names = []
for line in open("ref/syscall_64.tbl"):
    f = line.split()
    if f and not line.startswith("#") and f[1] != "x32":
        names.append(f[2])

text = open("swarm.yaml").read()
par = text.split("\nparity:", 1)[1] if "\nparity:" in text else ""
par = par.split("\nacceptance:", 1)[0]
listed = set()
for m in re.finditer(r"-\s*\{id:\s*([A-Za-z0-9_.:+-]+)\s*,(.*?)\}\s*$", par, re.M):
    item, rest = m.group(1), m.group(2)
    if "checks:" in rest or "excluded:" in rest:
        listed.add(item)
missing = [n for n in names if n not in listed]
json.dump({"status": "pass",
           "metrics": {"reference_coverage": round((len(names) - len(missing)) / len(names), 4),
                       "syscalls": len(names), "listed": len(names) - len(missing)},
           "uncovered": missing},
          open(os.path.join(os.environ["SWARM_OUT"], "result.json"), "w"), indent=1)
