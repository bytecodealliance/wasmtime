;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc -Ccollector=copying'

(module
  (type $a (array (mut i31ref)))

  (func $fill-i31thing (param $a (ref $a)) (param $i i32) (param $v i31ref) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (local.get $v) (local.get $len))
  )

  (func $fill-zero (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (ref.null i31) (local.get $len))
  )

  (func $fill-pattern (param $a (ref $a)) (param $i i32) (param $len i32)
    (array.fill $a (local.get $a) (local.get $i) (ref.i31 (i32.const -1)) (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32) tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32):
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
;; @0030                               store.i32 user2 little region4 v4, v47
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
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @003e                               trapz v2, user16
;; @003e                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @003e                               v8 = load.i64 notrap aligned readonly can_move region2 v7+32
;; @003e                               v6 = uextend.i64 v2
;; @003e                               v9 = iadd v8, v6
;; @003e                               v10 = iconst.i64 16
;; @003e                               v11 = iadd v9, v10  ; v10 = 16
;; @003e                               v12 = load.i32 user2 readonly region4 v11
;; @003e                               v14 = uextend.i64 v3
;; @003e                               v15 = uextend.i64 v4
;; @003e                               v18 = iadd v14, v15
;; @003e                               v13 = uextend.i64 v12
;; @003e                               v19 = icmp ugt v18, v13
;; @003e                               trapnz v19, user17
;; @003e                               v40 = load.i64 notrap aligned region3 v7+40
;;                                     v51 = iconst.i64 0
;; @003e                               v24 = iconst.i64 20
;; @003e                               v25 = iadd v9, v24  ; v24 = 20
;;                                     v53 = iconst.i64 2
;;                                     v54 = ishl v14, v53  ; v53 = 2
;; @003e                               v29 = iadd v25, v54
;; @003e                               v31 = select_spectre_guard v19, v51, v29  ; v51 = 0
;; @003e                               v34 = select_spectre_guard v19, v51, v15  ; v51 = 0
;;                                     v56 = ishl v34, v53  ; v53 = 2
;; @003e                               v42 = uadd_overflow_trap v31, v56, user2
;; @003e                               v41 = iadd v8, v40
;; @003e                               v43 = icmp ugt v42, v41
;; @003e                               trapnz v43, user2
;; @003e                               v46 = icmp eq v34, v51  ; v51 = 0
;; @003a                               v5 = iconst.i32 0
;; @003e                               v27 = iconst.i64 4
;; @003e                               v44 = iadd v31, v56
;; @003e                               brif v46, block3, block2(v31)
;;
;;                                 block2(v47: i64):
;;                                     v58 = iconst.i32 0
;; @003e                               store user2 little region4 v58, v47  ; v58 = 0
;;                                     v59 = iconst.i64 4
;;                                     v60 = iadd v47, v59  ; v59 = 4
;; @003e                               v50 = icmp eq v60, v44
;; @003e                               brif v50, block3, block2(v60)
;;
;;                                 block3:
;; @0041                               jump block1
;;
;;                                 block1:
;; @0041                               return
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
;; @004e                               trapz v2, user16
;; @004e                               v11 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @004e                               v12 = load.i64 notrap aligned readonly can_move region2 v11+32
;; @004e                               v10 = uextend.i64 v2
;; @004e                               v13 = iadd v12, v10
;; @004e                               v14 = iconst.i64 16
;; @004e                               v15 = iadd v13, v14  ; v14 = 16
;; @004e                               v16 = load.i32 user2 readonly region4 v15
;; @004e                               v18 = uextend.i64 v3
;; @004e                               v19 = uextend.i64 v4
;; @004e                               v22 = iadd v18, v19
;; @004e                               v17 = uextend.i64 v16
;; @004e                               v23 = icmp ugt v22, v17
;; @004e                               trapnz v23, user17
;; @004e                               v44 = load.i64 notrap aligned region3 v11+40
;;                                     v61 = iconst.i64 0
;; @004e                               v28 = iconst.i64 20
;; @004e                               v29 = iadd v13, v28  ; v28 = 20
;;                                     v63 = iconst.i64 2
;;                                     v64 = ishl v18, v63  ; v63 = 2
;; @004e                               v33 = iadd v29, v64
;; @004e                               v35 = select_spectre_guard v23, v61, v33  ; v61 = 0
;; @004e                               v38 = select_spectre_guard v23, v61, v19  ; v61 = 0
;;                                     v66 = ishl v38, v63  ; v63 = 2
;; @004e                               v46 = uadd_overflow_trap v35, v66, user2
;; @004e                               v45 = iadd v12, v44
;; @004e                               v47 = icmp ugt v46, v45
;; @004e                               trapnz v47, user2
;; @004e                               v50 = icmp eq v38, v61  ; v61 = 0
;; @0048                               v5 = iconst.i32 -1
;; @004e                               v31 = iconst.i64 4
;; @004e                               v48 = iadd v35, v66
;; @004e                               brif v50, block3, block2(v35)
;;
;;                                 block2(v51: i64):
;;                                     v68 = iconst.i32 -1
;; @004e                               store user2 little region4 v68, v51  ; v68 = -1
;;                                     v69 = iconst.i64 4
;;                                     v70 = iadd v51, v69  ; v69 = 4
;; @004e                               v54 = icmp eq v70, v48
;; @004e                               brif v54, block3, block2(v70)
;;
;;                                 block3:
;; @0051                               jump block1
;;
;;                                 block1:
;; @0051                               return
;; }
