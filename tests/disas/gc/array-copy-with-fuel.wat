;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc -Wfuel=0 -Ccollector=copying'

(module
  (type $a (array (mut anyref)))

  (func $copy (param (ref $a) i32 (ref $a) i32 i32)
    (array.copy $a $a (local.get 0) (local.get 1) (local.get 2) (local.get 3) (local.get 4))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32, i32) tail {
;;     ss0 = explicit_slot 4, align = 4
;;     ss1 = explicit_slot 4, align = 4
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 7 ""
;;     region3 = 160 ""
;;     region4 = 196 ""
;;     region5 = 108 ""
;;     region6 = 5 ""
;;     region7 = 135 ""
;;     region8 = 187 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx) -> i8 tail
;;     fn0 = colocated u805306368:11 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32):
;;                                     v170 = stack_addr.i64 ss0
;;                                     store notrap aligned region7 v2, v170
;;                                     v171 = stack_addr.i64 ss1
;;                                     store notrap aligned region8 v4, v171
;; @0020                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v8 = load.i64 notrap aligned region2 v7
;; @0020                               v9 = iconst.i64 1
;; @0020                               v10 = iadd v8, v9  ; v9 = 1
;; @0020                               v11 = iconst.i64 0
;; @0020                               v12 = icmp sge v10, v11  ; v11 = 0
;; @0020                               brif v12, block2, block3(v10)
;;
;;                                 block2 cold:
;; @0020                               v180 = iadd.i64 v8, v9  ; v9 = 1
;; @0020                               store notrap aligned region2 v180, v7
;; @0020                               v14 = call fn0(v0), stack_map=[i32 @ ss0+0, i32 @ ss1+0]
;; @0020                               v16 = load.i64 notrap aligned region2 v7
;; @0020                               jump block3(v16)
;;
;;                                 block3(v133: i64):
;;                                     v169 = load.i32 notrap aligned region7 v170
;; @002b                               trapz v169, user16
;; @002b                               v24 = load.i64 notrap aligned readonly can_move region3 v7+24
;; @002b                               v22 = uextend.i64 v169
;; @002b                               v25 = iadd v24, v22
;; @002b                               v26 = iconst.i64 16
;; @002b                               v27 = iadd v25, v26  ; v26 = 16
;; @002b                               v28 = load.i32 user2 readonly region5 v27
;; @002b                               v30 = uextend.i64 v3
;; @002b                               v31 = uextend.i64 v6
;; @002b                               v34 = iadd v30, v31
;; @002b                               v29 = uextend.i64 v28
;; @002b                               v35 = icmp ugt v34, v29
;; @002b                               trapnz v35, user17
;;                                     v163 = load.i32 notrap aligned region8 v171
;; @002b                               trapz v163, user16
;; @002b                               v48 = uextend.i64 v163
;; @002b                               v51 = iadd v24, v48
;; @002b                               v53 = iadd v51, v26  ; v26 = 16
;; @002b                               v54 = load.i32 user2 readonly region5 v53
;; @002b                               v56 = uextend.i64 v5
;; @002b                               v60 = iadd v56, v31
;; @002b                               v55 = uextend.i64 v54
;; @002b                               v61 = icmp ugt v60, v55
;; @002b                               trapnz v61, user17
;; @002b                               v86 = load.i64 notrap aligned region4 v7+32
;; @002b                               v40 = iconst.i64 20
;; @002b                               v41 = iadd v25, v40  ; v40 = 20
;;                                     v173 = iconst.i64 2
;;                                     v174 = ishl v30, v173  ; v173 = 2
;; @002b                               v45 = iadd v41, v174
;; @0020                               v181 = iconst.i64 0
;; @002b                               v182 = select_spectre_guard v35, v181, v45  ; v181 = 0
;; @002b                               v183 = select_spectre_guard v35, v181, v31  ; v181 = 0
;; @002b                               v184 = select_spectre_guard v61, v181, v183  ; v181 = 0
;;                                     v178 = ishl v184, v173  ; v173 = 2
;; @002b                               v88 = uadd_overflow_trap v182, v178, user2
;; @002b                               v87 = iadd v24, v86
;; @002b                               v89 = icmp ugt v88, v87
;; @002b                               trapnz v89, user2
;; @002b                               v67 = iadd v51, v40  ; v40 = 20
;;                                     v176 = ishl v56, v173  ; v173 = 2
;; @002b                               v71 = iadd v67, v176
;; @002b                               v185 = select_spectre_guard v61, v181, v71  ; v181 = 0
;; @002b                               v95 = uadd_overflow_trap v185, v178, user2
;; @002b                               v96 = icmp ugt v95, v87
;; @002b                               trapnz v96, user2
;; @002b                               brif v184, block4, block7
;;
;;                                 block4:
;; @002b                               v97 = icmp.i64 ult v182, v185
;; @002b                               v102 = iadd.i64 v182, v178
;; @002b                               v103 = iadd.i64 v185, v178
;; @002b                               v104 = ireduce.i32 v184
;; @002b                               v105 = iadd.i32 v5, v104
;; @002b                               v43 = iconst.i64 4
;; @002b                               v128 = iconst.i32 1
;; @002b                               brif v97, block5(v182, v185, v5), block6(v102, v103, v105)
;;
;;                                 block5(v106: i64, v107: i64, v108: i32):
;; @002b                               v111 = load.i32 user2 little region6 v107
;; @002b                               store user2 little region6 v111, v106
;; @002b                               v191 = iconst.i64 4
;; @002b                               v192 = iadd v107, v191  ; v191 = 4
;; @002b                               v118 = icmp eq v192, v103
;; @002b                               v193 = iadd v106, v191  ; v191 = 4
;; @002b                               v194 = iconst.i32 1
;; @002b                               v195 = iadd v108, v194  ; v194 = 1
;; @002b                               brif v118, block7, block5(v193, v192, v195)
;;
;;                                 block6(v119: i64, v120: i64, v121: i32):
;; @002b                               v186 = iconst.i64 4
;; @002b                               v187 = isub v120, v186  ; v186 = 4
;; @002b                               v130 = load.i32 user2 little region6 v187
;; @002b                               v188 = isub v119, v186  ; v186 = 4
;; @002b                               store user2 little region6 v130, v188
;; @002b                               v131 = icmp eq v187, v185
;; @002b                               v189 = iconst.i32 1
;; @002b                               v190 = isub v121, v189  ; v189 = 1
;; @002b                               brif v131, block7, block6(v188, v187, v190)
;;
;;                                 block7:
;; @002b                               v136 = iconst.i64 6
;; @002b                               v137 = iadd.i64 v133, v136  ; v136 = 6
;; @002b                               v141 = iadd v137, v31
;; @0020                               v196 = iconst.i64 0
;; @002b                               v197 = icmp sge v141, v196  ; v196 = 0
;; @002b                               brif v197, block8, block9(v141)
;;
;;                                 block8 cold:
;; @002b                               store.i64 notrap aligned region2 v141, v7
;; @002b                               v145 = call fn0(v0)
;; @002b                               v147 = load.i64 notrap aligned region2 v7
;; @002b                               jump block9(v147)
;;
;;                                 block9(v149: i64):
;; @002f                               jump block1
;;
;;                                 block1:
;; @002f                               store.i64 notrap aligned region2 v149, v7
;; @002f                               return
;; }
