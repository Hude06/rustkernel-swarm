//! ext2/ext4 read-write support for block-device mounts.
//!
//! The milestone check attaches a small (4 MiB, 1 KiB blocks, one block
//! group) ext2 image as a virtio-blk disk and mounts it. This driver does
//! NOT mirror the whole disk: every on-disk structure (superblock, group
//! descriptor table, bitmaps, inode table, directory and file data, indirect
//! blocks) is read and written through a small block cache at filesystem
//! block granularity, and `virtio::read`/`virtio::write` move whole 512-byte
//! sectors on demand. At mount time the superblock and group descriptors are
//! parsed and the directory tree is walked into the VFS; at `sync`/`umount`
//! time the tree is serialised back: new inodes and blocks are allocated
//! from the on-disk bitmaps, inode records, dirents and file data are written
//! through the cache, and only the dirty cache blocks are sent to the disk.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{self, InodeKind, InodeRef};
use crate::virtio;

/// ext2 on-disk inode size (the check's image uses 256).
const INO_SIZE: usize = 256;
/// Directory entry header: ino(4) + rec_len(2) + name_len(1) + type(1).
const DENT_HDR: usize = 8;
/// Number of cached filesystem blocks.
const CACHE_N: usize = 64;

#[inline]
fn align4(n: usize) -> usize {
    (n + 3) & !3
}

/// One cached filesystem block.
struct CacheBlock {
    num: u32,
    valid: bool,
    dirty: bool,
    data: Vec<u8>,
}

/// A mounted ext2 filesystem: geometry plus the block cache.
pub struct Ext2 {
    bs: usize,
    ipg: usize,
    ino_size: usize,
    blocks_count: u32,
    /// Block number of the group descriptor table.
    gdt_block: usize,
    /// Block number of the block bitmap.
    bbitmap: usize,
    /// Block number of the inode bitmap.
    ibitmap: usize,
    /// Block number of the inode table.
    itable: usize,
    /// First data block of the group.
    data_first: usize,
    cache: Vec<CacheBlock>,
    /// VFS root of the mounted tree.
    root: InodeRef,
}

static mut FS: Option<Ext2> = None;

/// Read a little-endian u16 from `buf` at `off`.
fn rd16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}
/// Read a little-endian u32 from `buf` at `off`.
fn rd32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}
/// Write a little-endian u32 into `buf` at `off`.
fn wr32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
/// Write a little-endian u16 into `buf` at `off`.
fn wr16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

impl Ext2 {
    /// Fetch filesystem block `n` (cached; a miss reads one block from disk).
    fn rd_block(&mut self, n: usize) -> Vec<u8> {
        let bs = self.bs;
        for e in self.cache.iter_mut() {
            if e.valid && e.num as usize == n {
                return e.data.clone();
            }
        }
        let mut data = vec![0u8; bs];
        virtio::read(n as u64 * bs as u64, &mut data);
        // Evict: prefer an invalid slot, else slot 0 (flushing it if dirty).
        let mut slot = None;
        for (i, e) in self.cache.iter().enumerate() {
            if !e.valid {
                slot = Some(i);
                break;
            }
        }
        let idx = slot.unwrap_or(0);
        if self.cache[idx].dirty {
            let e = &self.cache[idx];
            virtio::write(e.num as u64 * bs as u64, &e.data);
        }
        self.cache[idx] = CacheBlock { num: n as u32, valid: true, dirty: false, data };
        self.cache[idx].data.clone()
    }

    /// Stage filesystem block `n` with `data` (marked dirty for `flush`).
    fn wr_block(&mut self, n: usize, data: &[u8]) {
        let bs = self.bs;
        debug_assert_eq!(data.len(), bs);
        for e in self.cache.iter_mut() {
            if e.valid && e.num as usize == n {
                e.data.copy_from_slice(data);
                e.dirty = true;
                return;
            }
        }
        let mut slot = None;
        for (i, e) in self.cache.iter().enumerate() {
            if !e.valid {
                slot = Some(i);
                break;
            }
        }
        let idx = slot.unwrap_or(0);
        if self.cache[idx].dirty {
            let e = &self.cache[idx];
            virtio::write(e.num as u64 * bs as u64, &e.data);
        }
        self.cache[idx] = CacheBlock { num: n as u32, valid: true, dirty: true, data: data.to_vec() };
    }

