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
    movabs rsi,(\x | (\y<<10) | (\w<<20) | (\h<<30) | (\c<<40))
    add rsi,r14
    mov eax,20
    int 0x80
.endm
.macro label x,y,c,s
    mov edi,(\x | (\y<<10) | (\c<<20))
    add edi,r14d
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
    add edi,r14d
    mov eax,22
    int 0x80
.endm

.macro button x,y,w,c,s
    rect \x,\y,\w,26,\c
    label (\x+5),(\y+6),3,\s
.endm
.macro numberfield x,y,w,n
    rect \x,\y,\w,26,2
    field (\x+10),(\y+6),3,\n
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
    cmp rax,14
    je send_event
    cmp rax,30
    jb window_event
    cmp rax,41
    jbe send_event
window_event:
    cmp rax,9
    je redraw
    cmp rax,10
    jb keyboard_event
    cmp rax,13
    ja workspace_loop
    sub rax,10
    mov r12,rax
    jmp redraw
keyboard_event:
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
    mov rsi,r12
    mov eax,26
    int 0x80
    xor r14d,r14d
    rect 0,0,640,480,0
    rect 0,0,640,52,1
    label 18,10,4,s_title
    label 18,30,3,s_sub
    # Paint lower window first and focused window last.
    mov eax,25
    int 0x80
    test rax,rax
    jz focus_left
    call left_window
    call right_window
    jmp taskbar
focus_left:
    call right_window
    call left_window
taskbar:
    xor r14d,r14d
    rect 0,454,640,26,1
    rect 8,456,154,22,2
    label 14,460,3,s_objects
    rect 178,456,164,22,2
    label 184,460,3,s_inspector
    label 365,460,3,s_footer
    mov eax,27
    int 0x80
    ret
left_window:
    xor esi,esi
    mov eax,24
    int 0x80
    test rax,0x100000
    jz left_done
    mov r15,rax
    mov r14,rax
    and r14d,0xfffff
    call window_frame
    label 8,5,3,s_objects
    rect 8,42,156,28,2
    label 16,49,3,s_budget
    rect 8,76,156,28,2
    label 16,83,3,s_report
    rect 8,110,156,28,2
    label 16,117,3,s_contract
    rect 8,144,156,28,2
    label 16,151,3,s_history
    label 12,220,4,s_rights
    label 12,244,3,s_rw
left_done:
    ret
right_window:
    mov esi,1
    mov eax,24
    int 0x80
    test rax,0x100000
    jz right_done
    mov r15,rax
    mov r14,rax
    and r14d,0xfffff
    call window_frame
    label 10,5,3,s_inspector
    cmp r12,0
    je budget_view
    cmp r12,1
    je report_view
    cmp r12,2
    je contract_view
    jmp history_panel
budget_view:
    label 12,34,4,s_budget_head
    label 12,60,3,s_current
    field 192,60,5,0
    label 12,84,3,s_revision
    field 192,84,3,2
    rect 8,112,414,86,2
    label 16,120,4,s_rel
    label 16,144,3,s_live
    field 230,144,5,0
    label 16,168,3,s_pin
    field 230,168,3,1
    label 12,212,4,s_edit
    label 12,236,3,s_draft
    numberfield 180,230,234,3
    mov esi,6
    mov eax,19
    int 0x80
    test rax,rax
    jz draft_not_focused
    rect 180,254,234,2,4
draft_not_focused:
    mov esi,4
    mov eax,19
    int 0x80
    test rax,rax
    jz status_line
    rect 8,260,414,42,6
    label 16,266,0,s_review
    label 16,284,0,s_live
    field 230,284,0,3
    jmp buttons
report_view:
    label 12,40,4,s_report_head
    label 12,80,3,s_source
    label 12,116,3,s_live
    field 230,116,5,0
    label 12,150,3,s_revision
    field 230,150,3,2
    label 12,220,3,s_readonly
    jmp status_line
contract_view:
    label 12,40,4,s_contract_head
    label 12,80,3,s_source
    label 12,116,3,s_pin
    field 230,116,5,1
    label 12,150,3,s_pinned_rev
    label 12,220,3,s_readonly
    jmp status_line
history_panel:
    label 12,40,4,s_history_head
    label 12,80,3,s_revision
    mov rsi,r13
    mov edi,(230 | (80<<10) | (3<<20))
    add edi,r14d
    mov eax,22
    int 0x80
    mov rsi,r13
    mov eax,23
    int 0x80
    mov rsi,rax
    mov edi,(230 | (116<<10) | (5<<20))
    add edi,r14d
    mov eax,22
    int 0x80
    label 12,116,3,s_current
    label 12,180,3,s_history_help
    rect 10,316,55,26,2
    label 31,322,3,s_minus
    rect 70,316,55,26,2
    label 91,322,3,s_plus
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
    label 12,280,4,s_ready
    jmp maybe_buttons
status_committed:
    label 12,280,5,s_committed
    jmp maybe_buttons
status_denied:
    label 12,280,7,s_denied
    jmp maybe_buttons
status_cancelled:
    label 12,280,4,s_cancelled
maybe_buttons:
    test r12,r12
    jnz right_done
buttons:
    rect 10,316,55,26,2
    label 31,322,3,s_minus
    rect 70,316,55,26,2
    label 91,322,3,s_plus
    button 130,316,115,4,s_preview
    button 250,316,95,5,s_commit
    button 350,316,70,2,s_cancel
right_done:
    ret
# Shared window chrome. r15 carries geometry; r14 is packed origin.
window_frame:
    mov rsi,r15
    shr rsi,22
    and esi,0xfffff
    shl rsi,20
    add rsi,r14
    movabs rax,(1<<40)
    or rsi,rax
    mov eax,20
    int 0x80
    mov rsi,r15
    shr rsi,22
    and esi,1023
    shl rsi,20
    add rsi,r14
    movabs rax,((24<<30)|(4<<40))
    or rsi,rax
    mov eax,20
    int 0x80
    # Close and maximize glyphs aligned with right edge.
    mov rdi,r15
    shr rdi,22
    and edi,1023
    sub edi,22
    add edi,r14d
    add edi,((5<<10)|(3<<20))
    lea rsi,[rip+s_close]
    mov eax,21
    int 0x80
    mov rdi,r15
    shr rdi,22
    and edi,1023
    sub edi,46
    add edi,r14d
    # ADD (not OR) for the y-coordinate, since origin is nonzero.
    add edi,((5<<10)|(3<<20))
    lea rsi,[rip+s_max]
    mov eax,21
    int 0x80
    # Visible resize grip, bottom-right corner.
    mov rsi,r15
    shr rsi,22
    and esi,1023
    sub esi,10
    mov rax,r15
    shr rax,32
    and eax,1023
    sub eax,10
    shl rax,10
    add rsi,rax
    add rsi,r14
    movabs rax,((8<<20)|(8<<30)|(3<<40))
    or rsi,rax
    mov eax,20
    int 0x80
    ret
s_max: .asciz "+"
s_title: .asciz "MBOS / MODEL DESKTOP"
s_sub: .asciz "ONE SOURCE OF TRUTH / OFFLINE"
s_objects: .asciz "OBJECTS"
s_inspector: .asciz "INSPECTOR"
s_close: .asciz "X"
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
s_minus: .asciz "-"
s_plus: .asciz "+"
s_preview: .asciz "REVIEW"
s_commit: .asciz "COMMIT"
s_cancel: .asciz "RESET"
s_footer: .asciz "TAB VIEW / Q EXIT"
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
