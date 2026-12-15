"""A small pure-Python ext2 filesystem: a seeded writer and a tree reader,
for the virtio-blk-ext2 milestone (scripts/checks/rk.py).

The image is a classic ext2 layout with 1024-byte blocks: one block group,
boot block, superblock (byte 1024 of block 1), group descriptor table, block/
inode bitmaps, inode table, then data blocks. Files may use direct blocks,
the single-indirect block and the double-indirect block; the reader follows
all of them. No journal, no features: the Linux ext4 driver mounts it in
ext2 mode, and rustkernel's ext2 support reads the same bytes.

`mkfs(path, seed)` writes a fresh image with seeded files and directories.
`tree(path)` reads an image back and returns its sorted (path, mode, size,
sha256-of-content) lines, which is what the milestone compares after the
guest has finished writing.
"""

import hashlib
import random
import struct

BLOCK = 1024
IMAGE_BLOCKS = 4096          # 4 MiB
BLOCKS_PER_GROUP = 8192      # 8 * block size, the ext2/4 default
INODES_PER_GROUP = 256
INODE_SIZE = 128
INODE_TABLE_BLOCKS = INODES_PER_GROUP * INODE_SIZE // BLOCK   # 32

# Block layout (block numbers). 1k blocks: first_data_block=1, the superblock
# lives at byte 1024 of block 1, the GDT at block 2.
SB_BYTE = 1024
GDT_BLOCK = 2
BBITMAP_BLOCK = 3
IBITMAP_BLOCK = 4
ITABLE_BLOCK = IBITMAP_BLOCK + 1
DATA_FIRST = ITABLE_BLOCK + INODE_TABLE_BLOCKS

S_MAGIC = 0xEF53


