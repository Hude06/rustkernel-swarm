# Updating the check image

The check image (`ghcr.io/hude06/rustkernel-check`, digest pinned in `swarm.yaml`
under `environment.image`) is built from `image/Dockerfile` and is published by the
owner. Agents build it locally to verify their work; they never push it and never
edit the digest themselves.

## What changed for the python milestone

`image/Dockerfile` now fetches a pinned Python userland at build time:

- astral-sh/python-build-standalone, `cpython-3.11.18+20261215`,
  `x86_64-unknown-linux-gnu-install_only.tar.gz`,
- verified by sha256 in the Dockerfile (`PYTHON_SHA256`),
- installed under `/opt/ref/python`,
- the glibc runtime pieces the interpreter needs (`ld-linux-x86-64.so.2`,
  `libc.so.6`, `libm.so.6`, `libpthread.so.0`, `libdl.so.2`, `libutil.so.1`) are
  staged under `/opt/ref/pylibs` so the harness can pack them into the guest
  initramfs,
- `sha256sum`s and a smoke test are appended to `/opt/ref/VERSIONS`.

## Owner steps to publish a new image

1. Build locally (from the repo root):

   ```sh
   docker build -t rustkernel-check:local image/
   ```

2. Sanity-check it:

   ```sh
   docker run --rm rustkernel-check:local sh -c \
     'tail -8 /opt/ref/VERSIONS && /opt/ref/python/bin/python3.11 -c "print(1+1)"'
   ```

3. Tag and push:

   ```sh
   docker tag rustkernel-check:local ghcr.io/hude06/rustkernel-check:latest
   docker push ghcr.io/hude06/rustkernel-check:latest
   ```

4. Read the new digest:

   ```sh
   docker inspect --format='{{index .RepoDigests 0}}' ghcr.io/hude06/rustkernel-check:latest
   # or: docker buildx imagetools inspect ghcr.io/hude06/rustkernel-check:latest
   ```

5. Update the `image:` line in `swarm.yaml` to
   `ghcr.io/hude06/rustkernel-check@sha256:<new-digest>` and commit that change.

Until step 5 lands, checks that need the new userland must be run against the
local build:

```sh
IMG=rustkernel-check:local
docker run --rm -v "$PWD":/work -w /work "$IMG" python3 scripts/checks/rk.py milestone python
```