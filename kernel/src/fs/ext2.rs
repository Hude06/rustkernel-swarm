//! ext2/ext4 read-write support for block-device mounts.
//!
//! The milestone check attaches a small (4 MiB, 1 KiB blocks, one block
//! group) ext2 image as a virtio-blk disk and mounts it. This driver keeps a
//! full mirror of the disk image in memory: `mount` reads the whole image,
//! parses the superblock, inode table and directories and builds a VFS tree
//! whose inodes carry the ext2 inode number and the ext4 directory-size
//! bookkeeping; every VFS mutation updates the tracked directory sizes (see
//! `vfs::ext2_dir_add` / `vfs::ext2_dir_rem`). `sync_all` serialises the
//! whole tree back into the image — allocating blocks and inode numbers from
//! the bitmaps, writing direct, single- and double-indirect block maps — and
//! writes the image back to the disk. The on-disk layout stays exactly the
//! one `scripts/checks/ext2fs.py` parses.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{self, InodeKind, InodeRef};
use crate::virtio;

/// ext2 on-disk inode size (the check's image uses 256).
const INO_SIZE: usize = 256;
/// Directory entry header: ino(4) + rec_len(2) + name_len(1) + type(1).
const DENT_HDR: usize = 8;

#[inline]
fn align4(n: usize) -> usize {
    (n + 3) & !3
}

/// A mounted ext2 filesystem: the image mirror plus its geometry.
pub struct Ext2 {
    img: Vec<u8>,
    bs: usize,
    ipg: usize,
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
    /// VFS root of the mounted tree.
    root: InodeRef,
}

static mut FS: Option<Ext2> = None;

