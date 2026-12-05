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
.macro rect x,y,w,h,c
    movabs rsi, (\x | (\y<<10) | (\w<<20) | (\h<<30) | (\c<<40))
    mov eax,20
    int 0x80
.endm
.macro label x,y,c,s
    mov edi,(\x | (\y<<10) | (\c<<20))
    lea rsi,[rip+\s]
    mov eax,21
    int 0x80
.endm
.macro field x,y,c,n
    mov esi,\n
    mov eax,19
    int 0x80
    mov rsi,rax
    mov edi,(\x | (\y<<10) | (\c<<20))
    mov eax,22
    int 0x80
.endm
.global workspace_entry
workspace_entry:
    xor r12d,r12d
    mov r13d,1
    call render
    mov eax,16
    int 0x80
workspace_loop:
    mov eax,17
    int 0x80
    cmp rax,7
    je next_view
    cmp rax,8
    je history_view
    cmp rax,6
    je send_event
    cmp r12,3
    jne send_event
    cmp rax,1
    je history_next
    cmp rax,2
    je history_prev
    jmp workspace_loop
next_view:
    inc r12
    and r12,3
    jmp redraw
history_view:
    mov r12d,3
    jmp redraw
history_next:
    mov esi,2
    mov eax,19
    int 0x80
    cmp r13,rax
    jae redraw
    inc r13
    jmp redraw
history_prev:
    cmp r13,1
    jbe redraw
    dec r13
    jmp redraw
send_event:
    # Report/contract views are read-only; edits occur only on Budget.
    test r12,r12
    jz event_ok
    cmp rax,6
    jne workspace_loop
event_ok:
    mov rsi,rax
    mov eax,18
    mov edi,1
    int 0x80
redraw:
    call render
    jmp workspace_loop
render:
    rect 0,0,640,480,0
    rect 0,0,640,52,1
    label 18,10,4,s_title
    label 18,30,3,s_sub
    rect 12,66,172,354,1
    label 24,80,4,s_objects
    label 24,110,3,s_budget
    label 24,144,3,s_report
    label 24,178,3,s_contract
    label 24,212,3,s_history
    label 24,280,4,s_rights
    label 24,304,3,s_rw
    # Active selection bar.
    cmp r12,0
    je budget_view
    cmp r12,1
    je report_view
    cmp r12,2
    je contract_view
    jmp history_panel
budget_view:
    rect 12,106,5,22,4
    label 206,80,4,s_budget_head
    label 206,110,3,s_current
    field 390,110,5,0
    label 206,136,3,s_revision
    field 390,136,3,2
    rect 198,170,430,100,2
    label 210,180,4,s_rel
    label 210,206,3,s_live
    field 426,206,5,0
    label 210,232,3,s_pin
    field 426,232,3,1
    label 206,288,4,s_edit
    label 206,314,3,s_draft
    field 390,314,3,3
    mov esi,4
    mov eax,19
    int 0x80
    test rax,rax
    jz status_line
    rect 198,342,430,76,6
    label 210,350,0,s_review
    label 210,372,0,s_live
    field 426,372,0,3
    label 210,394,0,s_pin
    field 426,394,0,1
    jmp status_line
report_view:
    rect 12,140,5,22,4
    label 206,80,4,s_report_head
    label 206,120,3,s_source
    label 206,150,3,s_live
    field 426,150,5,0
    label 206,180,3,s_revision
    field 426,180,3,2
    label 206,230,3,s_readonly
    jmp status_line
contract_view:
    rect 12,174,5,22,4
    label 206,80,4,s_contract_head
    label 206,120,3,s_source
    label 206,150,3,s_pin
    field 426,150,5,1
    label 206,180,3,s_pinned_rev
    label 206,230,3,s_readonly
    jmp status_line
history_panel:
    rect 12,208,5,22,4
    label 206,80,4,s_history_head
    label 206,120,3,s_revision
    mov rsi,r13
    mov edi,(426 | (120<<10) | (3<<20))
    mov eax,22
    int 0x80
    mov rsi,r13
    mov eax,23
    int 0x80
    mov rsi,rax
    mov edi,(426 | (150<<10) | (5<<20))
    mov eax,22
    int 0x80
    label 206,150,3,s_current
    label 206,190,3,s_history_help
status_line:
    mov esi,5
    mov eax,19
    int 0x80
    cmp rax,1
    je status_committed
    cmp rax,2
    je status_denied
    cmp rax,3
    je status_cancelled
    label 206,430,4,s_ready
    jmp footer
status_committed:
    label 206,430,5,s_committed
    jmp footer
status_denied:
    label 206,430,7,s_denied
    jmp footer
status_cancelled:
    label 206,430,4,s_cancelled
footer:
    rect 0,454,640,26,1
    label 12,460,3,s_footer
    ret
s_title: .asciz "MBOS / MODEL WORKSPACE"
s_sub: .asciz "ONE SOURCE OF TRUTH / OFFLINE"
s_objects: .asciz "OBJECTS"
s_budget: .asciz "BUDGET"
s_report: .asciz "REPORT"
s_contract: .asciz "CONTRACT"
s_history: .asciz "HISTORY"
s_rights: .asciz "AUTHORITY"
s_rw: .asciz "READ/WRITE"
s_budget_head: .asciz "BUDGET / EUR"
s_current: .asciz "VALUE EUR"
s_revision: .asciz "REVISION"
s_rel: .asciz "RELATIONSHIPS"
s_live: .asciz "REPORT LIVE"
s_pin: .asciz "CONTRACT PINNED"
s_edit: .asciz "EDIT / IMPACT"
s_draft: .asciz "DRAFT EUR"
s_review: .asciz "REVIEW - NOT COMMITTED"
s_report_head: .asciz "REPORT / LIVE"
s_contract_head: .asciz "CONTRACT / PINNED"
s_source: .asciz "SOURCE: BUDGET"
s_pinned_rev: .asciz "PINNED REVISION 1"
s_readonly: .asciz "READ ONLY PROJECTION"
s_history_head: .asciz "JOURNAL / HISTORY"
s_history_help: .asciz "+/- SELECT REVISION"
s_ready: .asciz "READY"
s_committed: .asciz "COMMITTED TO JOURNAL"
s_denied: .asciz "REVIEW REQUIRED"
s_cancelled: .asciz "CANCELLED"
s_footer: .asciz "TAB VIEW  H HISTORY  +/- EDIT  P REVIEW  ENTER OK  Q"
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
