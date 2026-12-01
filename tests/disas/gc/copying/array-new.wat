;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=copying"
;;! test = "optimize"
(module
  (type $ty (array (mut i64)))

  (func (param i64 i32) (result (ref $ty))
    (array.new $ty (local.get 0) (local.get 1))
  )
)
;; function u0:0(i64 vmctx, i64, i64, i32) -> i32 tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 32 "VMContext+0x20"
;;     region3 = 872415232 "VMCopyingHeapData+0x0"
;;     region4 = 872415236 "VMCopyingHeapData+0x4"
;;     region5 = 40 "VMContext+0x28"
;;     region6 = 1677721600 "TypeIdsArray+0x0"
;;     region7 = 67108896 "VMStoreContext+0x20"
;;     region8 = 536870912 "GcHeap"
;;     region9 = 67108904 "VMStoreContext+0x28"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:24 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64, v3: i32):
;; @0022                               v5 = uextend.i64 v3
;;                                     v91 = iconst.i64 3
;;                                     v92 = ishl v5, v91  ; v91 = 3
;; @0022                               v8 = iconst.i64 32
;; @0022                               v9 = ushr v92, v8  ; v8 = 32
;; @0022                               trapnz v9, user18
;; @0022                               v4 = iconst.i32 24
;;                                     v98 = iconst.i32 3
;;                                     v99 = ishl v3, v98  ; v98 = 3
;; @0022                               v11 = uadd_overflow_trap v4, v99, user18  ; v4 = 24
;; @0022                               v12 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0022                               v13 = load.i32 notrap aligned region3 v12
;; @0022                               v14 = load.i32 notrap aligned region4 v12+4
;; @0022                               v20 = uextend.i64 v13
;; @0022                               v15 = uextend.i64 v11
;; @0022                               v16 = iconst.i64 15
;; @0022                               v18 = iadd v15, v16  ; v16 = 15
;; @0022                               v17 = iconst.i64 -16
;; @0022                               v19 = band v18, v17  ; v17 = -16
;; @0022                               v21 = iadd v20, v19
;; @0022                               v22 = uextend.i64 v14
;; @0022                               v23 = icmp ule v21, v22
;; @0022                               brif v23, block2, block3
;;
;;                                 block2:
;;                                     v107 = iconst.i32 15
;;                                     v108 = iadd.i32 v11, v107  ; v107 = 15
;;                                     v111 = iconst.i32 -16
;;                                     v112 = band v108, v111  ; v111 = -16
;;                                     v114 = iadd.i32 v13, v112
;; @0022                               store notrap aligned region3 v114, v12
;;                                     v132 = iconst.i32 -1476395002
;;                                     v133 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v134 = load.i64 notrap aligned readonly can_move region7 v133+32
;; @0022                               v37 = iadd v134, v20
;; @0022                               store user2 region8 v132, v37  ; v132 = -1476395002
;;                                     v135 = load.i64 notrap aligned readonly can_move region5 v0+40
;;                                     v136 = load.i32 notrap aligned readonly can_move region6 v135
;; @0022                               store user2 region8 v136, v37+4
;;                                     v137 = band.i64 v18, v17  ; v17 = -16
;; @0022                               istore32 user2 region8 v137, v37+8
;; @0022                               jump block4(v13, v37)
;;
;;                                 block3 cold:
;; @0022                               v24 = iconst.i32 -1476395002
;; @0022                               v25 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @0022                               v26 = load.i32 notrap aligned readonly can_move region6 v25
;; @0022                               v27 = iconst.i32 16
;; @0022                               v28 = call fn0(v0, v24, v26, v11, v27)  ; v24 = -1476395002, v27 = 16
;; @0022                               v29 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0022                               v30 = load.i64 notrap aligned readonly can_move region7 v29+32
;; @0022                               v31 = uextend.i64 v28
;; @0022                               v32 = iadd v30, v31
;; @0022                               jump block4(v28, v32)
;;
;;                                 block4(v41: i32, v42: i64):
;; @0022                               v43 = iconst.i64 16
;; @0022                               v44 = iadd v42, v43  ; v43 = 16
;; @0022                               store.i32 user2 region8 v3, v44
;; @0022                               trapz v41, user16
;;                                     v138 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v139 = load.i64 notrap aligned readonly can_move region7 v138+32
;; @0022                               v46 = uextend.i64 v41
;; @0022                               v49 = iadd v139, v46
;; @0022                               v51 = iadd v49, v43  ; v43 = 16
;; @0022                               v52 = load.i32 user2 readonly region8 v51
;; @0022                               v53 = uextend.i64 v52
;; @0022                               v59 = icmp.i64 ugt v5, v53
;; @0022                               trapnz v59, user17
;; @0022                               v80 = load.i64 notrap aligned region9 v138+40
;;                                     v116 = iconst.i64 0
;; @0022                               v64 = iconst.i64 24
;; @0022                               v65 = iadd v49, v64  ; v64 = 24
;; @0022                               v71 = select_spectre_guard v59, v116, v65  ; v116 = 0
;; @0022                               v74 = select_spectre_guard v59, v116, v5  ; v116 = 0
;;                                     v140 = iconst.i64 3
;;                                     v141 = ishl v74, v140  ; v140 = 3
;; @0022                               v82 = uadd_overflow_trap v71, v141, user2
;; @0022                               v81 = iadd v139, v80
;; @0022                               v83 = icmp ugt v82, v81
;; @0022                               trapnz v83, user2
;; @0022                               v86 = icmp eq v74, v116  ; v116 = 0
;; @0022                               v6 = iconst.i64 8
;; @0022                               v84 = iadd v71, v141
;; @0022                               brif v86, block6, block5(v71)
;;
;;                                 block5(v87: i64):
;; @0022                               store.i64 user2 little region8 v2, v87
;;                                     v142 = iconst.i64 8
;;                                     v143 = iadd v87, v142  ; v142 = 8
;; @0022                               v90 = icmp eq v143, v84
;; @0022                               brif v90, block6, block5(v143)
;;
;;                                 block6:
;; @0025                               jump block1
;;
;;                                 block1:
;; @0025                               return v41
;; }
