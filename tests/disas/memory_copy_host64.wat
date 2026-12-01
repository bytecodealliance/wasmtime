;;! target = 'x86_64'
;;! test = 'optimize'

(module
  (memory $m32_a 1)
  (memory $m32_b 1)
  (memory $m64_a i64 1)
  (memory $m64_b i64 1)

  (func $m32_to_same (param i32 i32 i32)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m32_a $m32_a
  )

  (func $m32_to_m32 (param i32 i32 i32)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m32_b $m32_a
  )

  (func $m32_to_m64 (param i64 i32 i32)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m64_a $m32_a
  )

  (func $m64_to_same (param i64 i64 i64)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m64_a $m64_a
  )

  (func $m64_to_m64 (param i64 i64 i64)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m64_b $m64_a
  )

  (func $m64_to_m32 (param i32 i64 i32)
    local.get 0
    local.get 1
    local.get 2
    memory.copy $m32_a $m64_a
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @0042                               v5 = load.i64 notrap aligned region3 v0+88
;; @0042                               v6 = uextend.i64 v2
;; @0042                               v7 = uextend.i64 v4
;; @0042                               v10 = iadd v6, v7
;; @0042                               v11 = icmp ugt v10, v5
;; @0042                               trapnz v11, heap_oob
;; @0042                               v20 = uextend.i64 v3
;; @0042                               v24 = iadd v20, v7
;; @0042                               v25 = icmp ugt v24, v5
;; @0042                               trapnz v25, heap_oob
;;                                     v38 = iconst.i64 0
;; @0042                               v12 = load.i64 notrap aligned readonly can_move region2 v0+80
;; @0042                               v16 = iadd v12, v6
;; @0042                               v18 = select_spectre_guard v11, v38, v16  ; v38 = 0
;; @0042                               v30 = iadd v12, v20
;; @0042                               v32 = select_spectre_guard v25, v38, v30  ; v38 = 0
;; @0042                               v35 = select_spectre_guard v11, v38, v7  ; v38 = 0
;; @0042                               v37 = select_spectre_guard v25, v38, v35  ; v38 = 0
;; @0042                               call fn0(v0, v18, v32, v37)
;; @0046                               jump block1
;;
;;                                 block1:
;; @0046                               return
;; }
;;
;; function u0:1(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @004f                               v5 = load.i64 notrap aligned region3 v0+104
;; @004f                               v6 = uextend.i64 v2
;; @004f                               v7 = uextend.i64 v4
;; @004f                               v10 = iadd v6, v7
;; @004f                               v11 = icmp ugt v10, v5
;; @004f                               trapnz v11, heap_oob
;; @004f                               v19 = load.i64 notrap aligned region3 v0+88
;; @004f                               v20 = uextend.i64 v3
;; @004f                               v24 = iadd v20, v7
;; @004f                               v25 = icmp ugt v24, v19
;; @004f                               trapnz v25, heap_oob
;;                                     v38 = iconst.i64 0
;; @004f                               v12 = load.i64 notrap aligned readonly can_move region2 v0+96
;; @004f                               v16 = iadd v12, v6
;; @004f                               v18 = select_spectre_guard v11, v38, v16  ; v38 = 0
;; @004f                               v26 = load.i64 notrap aligned readonly can_move region2 v0+80
;; @004f                               v30 = iadd v26, v20
;; @004f                               v32 = select_spectre_guard v25, v38, v30  ; v38 = 0
;; @004f                               v35 = select_spectre_guard v11, v38, v7  ; v38 = 0
;; @004f                               v37 = select_spectre_guard v25, v38, v35  ; v38 = 0
;; @004f                               call fn0(v0, v18, v32, v37)
;; @0053                               jump block1
;;
;;                                 block1:
;; @0053                               return
;; }
;;
;; function u0:2(i64 vmctx, i64, i64, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i32, v4: i32):
;; @005c                               v6 = load.i64 notrap aligned region3 v0+120
;; @005c                               v5 = uextend.i64 v4
;; @005c                               v7 = uadd_overflow_trap v2, v5, heap_oob
;; @005c                               v8 = icmp ugt v7, v6
;; @005c                               trapnz v8, heap_oob
;; @005c                               v11 = load.i64 notrap aligned can_move region2 v0+112
;; @005c                               v17 = load.i64 notrap aligned region3 v0+88
;; @005c                               v18 = uextend.i64 v3
;; @005c                               v22 = iadd v18, v5
;; @005c                               v23 = icmp ugt v22, v17
;; @005c                               trapnz v23, heap_oob
;; @005c                               v9 = icmp ult v7, v2
;; @005c                               v10 = bor v8, v9
;;                                     v36 = iconst.i64 0
;; @005c                               v14 = iadd v11, v2
;; @005c                               v16 = select_spectre_guard v10, v36, v14  ; v36 = 0
;; @005c                               v24 = load.i64 notrap aligned readonly can_move region2 v0+80
;; @005c                               v28 = iadd v24, v18
;; @005c                               v30 = select_spectre_guard v23, v36, v28  ; v36 = 0
;; @005c                               v33 = select_spectre_guard v10, v36, v5  ; v36 = 0
;; @005c                               v35 = select_spectre_guard v23, v36, v33  ; v36 = 0
;; @005c                               call fn0(v0, v16, v30, v35)
;; @0060                               jump block1
;;
;;                                 block1:
;; @0060                               return
;; }
;;
;; function u0:3(i64 vmctx, i64, i64, i64, i64) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i64, v4: i64):
;; @0069                               v5 = load.i64 notrap aligned region3 v0+120
;; @0069                               v6 = uadd_overflow_trap v2, v4, heap_oob
;; @0069                               v7 = icmp ugt v6, v5
;; @0069                               trapnz v7, heap_oob
;; @0069                               v10 = load.i64 notrap aligned can_move region2 v0+112
;; @0069                               v17 = uadd_overflow_trap v3, v4, heap_oob
;; @0069                               v18 = icmp ugt v17, v5
;; @0069                               trapnz v18, heap_oob
;; @0069                               v8 = icmp ult v6, v2
;; @0069                               v9 = bor v7, v8
;;                                     v31 = iconst.i64 0
;; @0069                               v13 = iadd v10, v2
;; @0069                               v15 = select_spectre_guard v9, v31, v13  ; v31 = 0
;; @0069                               v19 = icmp ult v17, v3
;; @0069                               v20 = bor v18, v19
;; @0069                               v24 = iadd v10, v3
;; @0069                               v26 = select_spectre_guard v20, v31, v24  ; v31 = 0
;; @0069                               v28 = select_spectre_guard v9, v31, v4  ; v31 = 0
;; @0069                               v30 = select_spectre_guard v20, v31, v28  ; v31 = 0
;; @0069                               call fn0(v0, v15, v26, v30)
;; @006d                               jump block1
;;
;;                                 block1:
;; @006d                               return
;; }
;;
;; function u0:4(i64 vmctx, i64, i64, i64, i64) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i64, v4: i64):
;; @0076                               v5 = load.i64 notrap aligned region3 v0+136
;; @0076                               v6 = uadd_overflow_trap v2, v4, heap_oob
;; @0076                               v7 = icmp ugt v6, v5
;; @0076                               trapnz v7, heap_oob
;; @0076                               v10 = load.i64 notrap aligned can_move region2 v0+128
;; @0076                               v16 = load.i64 notrap aligned region3 v0+120
;; @0076                               v17 = uadd_overflow_trap v3, v4, heap_oob
;; @0076                               v18 = icmp ugt v17, v16
;; @0076                               trapnz v18, heap_oob
;; @0076                               v21 = load.i64 notrap aligned can_move region2 v0+112
;; @0076                               v8 = icmp ult v6, v2
;; @0076                               v9 = bor v7, v8
;;                                     v31 = iconst.i64 0
;; @0076                               v13 = iadd v10, v2
;; @0076                               v15 = select_spectre_guard v9, v31, v13  ; v31 = 0
;; @0076                               v19 = icmp ult v17, v3
;; @0076                               v20 = bor v18, v19
;; @0076                               v24 = iadd v21, v3
;; @0076                               v26 = select_spectre_guard v20, v31, v24  ; v31 = 0
;; @0076                               v28 = select_spectre_guard v9, v31, v4  ; v31 = 0
;; @0076                               v30 = select_spectre_guard v20, v31, v28  ; v31 = 0
;; @0076                               call fn0(v0, v15, v26, v30)
;; @007a                               jump block1
;;
;;                                 block1:
;; @007a                               return
;; }
;;
;; function u0:5(i64 vmctx, i64, i32, i64, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 603979776 "VMMemoryDefinition+0x0"
;;     region3 = 603979784 "VMMemoryDefinition+0x8"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i64, v4: i32):
;; @0083                               v6 = load.i64 notrap aligned region3 v0+88
;; @0083                               v7 = uextend.i64 v2
;; @0083                               v5 = uextend.i64 v4
;; @0083                               v11 = iadd v7, v5
;; @0083                               v12 = icmp ugt v11, v6
;; @0083                               trapnz v12, heap_oob
;; @0083                               v20 = load.i64 notrap aligned region3 v0+120
;; @0083                               v21 = uadd_overflow_trap v3, v5, heap_oob
;; @0083                               v22 = icmp ugt v21, v20
;; @0083                               trapnz v22, heap_oob
;; @0083                               v25 = load.i64 notrap aligned can_move region2 v0+112
;;                                     v36 = iconst.i64 0
;; @0083                               v13 = load.i64 notrap aligned readonly can_move region2 v0+80
;; @0083                               v17 = iadd v13, v7
;; @0083                               v19 = select_spectre_guard v12, v36, v17  ; v36 = 0
;; @0083                               v23 = icmp ult v21, v3
;; @0083                               v24 = bor v22, v23
;; @0083                               v28 = iadd v25, v3
;; @0083                               v30 = select_spectre_guard v24, v36, v28  ; v36 = 0
;; @0083                               v33 = select_spectre_guard v12, v36, v5  ; v36 = 0
;; @0083                               v35 = select_spectre_guard v24, v36, v33  ; v36 = 0
;; @0083                               call fn0(v0, v19, v30, v35)
;; @0087                               jump block1
;;
;;                                 block1:
;; @0087                               return
;; }
