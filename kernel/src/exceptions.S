.section .text

.macro VECTOR index, error=0
exception_\index:
    .if !\error
        push 0
    .endif
    push \index
    jmp exception_common
.endm

VECTOR 0
VECTOR 1
VECTOR 2
VECTOR 3
VECTOR 4
VECTOR 5
VECTOR 6
VECTOR 7
VECTOR 8, 1
VECTOR 9
VECTOR 10, 1
VECTOR 11, 1
VECTOR 12, 1
VECTOR 13, 1
VECTOR 14, 1
VECTOR 15
VECTOR 16
VECTOR 17, 1
VECTOR 18
VECTOR 19
VECTOR 20
VECTOR 21, 1
VECTOR 22
VECTOR 23
VECTOR 24
VECTOR 25
VECTOR 26
VECTOR 27
VECTOR 28
VECTOR 29, 1
VECTOR 30, 1
VECTOR 31

exception_common:
    cld
    mov rdi, [rsp]
    mov rsi, [rsp + 8]
    mov rdx, [rsp + 16]
    mov rcx, cr2
    and rsp, -16
    call chrono_exception
    ud2

.section .rodata
.p2align 3
.global chrono_exception_vectors
chrono_exception_vectors:
.irp index,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    .quad exception_\index
.endr
