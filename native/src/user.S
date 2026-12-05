.section .text
.code64
.global enter_user
enter_user:
    # IRET frame, IF=0, no IOPL, fixed user stack and entry.
    push 0x1b
    push 0x401000
    push 2
    push 0x23
    lea rax, [rip + user_entry]
    push rax
    iretq

.global syscall_entry
syscall_entry:
    cld
    # Stack from TSS: RIP, CS, RFLAGS, RSP, SS.
    # Preserve user RAX (request number), RDI (integer argument).
    mov rsi, rdi
    mov rdi, rax
    mov rdx, rsp
    sub rsp, 8
    call rust_syscall
    add rsp, 8
    iretq

.global page_fault_entry
page_fault_entry:
    cld
    # Error code, RIP, CS, RFLAGS, RSP, SS.
    mov rdi, rsp
    mov rsi, cr2
    call rust_page_fault
    add rsp, 8
    iretq

.global general_fault_entry
general_fault_entry:
    cli
    cld
    and rsp, -16
    call rust_bad_fault
1:  hlt
    jmp 1b

.section .user_text,"ax"
.global user_entry
user_entry:
    mov eax, 1
    int 0x80
    cmp rax, 50000
    jne user_fail
    mov eax, 2
    mov edi, 60000
    int 0x80
    cmp rax, 0
    jne user_fail
    mov eax, 1
    int 0x80
    cmp rax, 60000
    jne user_fail
    # Attempt to read supervisor memory at a mapped kernel address.
.global user_forbidden
user_forbidden:
    mov rax, qword ptr [0x100000]
.global user_after_fault
user_after_fault:
    mov eax, 3
    int 0x80
user_fail:
    mov eax, 255
    int 0x80
2:  jmp 2b

.section .user_stack,"aw",@nobits
.skip 4096
