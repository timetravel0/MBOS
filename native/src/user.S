.section .text
.code64
.global enter_user
enter_user:
    push 0x1b
    push 0x401000
    push 2
    push 0x23
    lea rax,[rip+user_entry]
    push rax
    jmp clear_context

.global syscall_entry
syscall_entry:
    cld
    mov rcx,rsp
    mov rdx,rsi
    mov rsi,rdi
    mov rdi,rax
    sub rsp,8
    call rust_syscall
    add rsp,8
    cmp rax,-2
    je clear_context
    xor edi,edi
    xor esi,esi
    xor edx,edx
    xor ecx,ecx
    xor r8d,r8d
    xor r9d,r9d
    xor r10d,r10d
    xor r11d,r11d
    iretq
clear_context:
    xor eax,eax
    xor edi,edi
    xor esi,esi
    xor edx,edx
    xor ecx,ecx
    xor r8d,r8d
    xor r9d,r9d
    xor r10d,r10d
    xor r11d,r11d
    xor ebx,ebx
    xor ebp,ebp
    xor r12d,r12d
    xor r13d,r13d
    xor r14d,r14d
    xor r15d,r15d
    iretq

.global page_fault_entry
page_fault_entry:
    cld
    mov rdi,rsp
    mov rsi,cr2
    call rust_page_fault
    add rsp,8
    xor eax,eax
    xor edi,edi
    xor esi,esi
    xor edx,edx
    xor ecx,ecx
    xor r8d,r8d
    xor r9d,r9d
    xor r10d,r10d
    xor r11d,r11d
    iretq

.global general_fault_entry
general_fault_entry:
    cli
    cld
    and rsp,-16
    call rust_bad_fault
1:  hlt
    jmp 1b

.section .user_text,"ax"
.global user_entry
user_entry:
    mov qword ptr [0x400000],12345
    mov eax,1
    mov edi,1
    int 0x80
    cmp rax,60000
    je already_updated
    cmp rax,50000
    jne user_fail
    mov eax,2
    mov edi,1
    mov esi,60000
    int 0x80
    test rax,rax
    jne user_fail
already_updated:
    mov eax,1
    mov edi,1
    int 0x80
    cmp rax,60000
    jne user_fail
    mov eax,4
    mov edi,2
    mov esi,60000
    int 0x80
    test rax,rax
    jne user_fail
.global user_forbidden
user_forbidden:
    mov rax,qword ptr [0x100000]
.global user_after_fault
user_after_fault:
    mov eax,3
    int 0x80
    jmp user_fail
.global user_b
user_b:
    cmp qword ptr [0x400000],0
    jne user_fail
    mov eax,1
    mov edi,1
    int 0x80
    cmp rax,-1
    jne user_fail
    mov eax,1
    mov edi,3
    int 0x80
    cmp rax,60000
    jne user_fail
    mov eax,2
    mov edi,3
    mov esi,90000
    int 0x80
    cmp rax,-1
    jne user_fail
    mov eax,5
    mov edi,4
    int 0x80
    cmp rax,60000
    jne user_fail
    mov eax,5
    mov edi,4
    int 0x80
    cmp rax,-1
    jne user_fail
.global user_other_stack
user_other_stack:
    mov rax,qword ptr [0x401000]
.global user_b_after_fault
user_b_after_fault:
    mov eax,6
    int 0x80
user_fail:
    mov eax,255
    int 0x80
2:  jmp 2b
.section .user_stack,"aw",@nobits
.skip 4096
.section .second_stack,"aw",@nobits
.skip 4096

.section .user_text,"ax"
.global workspace_entry
workspace_entry:
    mov eax,16
    int 0x80
workspace_loop:
    mov eax,17
    int 0x80
    mov rsi,rax
    mov eax,18
    mov edi,1
    int 0x80
    jmp workspace_loop
.section .text
.global enter_workspace
enter_workspace:
    push 0x1b
    push 0x401000
    push 2
    push 0x23
    lea rax,[rip+workspace_entry]
    push rax
    jmp clear_context