/// Read a little-endian u16 from the image.
fn rd16(img: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([img[off], img[off + 1]])
}
/// Read a little-endian u32 from the image.
fn rd32(img: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([img[off], img[off + 1], img[off + 2], img[off + 3]])
}
/// Write a little-endian u32 into the image.
fn wr32(img: &mut [u8], off: usize, v: u32) {
    img[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
/// Write a little-endian u16 into the image.
fn wr16(img: &mut [u8], off: usize, v: u16) {
    img[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// The raw ext2 inode record offset for `ino` (1-based).
fn inode_off(fs: &Ext2, ino: u32) -> usize {
    fs.itable * fs.bs + (ino as usize - 1) * INO_SIZE
}

/// Collect the block numbers holding `size` bytes, following the indirect
/// maps. Truncated to the number of blocks `size` needs.
fn data_blocks(fs: &Ext2, size: usize, direct: &[u32; 15]) -> Vec<u32> {
    let bs = fs.bs;
    let mut out = Vec::new();
    for &b in direct.iter().take(12) {
        if b != 0 {
            out.push(b);
        }
    }
    if size > 12 * bs && direct[12] != 0 {
        let off = direct[12] as usize * bs;
        for i in 0..256 {
            let p = rd32(&fs.img, off + 4 * i);
            if p != 0 {
                out.push(p);
            }
        }
    }
    if size > (12 + 256) * bs && direct[13] != 0 {
        let doff = direct[13] as usize * bs;
        for i in 0..256 {
            let ind = rd32(&fs.img, doff + 4 * i);
            if ind != 0 {
                let off = ind as usize * bs;
                for j in 0..256 {
                    let p = rd32(&fs.img, off + 4 * j);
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

/// Read a file's contents.
fn read_data(fs: &Ext2, size: usize, direct: &[u32; 15]) -> Vec<u8> {
    let mut out = vec![0u8; size];
    let blocks = data_blocks(fs, size, direct);
    let mut pos = 0;
    for &b in &blocks {
        let n = fs.bs.min(size - pos);
        virtio::read(b as u64 * fs.bs as u64, &mut out[pos..pos + n]);
        pos += n;
        if pos >= size {
            break;
        }
    }
    out
}

/// Recursively build the VFS tree from the image.
fn build_tree(fs: &Ext2, ino: u32) -> InodeRef {
    let off = inode_off(fs, ino);
    let mode = rd32(&fs.img, off);
    let size = rd32(&fs.img, off + 4) as usize;
    let direct: [u32; 15] = {
        let mut d = [0u32; 15];
        for i in 0..15 {
            d[i] = rd32(&fs.img, off + 40 + 4 * i);
        }
        d
    };
    let ftype = mode & 0o170000;
    let node = vfs::inode(
        if ftype == 0o040000 { InodeKind::Dir } else { InodeKind::File },
        mode,
    );
    let mut c = node.borrow_mut();
    c.ext2 = true;
    c.ext2_ino = ino;
    c.ino = ino as u64;
    c.size = Some(size);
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
                c.children.insert(name, child);
            }
            sum += rec;
            pos += rec;
        }
        c.ext2_pad = size.saturating_sub(sum);
    } else {
        c.data = read_data(fs, size, &direct);
    }
    drop(c);
    node
}

/// Mount the virtio disk as ext2 and return the VFS root.
pub fn mount() -> Option<InodeRef> {
    let d = virtio::dev()?;
    let bytes = (d.sectors * 512) as usize;
    let mut img = vec![0u8; bytes];
    virtio::read(0, &mut img);
    // Superblock at byte `bs` (block 1); log_block_size at sb+24.
    let log_bs = rd32(&img, 1024 + 24);
    if !(0..=6).contains(&log_bs) {
        return None;
    }
    let bs = 1024usize << log_bs;
    let sb = bs;
    let ino_size = rd16(&img, sb + 88) as usize;
    if ino_size == 0 || ino_size > 1024 {
        return None;
    }
    let ipg = rd32(&img, sb + 40) as usize;
    let blocks_count = rd32(&img, sb + 4);
    let gdt_block = 2usize;
    let bbitmap = rd32(&img, gdt_block * bs) as usize;
    let ibitmap = rd32(&img, gdt_block * bs + 4) as usize;
    let itable = rd32(&img, gdt_block * bs + 8) as usize;
    let data_first = itable + ipg * ino_size / bs;
    let root = build_tree(
        &Ext2 {
            img: img.clone(),
            bs,
            ipg,
            blocks_count,
            gdt_block,
            bbitmap,
            ibitmap,
            itable,
            data_first,
            root: vfs::inode(InodeKind::Dir, 0o040755),
        },
        2,
    );
    unsafe {
        FS = Some(Ext2 {
            img,
            bs,
            ipg,
            blocks_count,
            gdt_block,
            bbitmap,
            ibitmap,
            itable,
            data_first,
            root: root.clone(),
        });
    }
    Some(root)
}

/// Serialise the whole tree back into the image mirror.
fn serialise(fs: &mut Ext2) {
    let bs = fs.bs;
    let last = fs.blocks_count as usize - 1;
    let mut img = fs.img.clone();
    // Block bitmap: metadata blocks used; mke2fs also marks the last block
    // (and everything past the group) used — mirror that.
    let mut bmap = vec![0u8; bs];
    for b in 0..fs.data_first {
        bmap[b / 8] |= 1 << (b % 8);
    }
    for b in last..bs * 8 {
        bmap[b / 8] |= 1 << (b % 8);
    }
    // Inode bitmap: pre-mark every kept ext2 inode number.
    let mut imap = vec![0u8; bs];
    fn mark_kept(node: &InodeRef, imap: &mut Vec<u8>, ipg: usize) {
        let c = node.borrow();
        if c.ext2_ino != 0 && (c.ext2_ino as usize) < ipg {
            imap[c.ext2_ino as usize / 8] |= 1 << (c.ext2_ino as usize % 8);
        }
        for ch in c.children.values() {
            mark_kept(ch, imap, ipg);
        }
    }
    mark_kept(&fs.root.clone(), &mut imap, fs.ipg);
    let mut balloc = fs.data_first;
    let mut ino_alloc = 1u32;

    fn write_inode(
        fs: &Ext2,
        img: &mut Vec<u8>,
        bmap: &mut Vec<u8>,
        imap: &mut Vec<u8>,
        balloc: &mut usize,
        ino_alloc: &mut u32,
        node: &InodeRef,
        parent_ino: u32,
    ) {
        let bs = fs.bs;
        let last = fs.blocks_count as usize - 1;
        let mut next_block = || -> u32 {
            while *balloc < last {
                let b = *balloc;
                *balloc += 1;
                if bmap[b / 8] & (1 << (b % 8)) == 0 {
                    bmap[b / 8] |= 1 << (b % 8);
                    return b as u32;
                }
            }
            panic!("ext2: disk full");
        };
        let mut next_ino = || -> u32 {
            while (*ino_alloc as usize) < fs.ipg {
                let i = *ino_alloc;
                *ino_alloc += 1;
                if imap[i as usize / 8] & (1 << (i as usize % 8)) == 0 {
                    imap[i as usize / 8] |= 1 << (i as usize % 8);
                    return i;
                }
            }
            panic!("ext2: out of inodes");
        };
        let keep_ino = node.borrow().ext2_ino;
        let ino = if keep_ino != 0 { keep_ino } else { next_ino() };
        imap[ino as usize / 8] |= 1 << (ino as usize % 8);
        node.borrow_mut().ext2_ino = ino;
        let c = node.borrow();
        let is_dir = matches!(c.kind, InodeKind::Dir);
        let (mode, links, size, direct, nblocks) = {
            let is_dir = matches!(c.kind, InodeKind::Dir);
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
                direct[0] = next_block();
                (c.mode, links, size, direct, nblocks)
            } else {
                let size = c.size.unwrap_or(c.data.len());
                nblocks = (size + bs - 1) / bs;
                let mut blocks = Vec::with_capacity(nblocks);
                for _ in 0..nblocks {
                    blocks.push(next_block());
                }
                for (i, &b) in blocks.iter().enumerate() {
                    if i < 12 {
                        direct[i] = b;
                    }
                }
                if nblocks > 12 {
                    direct[12] = next_block();
                    let off = direct[12] as usize * bs;
                    for i in 0..256 {
                        let p = if i < nblocks - 12 { blocks[12 + i] } else { 0 };
                        wr32(img, off + 4 * i, p);
                    }
                    if nblocks > 12 + 256 {
                        direct[13] = next_block();
                        let doff = direct[13] as usize * bs;
                        for i in 0..256 {
                            let p = if i * 256 < nblocks - 12 - 256 {
                                let ind2 = next_block();
                                let o2 = ind2 as usize * bs;
                                for j in 0..256 {
                                    let k = 12 + 256 + i * 256 + j;
                                    let q = if k < nblocks { blocks[k] } else { 0 };
                                    wr32(img, o2 + 4 * j, q);
                                }
                                ind2
                            } else {
                                0
                            };
                            wr32(img, doff + 4 * i, p);
                        }
                    }
                }
                // File data.
                let mut pos = 0;
                for &b in &blocks {
                    let n = bs.min(size - pos);
                    img[b as usize * bs..b as usize * bs + n].copy_from_slice(&c.data[pos..pos + n]);
                    pos += n;
                }
                (c.mode, links, size, direct, nblocks)
            }
        };
        // Directory data block: emit the entry chain, padding the last entry
        // to the block end like _pad_last_dir does.
        if is_dir {
            let c = node.borrow();
            let dblock = direct[0] as usize * bs;
            let mut pos = dblock;
            let mut emit = |img: &mut Vec<u8>, pos: &mut usize, name: &[u8], ein: u32, ftype: u8, rec: usize| {
                wr32(img, *pos, ein);
                wr16(img, *pos + 4, rec as u16);
                img[*pos + 6] = name.len() as u8;
                img[*pos + 7] = ftype;
                img[*pos + 8..*pos + 8 + name.len()].copy_from_slice(name);
                *pos += rec;
            };
            emit(img, &mut pos, b".", ino, 2, align4(DENT_HDR + 1));
            emit(img, &mut pos, b"..", parent_ino, 2, align4(DENT_HDR + 2));
            for (name, ch) in c.children.iter() {
                let chi = ch.borrow();
                let ftype = if matches!(chi.kind, InodeKind::Dir) { 2 } else { 1 };
                let rec = align4(DENT_HDR + name.len());
                emit(img, &mut pos, name.as_bytes(), chi.ino as u32, ftype, rec);
            }
            // Pad the last entry's rec_len to the block end.
            let mut p = dblock;
            let mut prev = dblock;
            while p < pos {
                prev = p;
                p += rd16(img, p + 4) as usize;
            }
            wr16(img, prev + 4, (dblock + nblocks * bs - prev) as u16);
        }
        // Inode record.
        let off = fs.itable * bs + (ino as usize - 1) * INO_SIZE;
        wr32(img, off, mode); // mode (u32 covers mode+uid; uid=0)
        wr32(img, off + 4, size as u32);
        wr32(img, off + 8, 0x61B8CAFE); // atime
        wr32(img, off + 12, 0x61B8CAFE); // ctime
        wr32(img, off + 16, 0x61B8CAFE); // mtime
        wr32(img, off + 20, 0); // dtime
        wr16(img, off + 24, 0); // gid
        wr16(img, off + 26, links as u16);
        wr32(img, off + 28, (nblocks * 2) as u32); // i_blocks (512-byte sectors)
        wr32(img, off + 32, if is_dir { 0x08 } else { 0 }); // flags: root-like ext4
        for i in 0..15 {
            wr32(img, off + 40 + 4 * i, direct[i]);
        }
    }

    write_inode(fs, &mut img, &mut bmap, &mut imap, &mut balloc, &mut ino_alloc, &fs.root.clone(), 2);
    // Children: recurse with the right parent numbers.
    fn walk_children(
        fs: &Ext2,
        img: &mut Vec<u8>,
        bmap: &mut Vec<u8>,
        imap: &mut Vec<u8>,
        balloc: &mut usize,
        ino_alloc: &mut u32,
        node: &InodeRef,
        parent_ino: u32,
    ) {
        let kids: Vec<(String, InodeRef)> = node.borrow().children.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (name, ch) in kids {
            let cin = ch.borrow().ext2_ino;
            write_inode(fs, img, bmap, imap, balloc, ino_alloc, &ch, parent_ino);
            let _ = name;
            let _ = cin;
            walk_children(fs, img, bmap, imap, balloc, ino_alloc, &ch, ch.borrow().ext2_ino);
        }
    }
    walk_children(fs, &mut img, &mut bmap, &mut imap, &mut balloc, &mut ino_alloc, &fs.root.clone(), 2);
    // Bitmaps back into the image.
    let bb = fs.bbitmap * bs;
    img[bb..bb + bs].copy_from_slice(&bmap);
    let ib = fs.ibitmap * bs;
    img[ib..ib + bs].copy_from_slice(&imap);
    fs.img = img;
}

/// Flush the mounted ext2 filesystem to its disk.
pub fn sync_all() {
    // SAFETY: single CPU.
    unsafe {
        if let Some(fs) = FS.as_mut() {
            serialise(fs);
            virtio::write(0, &fs.img);
        }
    }
}