;;! target = "x86_64"
;;! test = 'optimize'
;;! flags = '-Wgc'

(module
  (data $passive "this is a passive data segment")
  (type $a (array i8))

  (func $a (param i32 i32) (result (ref $a))
    local.get 0
    local.get 1
    array.new_data $a $passive)
)
;; function u0:0(i64 vmctx, i64, i32, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly gv0+8
;;     gv2 = load.i64 notrap aligned gv1+24
;;     gv3 = vmctx
;;     gv4 = load.i64 notrap aligned readonly can_move gv3+8
;;     gv5 = load.i64 notrap aligned readonly can_move gv4+32
;;     gv6 = load.i64 notrap aligned gv4+40
;;     sig0 = (i64 vmctx, i32, i32, i32) -> i64 tail
;;     sig1 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     sig2 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:6 sig0
;;     fn1 = colocated u805306368:26 sig1
;;     fn2 = colocated u805306368:4 sig2
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0025                               v5 = uextend.i64 v3
;;                                     v72 = iconst.i64 32
;; @0025                               v7 = ushr v5, v72  ; v72 = 32
;; @0025                               trapnz v7, heap_oob
;; @0025                               v10 = uload32 notrap aligned v0+48
;; @0025                               v11 = uextend.i64 v2
;; @0025                               v13 = iadd v11, v5
;; @0025                               v14 = icmp ugt v13, v10
;; @0025                               trapnz v14, heap_oob
;; @0025                               v15 = iconst.i32 0
;; @0025                               v16 = call fn0(v0, v15, v2, v3)  ; v15 = 0
;; @0025                               trapnz v7, user18
;; @0025                               v17 = iconst.i32 28
;; @0025                               v22 = uadd_overflow_trap v17, v3, user18  ; v17 = 28
;; @0025                               v24 = iconst.i32 -1476395008
;; @0025                               v26 = load.i64 notrap aligned readonly can_move v0+40
;; @0025                               v27 = load.i32 notrap aligned readonly can_move v26
;; @0025                               v28 = iconst.i32 8
;; @0025                               v29 = call fn1(v0, v24, v27, v22, v28)  ; v24 = -1476395008, v28 = 8
;;                                     v69 = stack_addr.i64 ss0
;;                                     store notrap v29, v69
;; @0025                               v67 = load.i64 notrap aligned readonly can_move v0+8
;; @0025                               v30 = load.i64 notrap aligned readonly can_move v67+32
;; @0025                               v31 = uextend.i64 v29
;; @0025                               v32 = iadd v30, v31
;;                                     v65 = iconst.i64 24
;; @0025                               v33 = iadd v32, v65  ; v65 = 24
;; @0025                               store user2 v3, v33
;; @0025                               v41 = ushr v5, v72  ; v72 = 32
;; @0025                               trapnz v41, user2
;; @0025                               v44 = uadd_overflow_trap v3, v17, user2  ; v17 = 28
;;                                     v58 = load.i32 notrap v69
;; @0025                               v48 = uadd_overflow_trap v58, v44, user2
;; @0025                               v49 = uextend.i64 v48
;; @0025                               v51 = iadd v30, v49
;; @0025                               v52 = isub v44, v17  ; v17 = 28
;; @0025                               v53 = uextend.i64 v52
;; @0025                               v54 = isub v51, v53
;; @0025                               call fn2(v0, v54, v16, v5), stack_map=[i32 @ ss0+0]
;;                                     v57 = load.i32 notrap v69
;; @0029                               jump block1
;;
;;                                 block1:
;; @0029                               return v57
;; }