def _inode(mode, links, size, blocks, direct, flags=0):
    """One 128-byte inode. `direct` is up to 15 block numbers (0 = none).
    Field offsets per the on-disk ext2/4 inode as mke2fs lays it out and the
    kernel reads it: mode 0, uid 2, size 4, atime 8, ctime 12, mtime 16,
    dtime 20, gid 24, links 26, i_blocks_lo 28, i_flags 32, osd1 36,
    i_block[15] at 40, i_generation 100, i_file_acl 104, i_size_hi 108.
    The root inode carries flags 0x08 (EXT4_SYNC_FL), as mke2fs sets it; the
    kernel's ext4 rejects the root otherwise."""
    buf = bytearray(INODE_SIZE)
    struct.pack_into("<I", buf, 0, mode)
    struct.pack_into("<I", buf, 4, size)
    struct.pack_into("<I", buf, 8, 0x61B8CAFE)   # atime
    struct.pack_into("<I", buf, 12, 0x61B8CAFE)  # ctime
    struct.pack_into("<I", buf, 16, 0x61B8CAFE)  # mtime
    struct.pack_into("<I", buf, 20, 0)           # dtime
    struct.pack_into("<H", buf, 24, 0)           # gid
    struct.pack_into("<H", buf, 26, links)
    struct.pack_into("<I", buf, 28, len(blocks) * (BLOCK // 512))  # i_blocks (512-byte sectors)
    struct.pack_into("<I", buf, 32, flags)
    struct.pack_into("<I", buf, 36, 0)           # osd1
    for i, b in enumerate(direct[:15]):
        struct.pack_into("<I", buf, 40 + 4 * i, b)
    return bytes(buf)


def _dirent(ino, name, ftype):
    nb = name.encode()
    body = struct.pack("<IBBB", ino, 0, len(nb), ftype) + nb
    rec = 8 + len(nb)
    rec = (rec + 3) & ~3
    out = struct.pack("<IHBB", ino, rec, len(nb), ftype) + nb
    out += b"\0" * (rec - len(out))
    return out


def _pad_last_dir(db, total):
    """Extend the last dirent's rec_len so the chain fills `total` bytes, so the
    kernel's readdir does not see a zero rec_len past the entries, and pad the
    block out to `total` bytes."""
    db = bytearray(db)
    off = last = 0
    while off < len(db):
        rec = struct.unpack_from("<H", db, off + 4)[0]
        if rec == 0:
            break
        last = off
        off += rec
    if last:
        struct.pack_into("<H", db, last + 4, total - last)
    return bytes(db).ljust(total, b"\0")


def mkfs(path, seed):
    """Write a fresh ext2 image at `path` with seeded content."""
    r = random.Random(seed)
    names = ["alpha.txt", "beta.bin", "gamma.dat", "delta.cfg", "echo.log"]
    nfiles = r.randint(3, 5)
    files = []
    for i in range(nfiles):
        size = r.randint(1, 3000)
        data = bytes(r.randrange(256) for _ in range(size))
        files.append((names[i], r.choice([0o100644, 0o100600, 0o100755]), data))
    files.append(("marker", 0o100600, b""))  # pre-created; the program writes to it
    subname = r.choice(["sub", "dir", "nest"])
    subfile = (r.choice(["inner.txt", "x.dat"]), r.randint(1, 800))
    subdata = bytes(r.randrange(256) for _ in range(subfile[1]))

    # Allocate inodes and data blocks.
    inodes = {2: None}  # root, filled in below
    next_ino = 11
    data_at = DATA_FIRST
    file_allocs = []  # (ino, mode, data, blocks)
    root_dir = _dirent(2, ".", 2) + _dirent(2, "..", 2)
    for name, mode, data in files:
        ino = next_ino
        next_ino += 1
        nblocks = (len(data) + BLOCK - 1) // BLOCK
        blocks = list(range(data_at, data_at + nblocks))
        data_at += nblocks
        inodes[ino] = _inode(mode, 1, len(data), blocks, blocks)
        file_allocs.append((ino, mode, data, blocks))
        root_dir += _dirent(ino, name, 1)
    sub_ino = next_ino
    next_ino += 1
    sub_blocks = [data_at]
    data_at += 1
    sf_blocks = [data_at]
    data_at += 1
    sub_dir = _dirent(sub_ino, ".", 2) + _dirent(2, "..", 2)
    sf_ino = next_ino
    sub_dir += _dirent(sf_ino, subfile[0], 1)
    inodes[sf_ino] = _inode(0o100644, 1, subfile[1], sf_blocks, sf_blocks)
    inodes[sub_ino] = _inode(0o40755, 2, len(sub_blocks) * BLOCK, sub_blocks, sub_blocks)
    root_dir += _dirent(sub_ino, subname, 2)
    root_blocks = [data_at]
    data_at += 1
    inodes[2] = _inode(0o40755, 3, len(root_blocks) * BLOCK, root_blocks, root_blocks, flags=0x08)
    assert data_at <= IMAGE_BLOCKS, "image too small"

    used_blocks = data_at
    used_inodes = next_ino
    # first_data_block is 1, so the group's first block is 1 and the kernel's
    # bitmap-padding check starts at blocks_count - 1: block 4095 and everything
    # past it must be marked used, exactly as mke2fs does.
    free_blocks = IMAGE_BLOCKS - 1 - used_blocks
    free_inodes = INODES_PER_GROUP - used_inodes

    img = bytearray(IMAGE_BLOCKS * BLOCK)

    # Superblock (byte 1024 of block 1).
    sb = bytearray(1024)
    struct.pack_into("<I", sb, 0, INODES_PER_GROUP)
    struct.pack_into("<I", sb, 4, IMAGE_BLOCKS)
    struct.pack_into("<I", sb, 8, 0)
    struct.pack_into("<I", sb, 12, free_blocks)
    struct.pack_into("<I", sb, 16, free_inodes)
    struct.pack_into("<I", sb, 20, 1)            # first_data_block (1k: 1)
    struct.pack_into("<I", sb, 24, 0)            # log_block_size (1k)
    struct.pack_into("<I", sb, 28, 0)            # log_cluster_size (1k)
    struct.pack_into("<I", sb, 32, BLOCKS_PER_GROUP)
    struct.pack_into("<I", sb, 36, BLOCKS_PER_GROUP)
    struct.pack_into("<I", sb, 40, INODES_PER_GROUP)
    struct.pack_into("<I", sb, 44, 0x61B8CAFE)   # mtime
    struct.pack_into("<I", sb, 48, 0x61B8CAFE)   # wtime
    struct.pack_into("<H", sb, 52, 1)            # mnt_count
    struct.pack_into("<H", sb, 54, -1 & 0xFFFF)  # max_mnt_count
    struct.pack_into("<H", sb, 56, S_MAGIC)
    struct.pack_into("<H", sb, 58, 1)            # state: clean
    struct.pack_into("<H", sb, 60, 1)            # errors: continue
    struct.pack_into("<H", sb, 62, 0)            # minor_rev
    struct.pack_into("<I", sb, 64, 0)            # lastcheck
    struct.pack_into("<I", sb, 68, 0)            # checkinterval
    struct.pack_into("<I", sb, 72, 0)            # creator_os
    struct.pack_into("<I", sb, 76, 1)            # rev_level
    struct.pack_into("<I", sb, 84, 11)           # s_first_ino (EXT2_FIRST_INO)
    struct.pack_into("<H", sb, 88, INODE_SIZE)   # s_inode_size
    struct.pack_into("<H", sb, 92, 0)            # feature_compat
    struct.pack_into("<I", sb, 92, 0)
    struct.pack_into("<I", sb, 96, 0x02)         # feature_incompat: FILETYPE
    struct.pack_into("<I", sb, 100, 0)           # feature_ro_incompat
    img[SB_BYTE:SB_BYTE + 1024] = sb

    # Group descriptor table (block 2), one group.
    gdt = bytearray(BLOCK)
    struct.pack_into("<I", gdt, 0, BBITMAP_BLOCK)
    struct.pack_into("<I", gdt, 4, IBITMAP_BLOCK)
    struct.pack_into("<I", gdt, 8, ITABLE_BLOCK)
    struct.pack_into("<H", gdt, 12, free_blocks)
    struct.pack_into("<H", gdt, 14, free_inodes)
    struct.pack_into("<H", gdt, 16, 2)           # used_dirs: root + sub
    struct.pack_into("<H", gdt, 26, INODES_PER_GROUP - used_inodes)  # itable_unused
    img[GDT_BLOCK * BLOCK:(GDT_BLOCK + 1) * BLOCK] = gdt

    # Block bitmap (block 3): blocks 0..used_blocks-1 used, used_blocks..IMAGE_BLOCKS-2
    # free (0), and the padding from IMAGE_BLOCKS-1 (the last block, since
    # first_data_block=1 shifts the group's first block to 1) to the end of the
    # bitmap set to 1, as mke2fs does.
    bb = bytearray(BLOCK)
    for b in range(used_blocks):
        bb[b // 8] |= 1 << (b % 8)
    for b in range(IMAGE_BLOCKS - 1, BLOCK * 8):
        bb[b // 8] |= 1 << (b % 8)
    img[BBITMAP_BLOCK * BLOCK:(BBITMAP_BLOCK + 1) * BLOCK] = bb

    # Inode bitmap (block 4): inodes 0..used_inodes-1 used; bits from
    # INODES_PER_GROUP up are padding and must be set to 1.
    ib = bytearray(BLOCK)
    for i in range(used_inodes):
        ib[i // 8] |= 1 << (i % 8)
    for i in range(INODES_PER_GROUP, BLOCK * 8):
        ib[i // 8] |= 1 << (i % 8)
    img[IBITMAP_BLOCK * BLOCK:(IBITMAP_BLOCK + 1) * BLOCK] = ib

    # Inode table (blocks 5..36).
    for ino, data in inodes.items():
        at = ITABLE_BLOCK * BLOCK + (ino - 1) * INODE_SIZE
        img[at:at + INODE_SIZE] = data

    # Root directory data.
    img[root_blocks[0] * BLOCK:(root_blocks[0] + 1) * BLOCK] = _pad_last_dir(root_dir, BLOCK)
    # Subdirectory data.
    img[sub_blocks[0] * BLOCK:(sub_blocks[0] + 1) * BLOCK] = _pad_last_dir(sub_dir, BLOCK)
    # File data.
    for ino, mode, data, blocks in file_allocs:
        for i, b in enumerate(blocks):
            img[b * BLOCK:(b + 1) * BLOCK] = data[i * BLOCK:(i + 1) * BLOCK].ljust(BLOCK, b"\0")
    img[sf_blocks[0] * BLOCK:(sf_blocks[0] + 1) * BLOCK] = subdata.ljust(BLOCK, b"\0")

    with open(path, "wb") as f:
        f.write(bytes(img))
    return path


def _read_inode(img, ino):
    at = ITABLE_BLOCK * BLOCK + (ino - 1) * INODE_SIZE
    raw = img[at:at + INODE_SIZE]
    mode = struct.unpack_from("<I", raw, 0)[0]
    size = struct.unpack_from("<I", raw, 4)[0]
    nblocks = (size + BLOCK - 1) // BLOCK
    direct = struct.unpack_from("<15I", raw, 40)
    return mode, size, nblocks, direct


def _read_block(img, b):
    return img[b * BLOCK:(b + 1) * BLOCK]


def _data_blocks(img, size, direct):
    """Block numbers holding `size` bytes of data, following the single- and
    double-indirect blocks."""
    out = [b for b in direct[:12] if b]
    if size > 12 * BLOCK:
        ptrs = struct.unpack("<256I", _read_block(img, direct[12]))
        out += [b for b in ptrs if b]
    if size > (12 + 256) * BLOCK:
        dind = _read_block(img, direct[13])
        for i in range(256):
            ind = struct.unpack_from("<I", dind, 4 * i)[0]
            if ind:
                ptrs = struct.unpack("<256I", _read_block(img, ind))
                out += [b for b in ptrs if b]
    return out[:nblocks_needed(size)]


def nblocks_needed(size):
    return (size + BLOCK - 1) // BLOCK


def _file_data(img, size, direct):
    return b"".join(_read_block(img, b) for b in _data_blocks(img, size, direct))[:size]


def tree(path):
    """Sorted (path, mode, size, sha256) lines for every entry in the image."""
    with open(path, "rb") as f:
        img = f.read()
    out = []

    def walk(ino, prefix):
        mode, size, nblocks, direct = _read_inode(img, ino)
        if mode & 0o170000 == 0o100000:
            out.append((f"{prefix}", oct(mode & 0o7777), size,
                        hashlib.sha256(_file_data(img, size, direct)).hexdigest()))
            return
        # directory
        seen = set()
        pos = 0
        data = _file_data(img, size, direct)
        while pos < len(data):
            ent_ino, rec_len, name_len, _ftype = struct.unpack_from("<IHBB", data, pos)
            if rec_len == 0:
                break
            name = data[pos + 8:pos + 8 + name_len].decode()
            if name not in (".", "..") and name not in seen:
                seen.add(name)
                fmode, fsize, fnb, fdir = _read_inode(img, ent_ino)
                child = f"{prefix}/{name}"
                if fmode & 0o170000 == 0o040000:
                    out.append((child, oct(fmode & 0o7777), fsize, ""))
                    walk(ent_ino, child)
                else:
                    out.append((child, oct(fmode & 0o7777), fsize,
                                hashlib.sha256(_file_data(img, fsize, fdir)).hexdigest()))
            pos += rec_len

    walk(2, "")
    out.sort()
    return out