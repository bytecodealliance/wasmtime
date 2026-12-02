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
;;     sig0 = (i64 vmctx) preserve_all
;;     fn0 = colocated u1073741824:11 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32):
;;                                     v160 = stack_addr.i64 ss0
;;                                     store notrap aligned region7 v2, v160
;;                                     v161 = stack_addr.i64 ss1
;;                                     store notrap aligned region8 v4, v161
;; @0020                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v8 = load.i64 notrap aligned region2 v7
;; @0020                               v9 = iconst.i64 1
;; @0020                               v10 = iadd v8, v9  ; v9 = 1
;; @0020                               v11 = iconst.i64 0
;; @0020                               v12 = icmp sge v10, v11  ; v11 = 0
;; @0020                               brif v12, block2, block3(v10)
;;
;;                                 block2 cold:
;; @0020                               v170 = iadd.i64 v8, v9  ; v9 = 1
;; @0020                               store notrap aligned region2 v170, v7
;; @0020                               call fn0(v0), stack_map=[i32 @ ss0+0, i32 @ ss1+0]
;; @0020                               v15 = load.i64 notrap aligned region2 v7
;; @0020                               jump block3(v15)
;;
;;                                 block3(v124: i64):
;;                                     v159 = load.i32 notrap aligned region7 v160
;; @002b                               trapz v159, user16
;; @002b                               v23 = load.i64 notrap aligned readonly can_move region3 v7+24
;; @002b                               v21 = uextend.i64 v159
;; @002b                               v24 = iadd v23, v21
;; @002b                               v25 = iconst.i64 16
;; @002b                               v26 = iadd v24, v25  ; v25 = 16
;; @002b                               v27 = load.i32 user2 readonly region5 v26
;; @002b                               v29 = uextend.i64 v3
;; @002b                               v30 = uextend.i64 v6
;; @002b                               v33 = iadd v29, v30
;; @002b                               v28 = uextend.i64 v27
;; @002b                               v34 = icmp ugt v33, v28
;; @002b                               trapnz v34, user17
;;                                     v153 = load.i32 notrap aligned region8 v161
;; @002b                               trapz v153, user16
;; @002b                               v45 = uextend.i64 v153
;; @002b                               v48 = iadd v23, v45
;; @002b                               v50 = iadd v48, v25  ; v25 = 16
;; @002b                               v51 = load.i32 user2 readonly region5 v50
;; @002b                               v53 = uextend.i64 v5
;; @002b                               v57 = iadd v53, v30
;; @002b                               v52 = uextend.i64 v51
;; @002b                               v58 = icmp ugt v57, v52
;; @002b                               trapnz v58, user17
;; @002b                               v77 = load.i64 notrap aligned region4 v7+32
;; @002b                               v39 = iconst.i64 20
;; @002b                               v40 = iadd v24, v39  ; v39 = 20
;;                                     v163 = iconst.i64 2
;;                                     v164 = ishl v29, v163  ; v163 = 2
;; @002b                               v44 = iadd v40, v164
;;                                     v168 = ishl v30, v163  ; v163 = 2
;; @002b                               v79 = uadd_overflow_trap v44, v168, user2
;; @002b                               v78 = iadd v23, v77
;; @002b                               v80 = icmp ugt v79, v78
;; @002b                               trapnz v80, user2
;; @002b                               v64 = iadd v48, v39  ; v39 = 20
;;                                     v166 = ishl v53, v163  ; v163 = 2
;; @002b                               v68 = iadd v64, v166
;; @002b                               v86 = uadd_overflow_trap v68, v168, user2
;; @002b                               v87 = icmp ugt v86, v78
;; @002b                               trapnz v87, user2
;; @002b                               brif.i32 v6, block4, block7
;;
;;                                 block4:
;; @002b                               v88 = icmp.i64 ult v44, v68
;; @002b                               v93 = iadd.i64 v44, v168
;; @002b                               v94 = iadd.i64 v68, v168
;; @002b                               v96 = iadd.i32 v5, v6
;; @002b                               v42 = iconst.i64 4
;; @002b                               v119 = iconst.i32 1
;; @002b                               brif v88, block5(v44, v68, v5), block6(v93, v94, v96)
;;
;;                                 block5(v97: i64, v98: i64, v99: i32):
;; @002b                               v102 = load.i32 user2 little region6 v98
;; @002b                               store user2 little region6 v102, v97
;; @002b                               v176 = iconst.i64 4
;; @002b                               v177 = iadd v98, v176  ; v176 = 4
;; @002b                               v109 = icmp eq v177, v94
;; @002b                               v178 = iadd v97, v176  ; v176 = 4
;; @002b                               v179 = iconst.i32 1
;; @002b                               v180 = iadd v99, v179  ; v179 = 1
;; @002b                               brif v109, block7, block5(v178, v177, v180)
;;
;;                                 block6(v110: i64, v111: i64, v112: i32):
;; @002b                               v171 = iconst.i64 4
;; @002b                               v172 = isub v111, v171  ; v171 = 4
;; @002b                               v121 = load.i32 user2 little region6 v172
;; @002b                               v173 = isub v110, v171  ; v171 = 4
;; @002b                               store user2 little region6 v121, v173
;; @002b                               v122 = icmp eq v172, v68
;; @002b                               v174 = iconst.i32 1
;; @002b                               v175 = isub v112, v174  ; v174 = 1
;; @002b                               brif v122, block7, block6(v173, v172, v175)
;;
;;                                 block7:
;; @002b                               v127 = iconst.i64 6
;; @002b                               v128 = iadd.i64 v124, v127  ; v127 = 6
;; @002b                               v132 = iadd v128, v30
;; @0020                               v181 = iconst.i64 0
;; @002b                               v182 = icmp sge v132, v181  ; v181 = 0
;; @002b                               brif v182, block8, block9(v132)
;;
;;                                 block8 cold:
;; @002b                               store.i64 notrap aligned region2 v132, v7
;; @002b                               call fn0(v0)
;; @002b                               v137 = load.i64 notrap aligned region2 v7
;; @002b                               jump block9(v137)
;;
;;                                 block9(v139: i64):
;; @002f                               jump block1
;;
;;                                 block1:
;; @002f                               store.i64 notrap aligned region2 v139, v7
;; @002f                               return
;; }