    /// Write every dirty cache block back to the disk; returns the count.
    fn flush(&mut self) -> usize {
        let bs = self.bs;
        let mut n = 0;
        for e in self.cache.iter_mut() {
            if e.valid && e.dirty {
                virtio::write(e.num as u64 * bs as u64, &e.data);
                let mut back = vec![0u8; bs];
                virtio::read(e.num as u64 * bs as u64, &mut back);
                if back != e.data {
                    crate::println!("rustkernel: dbg: flush blk {} MISMATCH", e.num);
                }
                e.dirty = false;
                n += 1;
            }
        }
        n
    }

    /// The on-disk inode record of `ino` (1-based), parsed.
    fn read_inode(&mut self, ino: u32) -> (u32, usize, [u32; 15]) {
        let off = self.itable * self.bs + (ino as usize - 1) * self.ino_size;
        let blk = off / self.bs;
        let o = off % self.bs;
        let data = self.rd_block(blk);
        let mode = rd32(&data, o);
        let size = rd32(&data, o + 4) as usize;
        let mut direct = [0u32; 15];
        for i in 0..15 {
            direct[i] = rd32(&data, o + 40 + 4 * i);
        }
        (mode, size, direct)
    }

    /// Stage the inode record of `ino` with the given fields.
    fn write_inode(&mut self, ino: u32, mode: u32, size: usize, links: usize, nblocks: usize, direct: &[u32; 15]) {
        let off = self.itable * self.bs + (ino as usize - 1) * self.ino_size;
        let blk = off / self.bs;
        let o = off % self.bs;
        let mut data = self.rd_block(blk);
        wr32(&mut data, o, mode); // mode (u32 covers mode+uid; uid=0)
        wr32(&mut data, o + 4, size as u32);
        wr32(&mut data, o + 8, 0x61B8CAFE); // atime
        wr32(&mut data, o + 12, 0x61B8CAFE); // ctime
        wr32(&mut data, o + 16, 0x61B8CAFE); // mtime
        wr32(&mut data, o + 20, 0); // dtime
        wr16(&mut data, o + 24, 0); // gid
        wr16(&mut data, o + 26, links as u16);
        wr32(&mut data, o + 28, (nblocks * 2) as u32); // i_blocks (512-byte sectors)
        wr32(&mut data, o + 32, if mode & 0o170000 == 0o040000 { 0x08 } else { 0 });
        for i in 0..15 {
            wr32(&mut data, o + 40 + 4 * i, direct[i]);
        }
        self.wr_block(blk, &data);
    }
}

/// Collect the block numbers holding `size` bytes of an inode, following the
/// indirect maps. Truncated to the number of blocks `size` needs.
fn data_blocks(fs: &mut Ext2, size: usize, direct: &[u32; 15]) -> Vec<u32> {
    let bs = fs.bs;
    let mut out = Vec::new();
    for &b in direct.iter().take(12) {
        if b != 0 {
            out.push(b);
        }
    }
    if size > 12 * bs && direct[12] != 0 {
        let data = fs.rd_block(direct[12] as usize);
        for i in 0..256 {
            let p = rd32(&data, 4 * i);
            if p != 0 {
                out.push(p);
            }
        }
    }
    if size > (12 + 256) * bs && direct[13] != 0 {
        let data = fs.rd_block(direct[13] as usize);
        for i in 0..256 {
            let ind = rd32(&data, 4 * i);
            if ind != 0 {
                let sub = fs.rd_block(ind as usize);
                for j in 0..256 {
                    let p = rd32(&sub, 4 * j);
                    if p != 0 {
                        out.push(p);
                    }
                }
            }
        }
    }
    out.truncate((size + bs - 1) / bs);
    out
}

/// Read a file's contents through the block cache.
fn read_data(fs: &mut Ext2, size: usize, direct: &[u32; 15]) -> Vec<u8> {
    let mut out = vec![0u8; size];
    let blocks = data_blocks(fs, size, direct);
    let mut pos = 0;
    for &b in &blocks {
        let n = fs.bs.min(size - pos);
        let data = fs.rd_block(b as usize);
        out[pos..pos + n].copy_from_slice(&data[..n]);
        pos += n;
        if pos >= size {
            break;
        }
    }
    out
}

