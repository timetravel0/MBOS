ENTRY(_start)
SECTIONS {
  . = 1M;
  .multiboot ALIGN(8) : { KEEP(*(.multiboot)) }
  .text ALIGN(4K) : { *(.text .text.*) }
  .rodata ALIGN(4K) : { *(.rodata .rodata.*) }
  .data ALIGN(4K) : { *(.data .data.*) *(.got .got.*) }
  .bss ALIGN(4K) (NOLOAD) : { *(.bss .bss.*) *(COMMON) }
  ASSERT(. < 0x200000, "kernel exceeds bootstrap supervisor region")
  . = 0x200000;
  .user_text ALIGN(4K) : { KEEP(*(.user_text)) . = ALIGN(8192); }
  ASSERT(SIZEOF(.user_text) == 8192, "user code exceeds page")
  . = 0x202000;
  .report_text : { KEEP(*(.report_text)) . = ALIGN(4096); }
  ASSERT(SIZEOF(.report_text) == 4096, "report app exceeds page")
  . = 0x400000;
  .user_stack (NOLOAD) : { KEEP(*(.user_stack)) }
  ASSERT(SIZEOF(.user_stack) == 4096, "user stack must be one page")
  .second_stack (NOLOAD) : { KEEP(*(.second_stack)) }
  ASSERT(SIZEOF(.second_stack) == 4096, "second stack must be one page")
  /DISCARD/ : { *(.eh_frame*) *(.comment*) }
}
