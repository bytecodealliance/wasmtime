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
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108864 "VMStoreContext+0x0"
;;     region3 = 67108896 "VMStoreContext+0x20"
;;     region4 = 67108904 "VMStoreContext+0x28"
;;     region5 = 536870912 "GcHeap"
;;     region6 = 1543503872 "Stack(ss0)"
;;     region7 = 1543503873 "Stack(ss1)"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     sig0 = (i64 vmctx) -> i8 tail
;;     fn0 = colocated u805306368:12 sig0
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32, v6: i32):
;;                                     v170 = stack_addr.i64 ss0
;;                                     store notrap aligned region6 v2, v170
;;                                     v171 = stack_addr.i64 ss1
;;                                     store notrap aligned region7 v4, v171
;; @0020                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v8 = load.i64 notrap aligned region2 v7
;; @0020                               v9 = iconst.i64 1
;; @0020                               v10 = iadd v8, v9  ; v9 = 1
;; @0020                               v11 = iconst.i64 0
;; @0020                               v12 = icmp sge v10, v11  ; v11 = 0
;; @0020                               brif v12, block2, block3(v10)
;;
;;                                 block2:
;;                                     v180 = iadd.i64 v8, v9  ; v9 = 1
;; @0020                               store notrap aligned region2 v180, v7
;; @0020                               v14 = call fn0(v0), stack_map=[i32 @ ss0+0, i32 @ ss1+0]
;; @0020                               v16 = load.i64 notrap aligned region2 v7
;; @0020                               jump block3(v16)
;;
;;                                 block3(v25: i64):
;; @002b                               v26 = iconst.i64 6
;; @002b                               v27 = iadd v25, v26  ; v26 = 6
;; @002b                               v22 = uextend.i64 v6
;; @002b                               v28 = iadd v27, v22
;;                                     v181 = iconst.i64 0
;;                                     v182 = icmp sge v28, v181  ; v181 = 0
;; @002b                               brif v182, block4, block5(v28)
;;
;;                                 block4:
;; @002b                               store.i64 notrap aligned region2 v28, v7
;; @002b                               v32 = call fn0(v0), stack_map=[i32 @ ss0+0, i32 @ ss1+0]
;; @002b                               v34 = load.i64 notrap aligned region2 v7
;; @002b                               jump block5(v34)
;;
;;                                 block5(v147: i64):
;;                                     v169 = load.i32 notrap aligned region6 v170
;; @002b                               trapz v169, user16
;; @002b                               v37 = load.i64 notrap aligned readonly can_move region3 v7+32
;; @002b                               v35 = uextend.i64 v169
;; @002b                               v38 = iadd v37, v35
;; @002b                               v39 = iconst.i64 16
;; @002b                               v40 = iadd v38, v39  ; v39 = 16
;; @002b                               v41 = load.i32 user2 readonly region5 v40
;; @002b                               v43 = uextend.i64 v3
;; @002b                               v47 = iadd v43, v22
;; @002b                               v42 = uextend.i64 v41
;; @002b                               v48 = icmp ugt v47, v42
;; @002b                               trapnz v48, user17
;;                                     v163 = load.i32 notrap aligned region7 v171
;; @002b                               trapz v163, user16
;; @002b                               v61 = uextend.i64 v163
;; @002b                               v64 = iadd v37, v61
;; @002b                               v66 = iadd v64, v39  ; v39 = 16
;; @002b                               v67 = load.i32 user2 readonly region5 v66
;; @002b                               v69 = uextend.i64 v5
;; @002b                               v73 = iadd v69, v22
;; @002b                               v68 = uextend.i64 v67
;; @002b                               v74 = icmp ugt v73, v68
;; @002b                               trapnz v74, user17
;; @002b                               v99 = load.i64 notrap aligned region4 v7+40
;; @002b                               v53 = iconst.i64 20
;; @002b                               v54 = iadd v38, v53  ; v53 = 20
;;                                     v173 = iconst.i64 2
;;                                     v174 = ishl v43, v173  ; v173 = 2
;; @002b                               v58 = iadd v54, v174
;;                                     v183 = iconst.i64 0
;;                                     v184 = select_spectre_guard v48, v183, v58  ; v183 = 0
;;                                     v185 = select_spectre_guard v48, v183, v22  ; v183 = 0
;;                                     v186 = select_spectre_guard v74, v183, v185  ; v183 = 0
;;                                     v178 = ishl v186, v173  ; v173 = 2
;; @002b                               v101 = uadd_overflow_trap v184, v178, user2
;; @002b                               v100 = iadd v37, v99
;; @002b                               v102 = icmp ugt v101, v100
;; @002b                               trapnz v102, user2
;; @002b                               v80 = iadd v64, v53  ; v53 = 20
;;                                     v176 = ishl v69, v173  ; v173 = 2
;; @002b                               v84 = iadd v80, v176
;;                                     v187 = select_spectre_guard v74, v183, v84  ; v183 = 0
;; @002b                               v108 = uadd_overflow_trap v187, v178, user2
;; @002b                               v109 = icmp ugt v108, v100
;; @002b                               trapnz v109, user2
;; @002b                               brif v186, block6, block9
;;
;;                                 block6:
;;                                     v151 = load.i32 notrap aligned region6 v170
;;                                     v153 = load.i32 notrap aligned region7 v171
;; @002b                               v110 = icmp.i64 ult v184, v187
;; @002b                               v115 = iadd.i64 v184, v178
;; @002b                               v116 = iadd.i64 v187, v178
;; @002b                               v117 = ireduce.i32 v186
;; @002b                               v118 = iadd.i32 v5, v117
;; @002b                               brif v110, block7(v184, v187, v5), block8(v115, v116, v118)
;;
;;                                 block7(v119: i64, v120: i64, v121: i32):
;; @002b                               v124 = load.i32 user2 little region5 v120
;; @002b                               store user2 little region5 v124, v119
;;                                     v188 = iconst.i64 4
;; @002b                               v128 = iadd v120, v188  ; v188 = 4
;; @002b                               v131 = icmp eq v128, v116
;; @002b                               v126 = iadd v119, v188  ; v188 = 4
;;                                     v189 = iconst.i32 1
;; @002b                               v130 = iadd v121, v189  ; v189 = 1
;; @002b                               brif v131, block9, block7(v126, v128, v130)
;;
;;                                 block8(v132: i64, v133: i64, v134: i32):
;; @002b                               v56 = iconst.i64 4
;; @002b                               v140 = isub v133, v56  ; v56 = 4
;; @002b                               v143 = load.i32 user2 little region5 v140
;; @002b                               v138 = isub v132, v56  ; v56 = 4
;; @002b                               store user2 little region5 v143, v138
;; @002b                               v144 = icmp eq v140, v187
;; @002b                               v141 = iconst.i32 1
;; @002b                               v142 = isub v134, v141  ; v141 = 1
;; @002b                               brif v144, block9, block8(v138, v140, v142)
;;
;;                                 block9:
;; @002f                               jump block1
;;
;;                                 block1:
;; @002f                               store.i64 notrap aligned region2 v147, v7
;; @002f                               return
;; }
