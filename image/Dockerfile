# rustkernel check image: everything a check needs, offline.
#   - qemu-system-x86_64 (runs both kernels; TCG, no KVM needed)
#   - Rust (pinned) with the x86_64-unknown-none target (builds rustkernel)
#   - an x86-64 C cross/native compiler (builds the protected test programs in ref/)
#   - the reference: Debian's Linux 6.12 kernel and busybox-static, both amd64
# Builds for linux/amd64 and linux/arm64 hosts; the guest is always x86-64.
# BASE: pass an arch-specific digest to build for that arch with the classic builder.
ARG BASE=debian:trixie-slim
FROM ${BASE}

ARG RUST_VERSION=1.85.0
ENV DEBIAN_FRONTEND=noninteractive \
    RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:$PATH \
    RK_REF=/opt/ref

RUN arch=$(dpkg --print-architecture) \
    && dpkg --add-architecture amd64 && apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl python3 qemu-system-x86 xz-utils \
        $( [ "$arch" = "amd64" ] && echo gcc libc6-dev || echo gcc-x86-64-linux-gnu libc6-dev-amd64-cross ) \
    && mkdir -p /tmp/debs "$RK_REF" && cd /tmp/debs \
    && apt-get download linux-image-amd64:amd64 busybox-static:amd64 \
    && apt-get download $(apt-cache depends linux-image-amd64:amd64 | awk '/Depends: linux-image-[0-9]/{print $2}' | head -1) \
    && for d in *.deb; do dpkg-deb -x "$d" /tmp/debs/x; done \
    && cp /tmp/debs/x/boot/vmlinuz-* "$RK_REF/vmlinuz" \
    && cp /tmp/debs/x/usr/bin/busybox "$RK_REF/busybox" \
    && mod=$(echo /tmp/debs/x/usr/lib/modules/*) \
    && mkdir -p "$RK_REF/modules" \
    && for m in drivers/block/virtio_blk fs/ext4/ext4 fs/jbd2/jbd2 fs/mbcache lib/crc16 lib/libcrc32c crypto/crc32c_generic; do \
         xz -dc "$mod/kernel/$m.ko.xz" > "$RK_REF/modules/$(basename "$m").ko"; done \
    && ls /tmp/debs/*.deb | xargs -n1 basename > "$RK_REF/VERSIONS" \
    && sha256sum "$RK_REF/vmlinuz" "$RK_REF/busybox" "$RK_REF/modules/"*.ko >> "$RK_REF/VERSIONS" \
    && rm -rf /tmp/debs /var/lib/apt/lists/*

RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal \
        --default-toolchain "$RUST_VERSION" --target x86_64-unknown-none \
    && chmod -R a+rX /opt/rustup /opt/cargo \
    && rustc --version >> "$RK_REF/VERSIONS"

# Pinned Python userland for the python milestone: astral-sh/python-build-standalone
# install_only (x86_64-unknown-linux-gnu), fetched by URL and verified by sha256.
# Installed under /opt/ref/python; the glibc runtime pieces the interpreter needs
# (ld.so, libc, libm, libpthread, libdl, libutil) go under /opt/ref/pylibs so the
# harness can pack them into the guest initramfs. The owner republishes the image;
# see docs/IMAGE-UPDATE.md.
ARG PYTHON_CPY=3.11.18
ARG PYTHON_REL=20261215
ARG PYTHON_SHA256=ef9f5f57239a37e2b2cb0d8b46224e0d42726a6cf052eb66031674138bc35388
RUN curl -sSfL -o /tmp/pbs.tar.gz \
      "https://github.com/astral-sh/python-build-standalone/releases/download/${PYTHON_REL}/cpython-${PYTHON_CPY}+${PYTHON_REL}-x86_64-unknown-linux-gnu-install_only.tar.gz" \
    && echo "${PYTHON_SHA256}  /tmp/pbs.tar.gz" | sha256sum -c - \
    && tar xzf /tmp/pbs.tar.gz -C "$RK_REF" \
    && mkdir -p "$RK_REF/pylibs" \
    && gdir=""; for d in /lib/x86_64-linux-gnu /usr/x86_64-linux-gnu/lib /x86_64-linux-gnu/lib; do \
         [ -e "$d/libc.so.6" ] && gdir="$d" && break; done \
    && [ -n "$gdir" ] \
    && cp "$gdir/libc.so.6" "$gdir/libm.so.6" "$gdir/libpthread.so.0" "$gdir/libdl.so.2" \
         "$gdir/libutil.so.1" "$RK_REF/pylibs/" \
    && lddso=""; for d in /lib64 /usr/x86_64-linux-gnu/lib /x86_64-linux-gnu/lib; do \
         [ -e "$d/ld-linux-x86-64.so.2" ] && lddso="$d" && break; done \
    && [ -n "$lddso" ] \
    && cp "$lddso/ld-linux-x86-64.so.2" "$RK_REF/pylibs/" \
    && rm /tmp/pbs.tar.gz \
    && echo "python cpython-${PYTHON_CPY}+${PYTHON_REL} install_only" >> "$RK_REF/VERSIONS" \
    && sha256sum "$RK_REF/python/bin/python3.11" "$RK_REF/pylibs/ld-linux-x86-64.so.2" \
         "$RK_REF/pylibs/libc.so.6" >> "$RK_REF/VERSIONS" \
    && if [ "$(dpkg --print-architecture)" = "amd64" ]; then \
         "$RK_REF/python/bin/python3.11" -c 'import json, re, threading, subprocess; print("python ok")' \
           >> "$RK_REF/VERSIONS"; \
       fi

# Staged x86-64 gcc toolchain for the gcc milestone: the driver, as and ld with
# their shared libraries, the GCC private tree (cc1, collect2, libgcc, headers),
# the C library headers and the static-link pieces (libc.a, libm.a, crt files),
# laid out at the absolute paths the driver expects inside the guest.
RUN set -e; g="$RK_REF/gcc"; mkdir -p "$g/usr/bin" "$g/usr/lib/x86_64-linux-gnu" "$g/libs" \
    && gccbin=""; for c in x86_64-linux-gnu-gcc gcc; do command -v "$c" >/dev/null && gccbin=$(readlink -f "$(command -v "$c")") && break; done \
    && asbin=$(readlink -f "$(command -v x86_64-linux-gnu-as || command -v as)") \
    && ldbin=$(readlink -f "$(command -v x86_64-linux-gnu-ld || command -v ld)") \
    && gdir=""; for d in /usr/lib/gcc/x86_64-linux-gnu/* /usr/lib/gcc-cross/x86_64-linux-gnu/*; do \
         [ -d "$d/include" ] && gdir="$d" && break; done \
    && [ -n "$gdir" ] \
    && lexdir=""; for d in /usr/libexec/gcc/x86_64-linux-gnu/* /usr/libexec/gcc-cross/x86_64-linux-gnu/*; do \
         [ -x "$d/cc1" ] && lexdir="$d" && break; done \
    && [ -n "$lexdir" ] \
    && incd=""; for d in /usr/include /usr/x86_64-linux-gnu/include; do [ -d "$d" ] && incd="$d" && break; done \
    && [ -n "$incd" ] \
    && xlib=""; for d in /usr/lib/x86_64-linux-gnu /usr/x86_64-linux-gnu/lib; do \
         [ -e "$d/libc.a" ] && xlib="$d" && break; done \
    && [ -n "$xlib" ] \
    && mkdir -p "$g/usr/lib/gcc/x86_64-linux-gnu" "$g/usr/libexec/gcc/x86_64-linux-gnu" \
    && cp "$gccbin" "$g/usr/bin/gcc" && cp "$asbin" "$g/usr/bin/as" && cp "$ldbin" "$g/usr/bin/ld" \
    && cp -a "$gdir" "$g/usr/lib/gcc/x86_64-linux-gnu/" \
    && cp -a "$lexdir" "$g/usr/libexec/gcc/x86_64-linux-gnu/" \
    && cp -a "$incd" "$g/usr/include" \
    && for f in libc.a libm.a crt1.o crti.o crtn.o Scrt1.o Mcrt1.o rcrt1.o gcrt1.o grcrt1.o; do \
         [ -e "$xlib/$f" ] && cp "$xlib/$f" "$g/usr/lib/x86_64-linux-gnu/"; done; \
    for b in "$g/usr/bin/gcc" "$g/usr/bin/as" "$g/usr/bin/ld" \
             "$g"/usr/libexec/gcc/x86_64-linux-gnu/*/cc1 "$g"/usr/libexec/gcc/x86_64-linux-gnu/*/collect2; do \
         ldd "$b" | awk '/=> \//{print $3}'; done | sort -u | while read -r l; do \
         cp "$l" "$g/libs/"; done; \
    echo "gcc toolchain staged from $gdir" >> "$RK_REF/VERSIONS" \
    && sha256sum "$g/usr/bin/gcc" "$g/libs/"* >> "$RK_REF/VERSIONS"

# One name for the x86-64 C compiler on both host arches.
RUN if [ "$(dpkg --print-architecture)" = "amd64" ] && ! command -v x86_64-linux-gnu-gcc >/dev/null; then \
        ln -s "$(command -v gcc)" /usr/local/bin/x86_64-linux-gnu-gcc; fi \
    && echo 'int main(void){return 0;}' > /tmp/t.c && x86_64-linux-gnu-gcc -static -o /tmp/t /tmp/t.c \
    && head -c 20 /tmp/t | od -An -tx1 | grep -q '3e 00' && rm /tmp/t /tmp/t.c \
    && echo "host $(dpkg --print-architecture)" >> "$RK_REF/VERSIONS" \
    && x86_64-linux-gnu-gcc --version | head -1 >> "$RK_REF/VERSIONS" \
    && qemu-system-x86_64 --version | head -1 >> "$RK_REF/VERSIONS"

WORKDIR /work

LABEL org.opencontainers.image.source="https://github.com/Hude06/rustkernel" \
      org.opencontainers.image.description="rustkernel check image: QEMU, Rust 1.85.0, x86-64 gcc, reference Linux 6.12 + busybox" \
      org.opencontainers.image.licenses="GPL-2.0-only"
