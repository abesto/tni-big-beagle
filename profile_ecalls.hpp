// Profiler only. Instrument both SDK syscall stubs and inline calls without
// changing arguments, scratch registers or the stack visible to the host.
// Slot 0..79 corresponds to a7 = 480..559, slot 80 counts other SDK calls.
asm(R"(
.macro ecall
    addi sp,sp,-16
    sd t0,0(sp)
    sd t1,8(sp)
    addi t0,a7,-480
    sltiu t1,t0,80
    bnez t1,1f
    li t0,80
1:
    lla t1,bb_ecalls
    sh2add t0,t0,t1
    lw t1,0(t0)
    addiw t1,t1,1
    sw t1,0(t0)
    ld t1,8(sp)
    ld t0,0(sp)
    addi sp,sp,16
    .insn 4, 0x00000073
.endm
)");