;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (type $a (array (mut f32)))

  (func $fill-anything (param $a (ref $a)) (param $i i32) (param $v f32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (local.get $v) (local.get $len))
  )

  (func $fill-zero (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (f32.const 0) (local.get $len))
  )

  (func $fill-bit-pattern (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (f32.const 1) (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, f32, i32) tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: f32, v5: i32):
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
;; @0030                               v24 = iconst.i64 20
;; @0030                               v25 = iadd v9, v24  ; v24 = 20
;;                                     v53 = iconst.i64 2
;;                                     v54 = ishl v14, v53  ; v53 = 2
;; @0030                               v29 = iadd v25, v54
;; @0030                               v31 = select_spectre_guard v19, v51, v29  ; v51 = 0
;; @0030                               v34 = select_spectre_guard v19, v51, v15  ; v51 = 0
;;                                     v56 = ishl v34, v53  ; v53 = 2
;; @0030                               v42 = uadd_overflow_trap v31, v56, user2
;; @0030                               v41 = iadd v8, v40
;; @0030                               v43 = icmp ugt v42, v41
;; @0030                               trapnz v43, user2
;; @0030                               v46 = icmp eq v34, v51  ; v51 = 0
;; @0030                               v27 = iconst.i64 4
;; @0030                               v44 = iadd v31, v56
;; @0030                               brif v46, block3, block2(v31)
;;
;;                                 block2(v47: i64):
;; @0030                               store.f32 user2 little region4 v4, v47
;;                                     v58 = iconst.i64 4
;;                                     v59 = iadd v47, v58  ; v58 = 4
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
;; @0041                               trapz v2, user16
;; @0041                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0041                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @0041                               v6 = uextend.i64 v2
;; @0041                               v9 = iadd v8, v6
;; @0041                               v10 = iconst.i64 16
;; @0041                               v11 = iadd v9, v10  ; v10 = 16
;; @0041                               v12 = load.i32 user2 readonly region4 v11
;; @0041                               v14 = uextend.i64 v3
;; @0041                               v15 = uextend.i64 v4
;; @0041                               v18 = iadd v14, v15
;; @0041                               v13 = uextend.i64 v12
;; @0041                               v19 = icmp ugt v18, v13
;; @0041                               trapnz v19, user17
;; @0041                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v45 = iconst.i64 0
;; @0041                               v24 = iconst.i64 20
;; @0041                               v25 = iadd v9, v24  ; v24 = 20
;;                                     v47 = iconst.i64 2
;;                                     v48 = ishl v14, v47  ; v47 = 2
;; @0041                               v29 = iadd v25, v48
;; @0041                               v31 = select_spectre_guard v19, v45, v29  ; v45 = 0
;; @0041                               v34 = select_spectre_guard v19, v45, v15  ; v45 = 0
;;                                     v50 = ishl v34, v47  ; v47 = 2
;; @0041                               v42 = uadd_overflow_trap v31, v50, user2
;; @0041                               v41 = iadd v8, v40
;; @0041                               v43 = icmp ugt v42, v41
;; @0041                               trapnz v43, user2
;; @0041                               v44 = iconst.i32 0
;; @0041                               call fn0(v0, v31, v44, v50)  ; v44 = 0
;; @0044                               jump block1
;;
;;                                 block1:
;; @0044                               return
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
;; @0052                               trapz v2, user16
;; @0052                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0052                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @0052                               v6 = uextend.i64 v2
;; @0052                               v9 = iadd v8, v6
;; @0052                               v10 = iconst.i64 16
;; @0052                               v11 = iadd v9, v10  ; v10 = 16
;; @0052                               v12 = load.i32 user2 readonly region4 v11
;; @0052                               v14 = uextend.i64 v3
;; @0052                               v15 = uextend.i64 v4
;; @0052                               v18 = iadd v14, v15
;; @0052                               v13 = uextend.i64 v12
;; @0052                               v19 = icmp ugt v18, v13
;; @0052                               trapnz v19, user17
;; @0052                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v51 = iconst.i64 0
;; @0052                               v24 = iconst.i64 20
;; @0052                               v25 = iadd v9, v24  ; v24 = 20
;;                                     v53 = iconst.i64 2
;;                                     v54 = ishl v14, v53  ; v53 = 2
;; @0052                               v29 = iadd v25, v54
;; @0052                               v31 = select_spectre_guard v19, v51, v29  ; v51 = 0
;; @0052                               v34 = select_spectre_guard v19, v51, v15  ; v51 = 0
;;                                     v56 = ishl v34, v53  ; v53 = 2
;; @0052                               v42 = uadd_overflow_trap v31, v56, user2
;; @0052                               v41 = iadd v8, v40
;; @0052                               v43 = icmp ugt v42, v41
;; @0052                               trapnz v43, user2
;; @0052                               v46 = icmp eq v34, v51  ; v51 = 0
;; @004b                               v5 = f32const 0x1.000000p0
;; @0052                               v27 = iconst.i64 4
;; @0052                               v44 = iadd v31, v56
;; @0052                               brif v46, block3, block2(v31)
;;
;;                                 block2(v47: i64):
;;                                     v58 = f32const 0x1.000000p0
;; @0052                               store user2 little region4 v58, v47  ; v58 = 0x1.000000p0
;;                                     v59 = iconst.i64 4
;;                                     v60 = iadd v47, v59  ; v59 = 4
;; @0052                               v50 = icmp eq v60, v44
;; @0052                               brif v50, block3, block2(v60)
;;
;;                                 block3:
;; @0055                               jump block1
;;
;;                                 block1:
;; @0055                               return
;; }
