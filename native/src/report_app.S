
.section .report_text,"ax"
.global report_entry
report_entry:
    cmp qword ptr [0x400000],0
    jne report_fail
    mov eax,1
    mov edi,1
    int 0x80
    cmp rax,-1
    jne report_fail
    mov eax,2
    mov edi,3
    mov esi,99999
    int 0x80
    cmp rax,-1
    jne report_fail
    mov qword ptr [0x400000],0x524550
    mov r12d,0x1234
    mov r10d,0x5678
    mov r11d,0x9abc
busy_slice:
    mov ecx,8192
1:  pause
    dec ecx
    jnz 1b
    cmp r10d,0x5678
    jne report_fail
    cmp r11d,0x9abc
    jne report_fail
    mov eax,31
    int 0x80
    test rax,rax
    jz busy_slice
    mov eax,30
    int 0x80
    cmp r12d,0x1234
    jne report_fail
    cmp qword ptr [0x400000],0x524550
    jne report_fail
    mov eax,1
    mov edi,3
    int 0x80
    mov rsi,rax
    mov eax,29
    int 0x80
report_fail:
    mov eax,255
    int 0x80
1:  jmp 1b
