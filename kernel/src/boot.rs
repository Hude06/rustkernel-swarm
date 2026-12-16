//! Boot: QEMU's PVH entry (32-bit protected mode, paging off) to 64-bit `kmain`.
//!
//! QEMU loads the ELF at its link address (1 MiB) and jumps to `_pvh_start`
//! with `ebx` = physical address of an `hvm_start_info` (see `BootInfo`).
//! We identity-map the first 4 GiB with 2 MiB pages, enable long mode, load a
//! flat GDT, zero .bss and call `kmain(start_info_paddr)`.

use core::arch::global_asm;

global_asm!(
    r#"
    .section .note.Xen, "a"
    .p2align 2
    .long 4                 /* namesz */
    .long 4                 /* descsz */
    .long 18                /* XEN_ELFNOTE_PHYS32_ENTRY */
    .asciz "Xen"
    .long _pvh_start

    .section .data.boot, "aw"
    .p2align 12
    .global boot_pml4
boot_pml4:  .fill 512, 8, 0
boot_pdpt:  .fill 512, 8, 0
boot_pd:    .fill 2048, 8, 0     /* 4 page directories, contiguous */

    .p2align 3
boot_gdt:
    .quad 0                      /* 0x00 null */
    .quad 0x00af9a000000ffff     /* 0x08 kernel code, 64-bit */
    .quad 0x00cf92000000ffff     /* 0x10 kernel data */
boot_gdt_end:
boot_gdt_ptr:
    .word boot_gdt_end - boot_gdt - 1
    .quad boot_gdt

    .section .text.boot, "ax"
    .code32
    .global _pvh_start
_pvh_start:
    cli
    mov esi, ebx                 /* keep start_info */

    mov eax, offset boot_pdpt
    or eax, 3
    mov dword ptr [boot_pml4], eax
    /* The same 4 GiB again at 0xffff_8000_0000_0000 (PML4 slot 256): the
       kernel's direct map of physical memory, which user address spaces share
       (see mm::PHYS_OFF). */
    mov dword ptr [boot_pml4 + 256 * 8], eax

    xor ecx, ecx
2:  mov eax, ecx
    shl eax, 12
    add eax, offset boot_pd
    or eax, 3
    mov dword ptr [boot_pdpt + ecx*8], eax
    inc ecx
    cmp ecx, 4
    jne 2b

    xor ecx, ecx
3:  mov eax, ecx
    shl eax, 21
    or eax, 0x83                 /* present | writable | 2 MiB page */
    mov dword ptr [boot_pd + ecx*8], eax
    inc ecx
    cmp ecx, 2048
    jne 3b

    /* High-half direct map: PML4[256] (virtual 0xffff8000_00000000) also
       points at boot_pdpt, so phys_to_virt() reaches any frame without the
       identity map, which user mappings shadow while a user CR3 is live. */
    mov eax, offset boot_pdpt
    or eax, 3
    mov dword ptr [boot_pml4 + 2048], eax

    mov eax, cr4
    or eax, (1 << 5) | (1 << 9) | (1 << 10)  /* PAE, OSFXSR, OSXMMEXCPT: SSE for user code */
    mov cr4, eax
    mov eax, offset boot_pml4
    mov cr3, eax
    mov ecx, 0xC0000080          /* EFER */
    rdmsr
    or eax, 1 << 8               /* LME */
    wrmsr
    mov eax, cr0
    or eax, 0x80000001           /* PG | PE */
    mov cr0, eax

    lgdt [boot_gdt_ptr]
    /* ljmp 0x08:boot_long_mode (encoded: LLVM's Intel syntax has no 32-bit far jump form) */
    .byte 0xea
    .long boot_long_mode
    .word 0x08

    .code64
boot_long_mode:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor eax, eax
    mov fs, ax
    mov gs, ax

    mov r12d, esi                /* start_info, zero-extended */
    mov rdi, offset __bss_start
    mov rcx, offset __bss_end
    sub rcx, rdi
    xor eax, eax
    rep stosb

    mov rsp, offset boot_stack_top
    xor ebp, ebp
    mov rdi, r12
    call kmain
5:  hlt
    jmp 5b

    .section .bss
    .p2align 12
boot_stack:
    .fill 65536, 1, 0
boot_stack_top:
"#
);

/// `hvm_start_info` from Xen's public/arch-x86/hvm/start_info.h (version 1).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct StartInfo {
    pub magic: u32,
    pub version: u32,
    pub flags: u32,
    pub nr_modules: u32,
    pub modlist_paddr: u64,
    pub cmdline_paddr: u64,
    pub rsdp_paddr: u64,
    pub memmap_paddr: u64,
    pub memmap_entries: u32,
    pub reserved: u32,
}

pub const START_INFO_MAGIC: u32 = 0x336e_c578;

/// ACPI Root System Description Pointer (the `rsdp_paddr` of start_info).
#[repr(C, packed)]
pub struct Rsdp {
    pub signature: [u8; 8],
    pub checksum: u8,
    pub oem_id: [u8; 6],
    pub revision: u8,
    pub rsdt_addr: u32,
}

/// ACPI Root System Description Table: 32-bit entry pointers follow the header.
#[repr(C, packed)]
pub struct Rsdt {
    pub signature: [u8; 4],
    pub length: u32,
    pub revision: u8,
    pub checksum: u8,
    pub oem_id: [u8; 6],
    pub oem_table_id: [u8; 8],
    pub oem_revision: u32,
    pub creator_id: u32,
    pub creator_revision: u32,
}

/// Any ACPI table header (the MADT is one; `signature` picks it out).
#[repr(C, packed)]
pub struct AcpiSdt {
    pub signature: [u8; 4],
    pub length: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModListEntry {
    pub paddr: u64,
    pub size: u64,
    pub cmdline_paddr: u64,
    pub reserved: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemMapEntry {
    pub addr: u64,
    pub size: u64,
    pub kind: u32, // 1 = usable RAM (E820 type)
    pub reserved: u32,
}

/// What the loader told us. Physical addresses below 4 GiB are identity-mapped.
pub struct BootInfo {
    pub cmdline: &'static str,
    /// The initramfs (`-initrd`), a newc cpio archive, if one was given.
    pub initrd: Option<&'static [u8]>,
    pub memmap: &'static [MemMapEntry],
}

unsafe fn cstr_at(paddr: u64) -> &'static str {
    if paddr == 0 {
        return "";
    }
    let p = paddr as *const u8;
    let mut n = 0;
    while *p.add(n) != 0 && n < 4096 {
        n += 1;
    }
    core::str::from_utf8(core::slice::from_raw_parts(p, n)).unwrap_or("")
}

/// # Safety
/// `paddr` must be the start_info pointer the PVH loader passed in `ebx`.
pub unsafe fn parse(paddr: u64) -> Option<BootInfo> {
    let si = &*(paddr as *const StartInfo);
    if si.magic != START_INFO_MAGIC {
        return None;
    }
    let initrd = if si.nr_modules > 0 && si.modlist_paddr != 0 {
        let m = &*(si.modlist_paddr as *const ModListEntry);
        Some(core::slice::from_raw_parts(m.paddr as *const u8, m.size as usize))
    } else {
        None
    };
    let memmap = if si.version >= 1 && si.memmap_paddr != 0 {
        core::slice::from_raw_parts(si.memmap_paddr as *const MemMapEntry, si.memmap_entries as usize)
    } else {
        &[]
    };
    Some(BootInfo { cmdline: cstr_at(si.cmdline_paddr), initrd, memmap })
}
