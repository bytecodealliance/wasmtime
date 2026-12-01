;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (type $a (array (mut funcref)))

  (func $fill (param $len i32) (result (ref $a))
    (array.new_default $a (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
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
;;     region10 = 1543503872 "Stack(ss0)"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     sig1 = (i64 vmctx, i64) -> i64 tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:25 sig1
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @001f                               v4 = uextend.i64 v2
;;                                     v102 = iconst.i64 2
;;                                     v103 = ishl v4, v102  ; v102 = 2
;; @001f                               v7 = iconst.i64 32
;; @001f                               v8 = ushr v103, v7  ; v7 = 32
;; @001f                               trapnz v8, user18
;; @001f                               v3 = iconst.i32 20
;;                                     v109 = iconst.i32 2
;;                                     v110 = ishl v2, v109  ; v109 = 2
;; @001f                               v10 = uadd_overflow_trap v3, v110, user18  ; v3 = 20
;; @001f                               v11 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @001f                               v12 = load.i32 notrap aligned region3 v11
;; @001f                               v13 = load.i32 notrap aligned region4 v11+4
;; @001f                               v19 = uextend.i64 v12
;; @001f                               v14 = uextend.i64 v10
;; @001f                               v15 = iconst.i64 15
;; @001f                               v17 = iadd v14, v15  ; v15 = 15
;; @001f                               v16 = iconst.i64 -16
;; @001f                               v18 = band v17, v16  ; v16 = -16
;; @001f                               v20 = iadd v19, v18
;; @001f                               v21 = uextend.i64 v13
;; @001f                               v22 = icmp ule v20, v21
;; @001f                               brif v22, block2, block3
;;
;;                                 block2:
;;                                     v118 = iconst.i32 15
;;                                     v119 = iadd.i32 v10, v118  ; v118 = 15
;;                                     v122 = iconst.i32 -16
;;                                     v123 = band v119, v122  ; v122 = -16
;;                                     v125 = iadd.i32 v12, v123
;; @001f                               store notrap aligned region3 v125, v11
;;                                     v142 = iconst.i32 -1476395002
;;                                     v143 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v144 = load.i64 notrap aligned readonly can_move region7 v143+32
;; @001f                               v36 = iadd v144, v19
;; @001f                               store user2 region8 v142, v36  ; v142 = -1476395002
;;                                     v145 = load.i64 notrap aligned readonly can_move region5 v0+40
;;                                     v146 = load.i32 notrap aligned readonly can_move region6 v145
;; @001f                               store user2 region8 v146, v36+4
;;                                     v147 = band.i64 v17, v16  ; v16 = -16
;; @001f                               istore32 user2 region8 v147, v36+8
;; @001f                               jump block4(v12, v36)
;;
;;                                 block3 cold:
;; @001f                               v23 = iconst.i32 -1476395002
;; @001f                               v24 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @001f                               v25 = load.i32 notrap aligned readonly can_move region6 v24
;; @001f                               v26 = iconst.i32 16
;; @001f                               v27 = call fn0(v0, v23, v25, v10, v26)  ; v23 = -1476395002, v26 = 16
;; @001f                               v28 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001f                               v29 = load.i64 notrap aligned readonly can_move region7 v28+32
;; @001f                               v30 = uextend.i64 v27
;; @001f                               v31 = iadd v29, v30
;; @001f                               jump block4(v27, v31)
;;
;;                                 block4(v40: i32, v41: i64):
;;                                     v101 = stack_addr.i64 ss0
;;                                     store notrap aligned region10 v40, v101
;; @001f                               v42 = iconst.i64 16
;; @001f                               v43 = iadd v41, v42  ; v42 = 16
;; @001f                               store.i32 user2 region8 v2, v43
;; @001f                               trapz v40, user16
;;                                     v148 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v149 = load.i64 notrap aligned readonly can_move region7 v148+32
;; @001f                               v46 = uextend.i64 v40
;; @001f                               v49 = iadd v149, v46
;; @001f                               v51 = iadd v49, v42  ; v42 = 16
;; @001f                               v52 = load.i32 user2 readonly region8 v51
;; @001f                               v53 = uextend.i64 v52
;; @001f                               v59 = icmp.i64 ugt v4, v53
;; @001f                               trapnz v59, user17
;; @001f                               v80 = load.i64 notrap aligned region9 v148+40
;; @001f                               v44 = iconst.i64 0
;; @001f                               v64 = iconst.i64 20
;; @001f                               v65 = iadd v49, v64  ; v64 = 20
;; @001f                               v71 = select_spectre_guard v59, v44, v65  ; v44 = 0
;; @001f                               v74 = select_spectre_guard v59, v44, v4  ; v44 = 0
;;                                     v150 = iconst.i64 2
;;                                     v151 = ishl v74, v150  ; v150 = 2
;; @001f                               v82 = uadd_overflow_trap v71, v151, user2
;; @001f                               v81 = iadd v149, v80
;; @001f                               v83 = icmp ugt v82, v81
;; @001f                               trapnz v83, user2
;; @001f                               v84 = call fn1(v0, v44), stack_map=[i32 @ ss0+0]  ; v44 = 0
;; @001f                               v88 = icmp eq v74, v44  ; v44 = 0
;; @001f                               v85 = ireduce.i32 v84
;; @001f                               v5 = iconst.i64 4
;; @001f                               v86 = iadd v71, v151
;; @001f                               brif v88, block6, block5(v71)
;;
;;                                 block5(v89: i64):
;; @001f                               store.i32 notrap aligned little region8 v85, v89
;;                                     v152 = iconst.i64 4
;;                                     v153 = iadd v89, v152  ; v152 = 4
;; @001f                               v92 = icmp eq v153, v86
;; @001f                               brif v92, block6, block5(v153)
;;
;;                                 block6:
;; @0022                               jump block1
;;
;;                                 block1:
;;                                     v94 = load.i32 notrap aligned region10 v101
;; @0022                               return v94
;; }
