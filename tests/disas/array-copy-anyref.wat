;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc -Ccollector=copying'

(module
  (type $a (array (mut anyref)))

  (func $copy (param (ref $a) i32 (ref $a) i32 i32)
    (array.copy $a $a (local.get 0) (local.get 1) (local.get 2) (local.get 3) (local.get 4))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32, i32) tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 160 ""
;;     region3 = 196 ""
;;     region4 = 108 ""
;;     region5 = 5 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32):
;; @002b                               trapz v2, user16
;; @002b                               v8 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @002b                               v9 = load.i64 notrap aligned readonly can_move region2 v8+24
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
;; @002b                               v71 = load.i64 notrap aligned region3 v8+32
;;                                     v117 = iconst.i64 0
;; @002b                               v25 = iconst.i64 20
;; @002b                               v26 = iadd v10, v25  ; v25 = 20
;;                                     v119 = iconst.i64 2
;;                                     v120 = ishl v15, v119  ; v119 = 2
;; @002b                               v30 = iadd v26, v120
;; @002b                               v32 = select_spectre_guard v20, v117, v30  ; v117 = 0
;; @002b                               v61 = select_spectre_guard v20, v117, v16  ; v117 = 0
;; @002b                               v63 = select_spectre_guard v46, v117, v61  ; v117 = 0
;;                                     v124 = ishl v63, v119  ; v119 = 2
;; @002b                               v73 = uadd_overflow_trap v32, v124, user2
;; @002b                               v72 = iadd v9, v71
;; @002b                               v74 = icmp ugt v73, v72
;; @002b                               trapnz v74, user2
;; @002b                               v52 = iadd v36, v25  ; v25 = 20
;;                                     v122 = ishl v41, v119  ; v119 = 2
;; @002b                               v56 = iadd v52, v122
;; @002b                               v58 = select_spectre_guard v46, v117, v56  ; v117 = 0
;; @002b                               v80 = uadd_overflow_trap v58, v124, user2
;; @002b                               v81 = icmp ugt v80, v72
;; @002b                               trapnz v81, user2
;; @002b                               brif v63, block2, block5
;;
;;                                 block2:
;; @002b                               v82 = icmp.i64 ult v32, v58
;; @002b                               v87 = iadd.i64 v32, v124
;; @002b                               v88 = iadd.i64 v58, v124
;; @002b                               v89 = ireduce.i32 v63
;; @002b                               v90 = iadd.i32 v5, v89
;; @002b                               v28 = iconst.i64 4
;; @002b                               v113 = iconst.i32 1
;; @002b                               brif v82, block3(v32, v58, v5), block4(v87, v88, v90)
;;
;;                                 block3(v91: i64, v92: i64, v93: i32):
;; @002b                               v96 = load.i32 user2 little region5 v92
;; @002b                               store user2 little region5 v96, v91
;; @002b                               v131 = iconst.i64 4
;; @002b                               v132 = iadd v92, v131  ; v131 = 4
;; @002b                               v103 = icmp eq v132, v88
;; @002b                               v133 = iadd v91, v131  ; v131 = 4
;; @002b                               v134 = iconst.i32 1
;; @002b                               v135 = iadd v93, v134  ; v134 = 1
;; @002b                               brif v103, block5, block3(v133, v132, v135)
;;
;;                                 block4(v104: i64, v105: i64, v106: i32):
;; @002b                               v126 = iconst.i64 4
;; @002b                               v127 = isub v105, v126  ; v126 = 4
;; @002b                               v115 = load.i32 user2 little region5 v127
;; @002b                               v128 = isub v104, v126  ; v126 = 4
;; @002b                               store user2 little region5 v115, v128
;; @002b                               v116 = icmp eq v127, v58
;; @002b                               v129 = iconst.i32 1
;; @002b                               v130 = isub v106, v129  ; v129 = 1
;; @002b                               brif v116, block5, block4(v128, v127, v130)
;;
;;                                 block5:
;; @002f                               jump block1
;;
;;                                 block1:
;; @002f                               return
;; }
