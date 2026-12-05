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
    # Full integer trap frame; first nine slots are caller-saved.
    push r15
    push r14
    push r13
    push r12
    push rbp
    push rbx
    push r11
    push r10
    push r9
    push r8
    push rdx
    push rcx
    push rsi
    push rdi
    push rax
    lea rcx,[rsp+120]
    mov rdx,rsi
    mov rsi,rdi
    mov rdi,rax
    call rust_syscall
    cmp rax,-2
    je probe_switch
    # Rust writes the saved RAX slot for an app switch, and returns -3
    # to preserve the selected frame. Ordinary syscall return is in RAX.
    cmp rax,-3
    je restore_frame
    mov [rsp],rax
    jmp restore_frame
probe_switch:
    add rsp,120
    jmp clear_context
.global timer_entry
timer_entry:
    cld
    push r15
    push r14
    push r13
    push r12
    push rbp
    push rbx
    push r11
    push r10
    push r9
    push r8
    push rdx
    push rcx
    push rsi
    push rdi
    push rax
    lea rdi,[rsp+120]
    call rust_timer
restore_frame:
    pop rax
    pop rdi
    pop rsi
    pop rcx
    pop rdx
    pop r8
    pop r9
    pop r10
    pop r11
    pop rbx
    pop rbp
    pop r12
    pop r13
    pop r14
    pop r15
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
    mov eax,33
    mov edi,1
    mov esi,4
    int 0x80
    cmp rax,-1
    jne extra_present
    # Project progress: id4 kind1, new value25.
    mov eax,32
    mov edi,1
    movabs rsi,(25 | (4<<30) | (1<<36))
    int 0x80
    cmp rax,3
    jne user_fail
    # Engineering test: id5 kind2, boolean pass.
    mov eax,32
    mov edi,1
    movabs rsi,(1 | (5<<30) | (2<<36))
    int 0x80
    cmp rax,4
    jne user_fail
    mov eax,32
    mov edi,1
    movabs rsi,(75 | (4<<30) | (1<<36) | (3<<38))
    int 0x80
    cmp rax,5
    jne user_fail
extra_present:
    mov eax,33
    mov edi,1
    mov esi,4
    int 0x80
    movabs rdx,(75 | (1<<30) | (5<<32))
    cmp rax,rdx
    jne user_fail
    mov eax,33
    mov edi,1
    mov esi,5
    int 0x80
    movabs rdx,(1 | (2<<30) | (4<<32))
    cmp rax,rdx
    jne user_fail
    # Stale revision and invalid boolean must not append.
    mov eax,32
    mov edi,1
    movabs rsi,(50 | (4<<30) | (1<<36) | (3<<38))
    int 0x80
    cmp rax,-1
    jne user_fail
    mov eax,32
    mov edi,1
    movabs rsi,(2 | (5<<30) | (2<<36) | (4<<38))
    int 0x80
    cmp rax,-1
    jne user_fail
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
    mov eax,33
    mov edi,3
    mov esi,4
    int 0x80
    cmp rax,-1
    jne user_fail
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
