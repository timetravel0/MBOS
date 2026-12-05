.section .multiboot,"a"
.align 8
header:
.long 0xe85250d6
.long 0
.long header_end-header
.long -(0xe85250d6 + (header_end-header))
.short 0
.short 0
.long 8
header_end:

.section .text
.code32
.global _start
_start:
    cli
    cld
    lea esp, [stack_top]
    # Zero page tables explicitly, regardless of loader BSS behavior.
    lea edi, [pml4]
    xor eax, eax
    mov ecx, 5120
    rep stosd
    lea eax, [pdpt]
    or eax, 7
    mov dword ptr [pml4], eax
    lea eax, [pd]
    or eax, 7
    mov dword ptr [pdpt], eax
    lea edi, [pd]
    mov eax, 0x83
    mov ecx, 512
1:
    mov dword ptr [edi], eax
    add eax, 0x200000
    add edi, 8
    loop 1b
    # User-accessible ancestors, supervisor-only ordinary huge pages.
    lea eax, [user_code_pt]
    or eax, 7
    mov dword ptr [pd+8], eax
    lea eax, [user_stack_pt]
    or eax, 7
    mov dword ptr [pd+16], eax
    mov dword ptr [user_code_pt], 0x200005
    mov dword ptr [user_code_pt+8], 0x201005
    mov dword ptr [user_stack_pt], 0x400007
    mov dword ptr [user_stack_pt+4], 0x80000000
    mov eax, cr4
    or eax, 0x620
    mov cr4, eax
    lea eax, [pml4]
    mov cr3, eax
    mov ecx, 0xc0000080
    rdmsr
    or eax, 0x900
    wrmsr
    mov eax, cr0
    and eax, 0xfffffffb
    or eax, 0x80010002
    mov cr0, eax
    lgdt [gdt_ptr]
    # Far jump to 64-bit code segment, encoded for 32-bit bootstrap.
    .byte 0xea
    .long long_mode
    .short 8

.code64
long_mode:
    mov ax, 16
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor ax, ax
    mov fs, ax
    mov gs, ax
    lea rsp, [rip + stack_top]
    xor rbp, rbp
    call rust_main
2:
    cli
    hlt
    jmp 2b

.align 8
 .global gdt
gdt:
.quad 0
.quad 0x00af9a000000ffff
.quad 0x00cf92000000ffff
    .quad 0x00cff2000000ffff
    .quad 0x00affa000000ffff
    .quad 0
    .quad 0
gdt_end:
gdt_ptr:
.short gdt_end-gdt-1
.long gdt

.section .bss,"aw",@nobits
.align 4096
pml4: .skip 4096
pdpt: .skip 4096
pd: .skip 4096
.global user_code_pt
user_code_pt: .skip 4096
.global user_stack_pt
user_stack_pt: .skip 4096
.align 16
stack: .skip 65536
stack_top:
