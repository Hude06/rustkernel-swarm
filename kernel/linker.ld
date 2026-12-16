/* rustkernel is loaded by QEMU's PVH loader (-kernel <elf>) at its physical
   link address and entered in 32-bit protected mode at _pvh_start (see the
   Xen PHYS32_ENTRY note in src/boot.rs). */
ENTRY(_pvh_start)

PHDRS
{
    text   PT_LOAD FLAGS(5);   /* r-x */
    rodata PT_LOAD FLAGS(4);   /* r-- */
    data   PT_LOAD FLAGS(6);   /* rw- */
    note   PT_NOTE;
    tramp  PT_LOAD FLAGS(5);   /* r-x: the AP trampoline at 0x8000 */
}

SECTIONS
{
    /* The AP bring-up trampoline: QEMU starts every AP here (SIPI vector
       0x80) in 32-bit real mode. */
    . = 0x8000;
    .tramp : ALIGN(16) {
        *(.tramp)
    } :tramp

    . = 1M;
    __kernel_start = .;

    .text : ALIGN(4K) {
        KEEP(*(.text.boot))
        *(.text .text.*)
    } :text

    .rodata : ALIGN(4K) {
        *(.rodata .rodata.*)
    } :rodata

    .note.Xen : ALIGN(4) {
        KEEP(*(.note.Xen))
    } :rodata :note

    .data : ALIGN(4K) {
        *(.data.boot)
        *(.data .data.*)
    } :data

    .bss (NOLOAD) : ALIGN(4K) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        __bss_end = .;
    } :data

    . = ALIGN(4K);
    __kernel_end = .;

    /DISCARD/ : {
        *(.eh_frame*)
        *(.comment)
    }
}
