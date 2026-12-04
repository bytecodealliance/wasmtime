;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (type $a (array (mut f64)))

  (func $fill-anything (param $a (ref $a)) (param $i i32) (param $v f64) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (local.get $v) (local.get $len))
  )

  (func $fill-zero (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (f64.const 0) (local.get $len))
  )

  (func $fill-bit-pattern (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (f64.const 1) (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, f64, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108896 "VMStoreContext+0x20"
;;     region3 = 67108904 "VMStoreContext+0x28"
;;     region4 = 536870912 "GcHeap"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: f64, v5: i32):
;; @0030                               trapz v2, user16
;; @0030                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0030                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @0030                               v6 = uextend.i64 v2
;; @0030                               v9 = iadd v8, v6
;; @0030                               v10 = iconst.i64 16
;; @0030                               v11 = iadd v9, v10  ; v10 = 16
;; @0030                               v12 = load.i32 user2 readonly region4 v11
;; @0030                               v14 = uextend.i64 v3
;; @0030                               v15 = uextend.i64 v5
;; @0030                               v18 = iadd v14, v15
;; @0030                               v13 = uextend.i64 v12
;; @0030                               v19 = icmp ugt v18, v13
;; @0030                               trapnz v19, user17
;; @0030                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v51 = iconst.i64 0
;; @0030                               v24 = iconst.i64 24
;; @0030                               v25 = iadd v9, v24  ; v24 = 24
;;                                     v53 = iconst.i64 3
;;                                     v54 = ishl v14, v53  ; v53 = 3
;; @0030                               v29 = iadd v25, v54
;; @0030                               v31 = select_spectre_guard v19, v51, v29  ; v51 = 0
;; @0030                               v34 = select_spectre_guard v19, v51, v15  ; v51 = 0
;;                                     v56 = ishl v34, v53  ; v53 = 3
;; @0030                               v42 = uadd_overflow_trap v31, v56, user2
;; @0030                               v41 = iadd v8, v40
;; @0030                               v43 = icmp ugt v42, v41
;; @0030                               trapnz v43, user2
;; @0030                               v46 = icmp eq v34, v51  ; v51 = 0
;; @0030                               v27 = iconst.i64 8
;; @0030                               v44 = iadd v31, v56
;; @0030                               brif v46, block3, block2(v31)
;;
;;                                 block2(v47: i64):
;; @0030                               store.f64 user2 little region4 v4, v47
;;                                     v58 = iconst.i64 8
;;                                     v59 = iadd v47, v58  ; v58 = 8
;; @0030                               v50 = icmp eq v59, v44
;; @0030                               brif v50, block3, block2(v59)
;;
;;                                 block3:
;; @0033                               jump block1
;;
;;                                 block1:
;; @0033                               return
;; }
;;
;; function u0:1(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108896 "VMStoreContext+0x20"
;;     region3 = 67108904 "VMStoreContext+0x28"
;;     region4 = 536870912 "GcHeap"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i32, i64) tail
;;     fn0 = colocated u805306368:2 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @0045                               trapz v2, user16
;; @0045                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0045                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @0045                               v6 = uextend.i64 v2
;; @0045                               v9 = iadd v8, v6
;; @0045                               v10 = iconst.i64 16
;; @0045                               v11 = iadd v9, v10  ; v10 = 16
;; @0045                               v12 = load.i32 user2 readonly region4 v11
;; @0045                               v14 = uextend.i64 v3
;; @0045                               v15 = uextend.i64 v4
;; @0045                               v18 = iadd v14, v15
;; @0045                               v13 = uextend.i64 v12
;; @0045                               v19 = icmp ugt v18, v13
;; @0045                               trapnz v19, user17
;; @0045                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v45 = iconst.i64 0
;; @0045                               v24 = iconst.i64 24
;; @0045                               v25 = iadd v9, v24  ; v24 = 24
;;                                     v47 = iconst.i64 3
;;                                     v48 = ishl v14, v47  ; v47 = 3
;; @0045                               v29 = iadd v25, v48
;; @0045                               v31 = select_spectre_guard v19, v45, v29  ; v45 = 0
;; @0045                               v34 = select_spectre_guard v19, v45, v15  ; v45 = 0
;;                                     v50 = ishl v34, v47  ; v47 = 3
;; @0045                               v42 = uadd_overflow_trap v31, v50, user2
;; @0045                               v41 = iadd v8, v40
;; @0045                               v43 = icmp ugt v42, v41
;; @0045                               trapnz v43, user2
;; @0045                               v44 = iconst.i32 0
;; @0045                               call fn0(v0, v31, v44, v50)  ; v44 = 0
;; @0048                               jump block1
;;
;;                                 block1:
;; @0048                               return
;; }
;;
;; function u0:2(i64 vmctx, i64, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108896 "VMStoreContext+0x20"
;;     region3 = 67108904 "VMStoreContext+0x28"
;;     region4 = 536870912 "GcHeap"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @005a                               trapz v2, user16
;; @005a                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @005a                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @005a                               v6 = uextend.i64 v2
;; @005a                               v9 = iadd v8, v6
;; @005a                               v10 = iconst.i64 16
;; @005a                               v11 = iadd v9, v10  ; v10 = 16
;; @005a                               v12 = load.i32 user2 readonly region4 v11
;; @005a                               v14 = uextend.i64 v3
;; @005a                               v15 = uextend.i64 v4
;; @005a                               v18 = iadd v14, v15
;; @005a                               v13 = uextend.i64 v12
;; @005a                               v19 = icmp ugt v18, v13
;; @005a                               trapnz v19, user17
;; @005a                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v51 = iconst.i64 0
;; @005a                               v24 = iconst.i64 24
;; @005a                               v25 = iadd v9, v24  ; v24 = 24
;;                                     v53 = iconst.i64 3
;;                                     v54 = ishl v14, v53  ; v53 = 3
;; @005a                               v29 = iadd v25, v54
;; @005a                               v31 = select_spectre_guard v19, v51, v29  ; v51 = 0
;; @005a                               v34 = select_spectre_guard v19, v51, v15  ; v51 = 0
;;                                     v56 = ishl v34, v53  ; v53 = 3
;; @005a                               v42 = uadd_overflow_trap v31, v56, user2
;; @005a                               v41 = iadd v8, v40
;; @005a                               v43 = icmp ugt v42, v41
;; @005a                               trapnz v43, user2
;; @005a                               v46 = icmp eq v34, v51  ; v51 = 0
;; @004f                               v5 = f64const 0x1.0000000000000p0
;; @005a                               v27 = iconst.i64 8
;; @005a                               v44 = iadd v31, v56
;; @005a                               brif v46, block3, block2(v31)
;;
;;                                 block2(v47: i64):
;;                                     v58 = f64const 0x1.0000000000000p0
;; @005a                               store user2 little region4 v58, v47  ; v58 = 0x1.0000000000000p0
;;                                     v59 = iconst.i64 8
;;                                     v60 = iadd v47, v59  ; v59 = 8
;; @005a                               v50 = icmp eq v60, v44
;; @005a                               brif v50, block3, block2(v60)
;;
;;                                 block3:
;; @005d                               jump block1
;;
;;                                 block1:
;; @005d                               return
;; }