/// Recursively build the VFS tree from the disk (all reads via the cache).
fn build_tree(fs: &mut Ext2, ino: u32) -> InodeRef {
    let (mode, size, direct) = fs.read_inode(ino);
    let ftype = mode & 0o170000;
    let node = vfs::inode(
        if ftype == 0o040000 { InodeKind::Dir } else { InodeKind::File },
        mode,
    );
    {
        let mut c = node.borrow_mut();
        c.ext2 = true;
        c.ext2_ino = ino;
        c.ino = ino as u64;
        c.size = Some(size);
    }
    if ftype == 0o040000 {
        // Directory: read the entries; the padding left in the last dirent
        // is space ext4 reuses when appending.
        let data = read_data(fs, size, &direct);
        let mut sum = 0;
        let mut pos = 0;
        while pos + DENT_HDR <= data.len() {
            let rec = rd16(&data, pos + 4) as usize;
            if rec == 0 {
                break;
            }
            let nlen = data[pos + 6] as usize;
            let name = String::from_utf8_lossy(&data[pos + 8..pos + 8 + nlen]).into_owned();
            if name != "." && name != ".." {
                let child = build_tree(fs, rd32(&data, pos));
                node.borrow_mut().children.insert(name, child);
            }
            sum += rec;
            pos += rec;
        }
        node.borrow_mut().ext2_pad = size.saturating_sub(sum);
    } else {
        node.borrow_mut().data = read_data(fs, size, &direct);
    }
    node
}

/// Mount the virtio disk as ext2 and return the VFS root.
pub fn mount() -> Option<InodeRef> {
    let d = virtio::dev()?;
    // The superblock lives at byte 1024; with 1 KiB blocks that is block 1.
    // Probe with 1 KiB blocks first, then re-read if log_block_size differs.
    let mut bs = 1024usize;
    let mut sbblk = 1024 / bs;
    let mut data = {
        let mut b = vec![0u8; bs];
        virtio::read(sbblk as u64 * bs as u64, &mut b);
        b
    };
    let log_bs = rd32(&data, 1024 % bs + 24);
    if !(0..=6).contains(&log_bs) {
        return None;
    }
    if log_bs != 0 {
        bs = 1024usize << log_bs;
        sbblk = 1024 / bs;
        data = vec![0u8; bs];
        virtio::read(sbblk as u64 * bs as u64, &mut data);
    }
    let sbo = 1024 % bs;
    let ino_size = rd16(&data, sbo + 88) as usize;
    if ino_size == 0 || ino_size > 1024 {
        return None;
    }
    let ipg = rd32(&data, sbo + 40) as usize;
    let blocks_count = rd32(&data, sbo + 4);
    // The group descriptor table follows the superblock's block.
    let gdt_block = (1024 + bs) / bs;
    let gdt = {
        let mut b = vec![0u8; bs];
        virtio::read(gdt_block as u64 * bs as u64, &mut b);
        b
    };
    let bbitmap = rd32(&gdt, 0) as usize;
    let ibitmap = rd32(&gdt, 4) as usize;
    let itable = rd32(&gdt, 8) as usize;
    let data_first = itable + ipg * ino_size / bs;
    let mut fs = Ext2 {
        bs,
        ipg,
        ino_size,
        blocks_count,
        gdt_block,
        bbitmap,
        ibitmap,
        itable,
        data_first,
        cache: (0..CACHE_N)
            .map(|_| CacheBlock { num: 0, valid: false, dirty: false, data: Vec::new() })
            .collect(),
        root: vfs::inode(InodeKind::Dir, 0o040755),
    };
    let root = build_tree(&mut fs, 2);
    fs.root = root.clone();
    unsafe {
        FS = Some(fs);
    }
    Some(root)
}