;; function u0:0(i64 vmctx, i64, i32, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 56 "VMContext+0x38"
;;     region3 = 48 "VMContext+0x30"
;;     region4 = 32 "VMContext+0x20"
;;     region5 = 872415232 "VMCopyingHeapData+0x0"
;;     region6 = 872415236 "VMCopyingHeapData+0x4"
;;     region7 = 40 "VMContext+0x28"
;;     region8 = 1677721600 "TypeIdsArray+0x0"
;;     region9 = 67108896 "VMStoreContext+0x20"
;;     region10 = 536870912 "GcHeap"
;;     region11 = 67108904 "VMStoreContext+0x28"
;;     region12 = 1543503872 "Stack(ss0)"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     sig1 = (i64 vmctx, i64, i64, i64) tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:1 sig1
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0025                               v4 = load.i32 notrap aligned region2 v0+56
;; @0025                               v6 = uextend.i64 v2
;; @0025                               v7 = uextend.i64 v3
;; @0025                               v10 = iadd v6, v7
;; @0025                               v5 = uextend.i64 v4
;; @0025                               v11 = icmp ugt v10, v5
;; @0025                               trapnz v11, heap_oob
;; @0025                               v12 = load.i64 notrap aligned region3 v0+48
;; @0025                               v21 = iconst.i64 32
;; @0025                               v22 = ushr v7, v21  ; v21 = 32
;; @0025                               trapnz v22, user18
;; @0025                               v17 = iconst.i32 20
;; @0025                               v24 = uadd_overflow_trap v17, v3, user18  ; v17 = 20
;; @0025                               v25 = load.i64 notrap aligned readonly can_move region4 v0+32
;; @0025                               v26 = load.i32 notrap aligned region5 v25
;; @0025                               v27 = load.i32 notrap aligned region6 v25+4
;; @0025                               v33 = uextend.i64 v26
;; @0025                               v28 = uextend.i64 v24
;; @0025                               v29 = iconst.i64 15
;; @0025                               v31 = iadd v28, v29  ; v29 = 15
;; @0025                               v30 = iconst.i64 -16
;; @0025                               v32 = band v31, v30  ; v30 = -16
;; @0025                               v34 = iadd v33, v32
;; @0025                               v35 = uextend.i64 v27
;; @0025                               v36 = icmp ule v34, v35
;; @0025                               brif v36, block2, block3
;;
;;                                 block2:
;;                                     v130 = iconst.i32 15
;;                                     v131 = iadd.i32 v24, v130  ; v130 = 15
;;                                     v134 = iconst.i32 -16
;;                                     v135 = band v131, v134  ; v134 = -16
;;                                     v137 = iadd.i32 v26, v135
;; @0025                               store notrap aligned region5 v137, v25
;;                                     v152 = iconst.i32 -1476395002
;;                                     v153 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v154 = load.i64 notrap aligned readonly can_move region9 v153+32
;; @0025                               v50 = iadd v154, v33
;; @0025                               store user2 region10 v152, v50  ; v152 = -1476395002
;;                                     v155 = load.i64 notrap aligned readonly can_move region7 v0+40
;;                                     v156 = load.i32 notrap aligned readonly can_move region8 v155
;; @0025                               store user2 region10 v156, v50+4
;;                                     v157 = band.i64 v31, v30  ; v30 = -16
;; @0025                               istore32 user2 region10 v157, v50+8
;; @0025                               jump block4(v26, v50)
;;
;;                                 block3 cold:
;; @0025                               v37 = iconst.i32 -1476395002
;; @0025                               v38 = load.i64 notrap aligned readonly can_move region7 v0+40
;; @0025                               v39 = load.i32 notrap aligned readonly can_move region8 v38
;; @0025                               v40 = iconst.i32 16
;; @0025                               v41 = call fn0(v0, v37, v39, v24, v40)  ; v37 = -1476395002, v40 = 16
;; @0025                               v42 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v43 = load.i64 notrap aligned readonly can_move region9 v42+32
;; @0025                               v44 = uextend.i64 v41
;; @0025                               v45 = iadd v43, v44
;; @0025                               jump block4(v41, v45)
;;
;;                                 block4(v54: i32, v55: i64):
;;                                     v122 = stack_addr.i64 ss0
;;                                     store notrap aligned region12 v54, v122
;; @0025                               v56 = iconst.i64 16
;; @0025                               v57 = iadd v55, v56  ; v56 = 16
;; @0025                               store.i32 user2 region10 v3, v57
;; @0025                               trapz v54, user16
;;                                     v158 = load.i64 notrap aligned readonly can_move region0 v0+8
;;                                     v159 = load.i64 notrap aligned readonly can_move region9 v158+32
;; @0025                               v59 = uextend.i64 v54
;; @0025                               v62 = iadd v159, v59
;; @0025                               v64 = iadd v62, v56  ; v56 = 16
;; @0025                               v65 = load.i32 user2 readonly region10 v64
;; @0025                               v66 = uextend.i64 v65
;; @0025                               v72 = icmp.i64 ugt v7, v66
;; @0025                               trapnz v72, user17
;; @0025                               v85 = load.i32 notrap aligned region2 v0+56
;; @0025                               v86 = uextend.i64 v85
;; @0025                               v92 = icmp.i64 ugt v10, v86
;; @0025                               trapnz v92, heap_oob
;; @0025                               v93 = load.i64 notrap aligned region3 v0+48
;; @0025                               v110 = load.i64 notrap aligned region11 v158+40
;;                                     v123 = iconst.i64 0
;; @0025                               v77 = iconst.i64 20
;; @0025                               v78 = iadd v62, v77  ; v77 = 20
;; @0025                               v84 = select_spectre_guard v72, v123, v78  ; v123 = 0
;; @0025                               v100 = select_spectre_guard v72, v123, v7  ; v123 = 0
;; @0025                               v102 = select_spectre_guard v92, v123, v100  ; v123 = 0
;; @0025                               v112 = uadd_overflow_trap v84, v102, user2
;; @0025                               v111 = iadd v159, v110
;; @0025                               v113 = icmp ugt v112, v111
;; @0025                               trapnz v113, user2
;; @0025                               v95 = iadd v93, v6
;; @0025                               v97 = select_spectre_guard v92, v123, v95  ; v123 = 0
;; @0025                               call fn1(v0, v84, v97, v102), stack_map=[i32 @ ss0+0]
;; @0029                               jump block1
;;
;;                                 block1:
;;                                     v115 = load.i32 notrap aligned region12 v122
;; @0029                               return v115
;; }
