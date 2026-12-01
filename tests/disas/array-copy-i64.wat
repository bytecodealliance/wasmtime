;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (type $a (array (mut i64)))

  (func $copy (param (ref $a) i32 (ref $a) i32 i32)
    (array.copy $a $a (local.get 0) (local.get 1) (local.get 2) (local.get 3) (local.get 4))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108896 "VMStoreContext+0x20"
;;     region3 = 67108904 "VMStoreContext+0x28"
;;     region4 = 536870912 "GcHeap"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:1 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32):
;; @002b                               trapz v2, user16
;; @002b                               v8 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @002b                               v9 = load.i64 notrap aligned readonly can_move region2 v8+32
;; @002b                               v7 = uextend.i64 v2
;; @002b                               v10 = iadd v9, v7
;; @002b                               v11 = iconst.i64 16
;; @002b                               v12 = iadd v10, v11  ; v11 = 16
;; @002b                               v13 = load.i32 user2 readonly region4 v12
;; @002b                               v15 = uextend.i64 v3
;; @002b                               v16 = uextend.i64 v6
;; @002b                               v19 = iadd v15, v16
;; @002b                               v14 = uextend.i64 v13
;; @002b                               v20 = icmp ugt v19, v14
;; @002b                               trapnz v20, user17
;; @002b                               trapz v4, user16
;; @002b                               v33 = uextend.i64 v4
;; @002b                               v36 = iadd v9, v33
;; @002b                               v38 = iadd v36, v11  ; v11 = 16
;; @002b                               v39 = load.i32 user2 readonly region4 v38
;; @002b                               v41 = uextend.i64 v5
;; @002b                               v45 = iadd v41, v16
;; @002b                               v40 = uextend.i64 v39
;; @002b                               v46 = icmp ugt v45, v40
;; @002b                               trapnz v46, user17
;; @002b                               v71 = load.i64 notrap aligned region3 v8+40
;;                                     v82 = iconst.i64 0
;; @002b                               v25 = iconst.i64 24
;; @002b                               v26 = iadd v10, v25  ; v25 = 24
;;                                     v84 = iconst.i64 3
;;                                     v85 = ishl v15, v84  ; v84 = 3
;; @002b                               v30 = iadd v26, v85
;; @002b                               v32 = select_spectre_guard v20, v82, v30  ; v82 = 0
;; @002b                               v61 = select_spectre_guard v20, v82, v16  ; v82 = 0
;; @002b                               v63 = select_spectre_guard v46, v82, v61  ; v82 = 0
;;                                     v89 = ishl v63, v84  ; v84 = 3
;; @002b                               v73 = uadd_overflow_trap v32, v89, user2
;; @002b                               v72 = iadd v9, v71
;; @002b                               v74 = icmp ugt v73, v72
;; @002b                               trapnz v74, user2
;; @002b                               v52 = iadd v36, v25  ; v25 = 24
;;                                     v87 = ishl v41, v84  ; v84 = 3
;; @002b                               v56 = iadd v52, v87
;; @002b                               v58 = select_spectre_guard v46, v82, v56  ; v82 = 0
;; @002b                               v80 = uadd_overflow_trap v58, v89, user2
;; @002b                               v81 = icmp ugt v80, v72
;; @002b                               trapnz v81, user2
;; @002b                               call fn0(v0, v32, v58, v89)
;; @002f                               jump block1
;;
;;                                 block1:
;; @002f                               return
;; }