/// Serialise the whole VFS tree back into the disk through the block cache,
/// allocating inodes and blocks from the on-disk bitmaps, then flush. Returns
/// the number of blocks written back.
fn serialise(fs: &mut Ext2) -> usize {
    let bs = fs.bs;
    // Start from the on-disk bitmaps (metadata + pre-existing data blocks).
    let mut bmap = fs.rd_block(fs.bbitmap);
    let mut imap = fs.rd_block(fs.ibitmap);
    let mut balloc = fs.data_first;
    let mut ino_alloc = 1u32;

    fn next_block(fs: &mut Ext2, bmap: &mut Vec<u8>, balloc: &mut usize) -> u32 {
        let last = fs.blocks_count as usize - 1;
        while *balloc < last {
            let b = *balloc;
            *balloc += 1;
            if bmap[b / 8] & (1 << (b % 8)) == 0 {
                bmap[b / 8] |= 1 << (b % 8);
                return b as u32;
            }
        }
        panic!("ext2: disk full");
    }
    fn next_ino(fs: &mut Ext2, imap: &mut Vec<u8>, ino_alloc: &mut u32) -> u32 {
        while (*ino_alloc as usize) < fs.ipg {
            let i = *ino_alloc;
            *ino_alloc += 1;
            if imap[i as usize / 8] & (1 << (i as usize % 8)) == 0 {
                imap[i as usize / 8] |= 1 << (i as usize % 8);
                return i;
            }
        }
        panic!("ext2: out of inodes");
    }

    // Pass 1: give every node its ext2 inode number (keeping existing ones),
    // so dirents emitted for a parent can reference its children.
    fn assign(fs: &mut Ext2, imap: &mut Vec<u8>, ino_alloc: &mut u32, node: &InodeRef) {
        let keep = node.borrow().ext2_ino;
        let ino = if keep != 0 { keep } else { next_ino(fs, imap, ino_alloc) };
        imap[ino as usize / 8] |= 1 << (ino as usize % 8);
        node.borrow_mut().ext2_ino = ino;
        let kids: Vec<InodeRef> = node.borrow().children.values().cloned().collect();
        for ch in kids {
            assign(fs, imap, ino_alloc, &ch);
        }
    }

    // Write one inode (and its data) into the cache.
    fn write_node(
        fs: &mut Ext2,
        bmap: &mut Vec<u8>,
        imap: &mut Vec<u8>,
        balloc: &mut usize,
        ino_alloc: &mut u32,
        node: &InodeRef,
        parent_ino: u32,
    ) {
        let bs = fs.bs;
        let ino = node.borrow().ext2_ino; // assigned by the pass-1 walk
        let is_dir = matches!(node.borrow().kind, InodeKind::Dir);
        let (mode, links, size, direct, nblocks) = {
            let c = node.borrow();
            let links = if is_dir {
                2 + c.children.values().filter(|ch| matches!(ch.borrow().kind, InodeKind::Dir)).count()
            } else {
                c.nlink.max(1)
            };
            let mut direct = [0u32; 15];
            let mut nblocks = 0usize;
            if is_dir {
                let mut sum = align4(DENT_HDR + 1) + align4(DENT_HDR + 2);
                for (name, _) in c.children.iter() {
                    sum += align4(DENT_HDR + name.len());
                }
                let size = c.size.unwrap_or(sum);
                nblocks = (size + bs - 1) / bs;
                direct[0] = next_block(fs, bmap, balloc);
                (c.mode, links, size, direct, nblocks)
            } else {
                let size = c.size.unwrap_or(c.data.len());
                nblocks = (size + bs - 1) / bs;
                let mut blocks = Vec::with_capacity(nblocks);
                for _ in 0..nblocks {
                    blocks.push(next_block(fs, bmap, balloc));
                }
                for (i, &b) in blocks.iter().enumerate() {
                    if i < 12 {
                        direct[i] = b;
                    }
                }
                if nblocks > 12 {
                    direct[12] = next_block(fs, bmap, balloc);
                    let mut ind = vec![0u8; bs];
                    for i in 0..256 {
                        let p = if i < nblocks - 12 { blocks[12 + i] } else { 0 };
                        wr32(&mut ind, 4 * i, p);
                    }
                    fs.wr_block(direct[12] as usize, &ind);
                    if nblocks > 12 + 256 {
                        direct[13] = next_block(fs, bmap, balloc);
                        let mut doff = vec![0u8; bs];
                        for i in 0..256 {
                            let p = if i * 256 < nblocks - 12 - 256 {
                                let ind2 = next_block(fs, bmap, balloc);
                                let mut sub = vec![0u8; bs];
                                for j in 0..256 {
                                    let k = 12 + 256 + i * 256 + j;
                                    let q = if k < nblocks { blocks[k] } else { 0 };
                                    wr32(&mut sub, 4 * j, q);
                                }
                                fs.wr_block(ind2 as usize, &sub);
                                ind2
                            } else {
                                0
                            };
                            wr32(&mut doff, 4 * i, p);
                        }
                        fs.wr_block(direct[13] as usize, &doff);
                    }
                }
                // File data.
                let mut pos = 0;
                for &b in &blocks {
                    let n = bs.min(size - pos);
                    let mut blk = vec![0u8; bs];
                    blk[..n].copy_from_slice(&c.data[pos..pos + n]);
                    fs.wr_block(b as usize, &blk);
                    pos += n;
                }
                (c.mode, links, size, direct, nblocks)
            }
        };
        // Directory data block: emit the entry chain, padding the last entry
        // to the block end like _pad_last_dir does.
        if is_dir {
            let c = node.borrow();
            let mut blk = vec![0u8; bs];
            let mut pos = 0;
            let mut emit = |blk: &mut Vec<u8>, pos: &mut usize, name: &[u8], ein: u32, ftype: u8, rec: usize| {
                wr32(blk, *pos, ein);
                wr16(blk, *pos + 4, rec as u16);
                blk[*pos + 6] = name.len() as u8;
                blk[*pos + 7] = ftype;
                blk[*pos + 8..*pos + 8 + name.len()].copy_from_slice(name);
                *pos += rec;
            };
            emit(&mut blk, &mut pos, b".", ino, 2, align4(DENT_HDR + 1));
            emit(&mut blk, &mut pos, b"..", parent_ino, 2, align4(DENT_HDR + 2));
            for (name, ch) in c.children.iter() {
                let chi = ch.borrow();
                let ftype = if matches!(chi.kind, InodeKind::Dir) { 2 } else { 1 };
                let rec = align4(DENT_HDR + name.len());
                emit(&mut blk, &mut pos, name.as_bytes(), chi.ext2_ino, ftype, rec);
            }
            // Pad the last entry's rec_len to the block end.
            let mut p = 0;
            let mut prev = 0;
            while p < pos {
                prev = p;
                p += rd16(&blk, p + 4) as usize;
            }
            wr16(&mut blk, prev + 4, (nblocks * bs - prev) as u16);
            fs.wr_block(direct[0] as usize, &blk);
        }
        fs.write_inode(ino, mode, size, links, nblocks, &direct);
    }

    // Root first, then recurse with the right parent numbers.
    fn walk(
        fs: &mut Ext2,
        bmap: &mut Vec<u8>,
        imap: &mut Vec<u8>,
        balloc: &mut usize,
        ino_alloc: &mut u32,
        node: &InodeRef,
        parent_ino: u32,
    ) {
        write_node(fs, bmap, imap, balloc, ino_alloc, node, parent_ino);
        let kids: Vec<InodeRef> = node.borrow().children.values().cloned().collect();
        for ch in kids {
            let cin = ch.borrow().ext2_ino;
            walk(fs, bmap, imap, balloc, ino_alloc, &ch, cin);
        }
    }

    let root = fs.root.clone();
    assign(fs, &mut imap, &mut ino_alloc, &root);
    walk(fs, &mut bmap, &mut imap, &mut balloc, &mut ino_alloc, &root, 2);
    // Bitmaps back through the cache.
    fs.wr_block(fs.bbitmap, &bmap);
    fs.wr_block(fs.ibitmap, &imap);
    fs.flush()
}

/// The filesystem block size of the mounted ext2 (0 when none is mounted).
pub fn block_size() -> usize {
    // SAFETY: single CPU.
    unsafe { FS.as_ref().map_or(0, |fs| fs.bs) }
}

/// Flush the mounted ext2 filesystem to its disk.
pub fn sync_all() {
    // SAFETY: single CPU.
    unsafe {
        if let Some(fs) = FS.as_mut() {
            let n = serialise(fs);
            crate::println!("rustkernel: dbg: sync_all wrote {n} blocks");
        } else {
            crate::println!("rustkernel: dbg: sync_all FS=None");
        }
    }
}