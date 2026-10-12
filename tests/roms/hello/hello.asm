; hello.asm: Coconut's own test ROM and the Fruit Basket apps' golden (MIT, see LICENSE).
;
; A 4K NTSC cartridge: 262 lines a frame (3 VSYNC, 37 VBLANK, 192 picture, 30 overscan), twelve
; background bands, "HELLO" in the playfield (the right half repeats it), and a ball (player 0)
; that the left joystick moves; holding fire turns it red. With no input every frame is the same,
; so the frame after 60 frames is a fixed hash.
;
; Build: dasm hello.asm -f3 -I../common -ohello.a26   (scripts/build-test-roms.ps1 / .sh)

    processor 6502
    include "coconut.h"

    seg.u vars
    org $80
PosX    ds 1        ; ball's left edge, 0-152
PosY    ds 1        ; ball's top line in the picture, 0-176

    seg code
    org $F000

Reset:
    sei
    cld
    ldx #0
    txa
.clear:
    dex
    txs
    pha
    bne .clear          ; zeroes $00-$FF (TIA and RAM); leaves S = $FF
    lda #76
    sta PosX
    lda #88
    sta PosY

Frame:
    ; ---- VSYNC: 3 lines
    lda #2
    sta WSYNC
    sta VBLANK
    sta VSYNC
    sta WSYNC
    sta WSYNC
    sta WSYNC
    lda #0
    sta VSYNC

    ; ---- VBLANK: 37 lines, timed by the RIOT (43 x 64 cycles = 36.2 lines, then WSYNC)
    lda #43
    sta TIM64T

    lda SWCHA           ; left stick in D7-D4: right, left, down, up (0 = pushed)
    asl
    bcs .noRight
    inc PosX
.noRight:
    asl
    bcs .noLeft
    dec PosX
.noLeft:
    asl
    bcs .noDown
    inc PosY
.noDown:
    asl
    bcs .noUp
    dec PosY
.noUp:
    lda PosX            ; clamp: an underflow wraps to $FF, so test it as unsigned > 152
    cmp #153
    bcc .xOk
    cmp #200
    lda #0
    bcs .xSet           ; wrapped below 0
    lda #152
.xSet:
    sta PosX
.xOk:
    lda PosY
    cmp #177
    bcc .yOk
    cmp #220
    lda #0
    bcs .ySet
    lda #176
.ySet:
    sta PosY
.yOk:

    lda #$0E            ; white ball ...
    bit INPT4
    bmi .noFire
    lda #$46            ; ... red while fire is held
.noFire:
    sta COLUP0
    lda #$0E
    sta COLUPF

    lda PosX
    ldx #0
    jsr PosObject
    sta WSYNC
    sta HMOVE

.vblank:
    lda INTIM
    bne .vblank
    sta WSYNC
    sta VBLANK          ; A = 0: the beam is on

    ; ---- the picture: 192 lines, one pass of the loop each
    ldx #0
Line:
    sta WSYNC
    lda BgColor,x
    sta COLUBK
    lda TextPF0,x
    sta PF0
    lda TextPF1,x
    sta PF1
    lda TextPF2,x
    sta PF2
    txa
    sec
    sbc PosY
    cmp #16
    bcs .noBall
    tay
    lda Ball,y
    sta GRP0
    jmp .next
.noBall:
    lda #0
    sta GRP0
.next:
    inx
    cpx #192
    bne Line

    ; ---- overscan: 30 lines
    sta WSYNC
    lda #2
    sta VBLANK
    lda #0
    sta GRP0
    sta PF0
    sta PF1
    sta PF2
    lda #35
    sta TIM64T
.overscan:
    lda INTIM
    bne .overscan
    jmp Frame

; Places object X (0 = player 0 ... 4 = ball) at horizontal position A: a coarse RESxx after
; dividing by 15 on the line's clock, then the remainder as a fine HMxx for the HMOVE that follows.
PosObject:
    sta WSYNC
    sec
.div:
    sbc #15
    bcs .div
    eor #7
    asl
    asl
    asl
    asl
    sta HMP0,x
    sta RESP0,x
    rts

    align 256
    include "tables.inc"

    org $FFFC
    .word Reset         ; reset vector
    .word Reset         ; BRK vector
