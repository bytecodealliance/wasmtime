;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc -Wexceptions'

(module
  (type $a (array (mut exnref)))

  (func $fill (param $len i32) (result (ref $a))
    (array.new_default $a (local.get $len))
  )
)
;; function u0:0(i64 vmctx, i64, i32) -> i32 tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @001f                               v4 = uextend.i64 v2
;;                                     v91 = iconst.i64 2
;;                                     v92 = ishl v4, v91  ; v91 = 2
;; @001f                               v7 = iconst.i64 32
;; @001f                               v8 = ushr v92, v7  ; v7 = 32
;; @001f                               trapnz v8, user18
;; @001f                               v3 = iconst.i32 20
;;                                     v98 = iconst.i32 2
;;                                     v99 = ishl v2, v98  ; v98 = 2
;; @001f                               v10 = uadd_overflow_trap v3, v99, user18  ; v3 = 20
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
;;                                     v107 = iconst.i32 15
;;                                     v108 = iadd.i32 v10, v107  ; v107 = 15
;;                                     v111 = iconst.i32 -16
;;                                     v112 = band v108, v111  ; v111 = -16
;;                                     v114 = iadd.i32 v12, v112
;; @001f                               store notrap aligned region3 v114, v11
;;                                     v132 = iconst.i32 -1476394994
;;                                     v133 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v134 = load.i64 notrap aligned readonly can_move region7 v133+32
;; @001f                               v36 = iadd v134, v19
;; @001f                               store user2 region8 v132, v36  ; v132 = -1476394994
;;                                     v135 = load.i64 notrap aligned readonly can_move region5 v0+40
;;                                     v136 = load.i32 notrap aligned readonly can_move region6 v135
;; @001f                               store user2 region8 v136, v36+4
;;                                     v137 = band.i64 v17, v16  ; v16 = -16
;; @001f                               istore32 user2 region8 v137, v36+8
;; @001f                               jump block4(v12, v36)
;;
;;                                 block3 cold:
;; @001f                               v23 = iconst.i32 -1476394994
;; @001f                               v24 = load.i64 notrap aligned readonly can_move region5 v0+40
;; @001f                               v25 = load.i32 notrap aligned readonly can_move region6 v24
;; @001f                               v26 = iconst.i32 16
;; @001f                               v27 = call fn0(v0, v23, v25, v10, v26)  ; v23 = -1476394994, v26 = 16
;; @001f                               v28 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @001f                               v29 = load.i64 notrap aligned readonly can_move region7 v28+32
;; @001f                               v30 = uextend.i64 v27
;; @001f                               v31 = iadd v29, v30
;; @001f                               jump block4(v27, v31)
;;
;;                                 block4(v40: i32, v41: i64):
;; @001f                               v42 = iconst.i64 16
;; @001f                               v43 = iadd v41, v42  ; v42 = 16
;; @001f                               store.i32 user2 region8 v2, v43
;; @001f                               trapz v40, user16
;;                                     v138 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v139 = load.i64 notrap aligned readonly can_move region7 v138+32
;; @001f                               v46 = uextend.i64 v40
;; @001f                               v49 = iadd v139, v46
;; @001f                               v51 = iadd v49, v42  ; v42 = 16
;; @001f                               v52 = load.i32 user2 readonly region8 v51
;; @001f                               v53 = uextend.i64 v52
;; @001f                               v59 = icmp.i64 ugt v4, v53
;; @001f                               trapnz v59, user17
;; @001f                               v80 = load.i64 notrap aligned region9 v138+40
;;                                     v116 = iconst.i64 0
;; @001f                               v64 = iconst.i64 20
;; @001f                               v65 = iadd v49, v64  ; v64 = 20
;; @001f                               v71 = select_spectre_guard v59, v116, v65  ; v116 = 0
;; @001f                               v74 = select_spectre_guard v59, v116, v4  ; v116 = 0
;;                                     v140 = iconst.i64 2
;;                                     v141 = ishl v74, v140  ; v140 = 2
;; @001f                               v82 = uadd_overflow_trap v71, v141, user2
;; @001f                               v81 = iadd v139, v80
;; @001f                               v83 = icmp ugt v82, v81
;; @001f                               trapnz v83, user2
;; @001f                               v86 = icmp eq v74, v116  ; v116 = 0
;; @001f                               v44 = iconst.i32 0
;; @001f                               v5 = iconst.i64 4
;; @001f                               v84 = iadd v71, v141
;; @001f                               brif v86, block6, block5(v71)
;;
;;                                 block5(v87: i64):
;;                                     v142 = iconst.i32 0
;; @001f                               store user2 little region8 v142, v87  ; v142 = 0
;;                                     v143 = iconst.i64 4
;;                                     v144 = iadd v87, v143  ; v143 = 4
;; @001f                               v90 = icmp eq v144, v84
;; @001f                               brif v90, block6, block5(v144)
;;
;;                                 block6:
;; @0022                               jump block1
;;
;;                                 block1:
;; @0022                               return v40
;; }
