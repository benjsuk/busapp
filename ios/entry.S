// Platform entry stub. All application code and UIKit calls live in Rust.
.text
.globl _main
.p2align 2
_main:
    b _busapp_main
