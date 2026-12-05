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
s_close: .asciz "X"
