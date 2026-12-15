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
