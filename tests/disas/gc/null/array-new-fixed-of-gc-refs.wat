;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=null"
;;! test = "optimize"

(module
  (type $ty (array (mut anyref)))

  (func (param anyref anyref anyref) (result (ref $ty))
    (array.new_fixed $ty 3 (local.get 0) (local.get 1) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) -> i32 tail {
;;     ss0 = explicit_slot 4, align = 4
;;     ss1 = explicit_slot 4, align = 4
;;     ss2 = explicit_slot 4, align = 4
;;     ss3 = explicit_slot 4, align = 4
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 65 ""
;;     region3 = 177 ""
;;     region4 = 196 ""
;;     region5 = 160 ""
;;     region6 = 130 ""
;;     region7 = 134 ""
;;     region8 = 77 ""
;;     region9 = 87 ""
;;     region10 = 108 ""
;;     region11 = 5 ""
;;     region12 = 256 "stack map"
;;     region13 = 257 "stack map"
;;     region14 = 258 "stack map"
;;     region15 = 259 "stack map"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) -> i8 tail
;;     fn0 = colocated u805306368:22 sig0
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;;                                     v156 = stack_addr.i64 ss3
;;                                     store notrap aligned region15 v2, v156
;;                                     v157 = stack_addr.i64 ss2
;;                                     store notrap aligned region14 v3, v157
;;                                     v158 = stack_addr.i64 ss1
;;                                     store notrap aligned region13 v4, v158
;; @0025                               v17 = load.i64 notrap aligned readonly can_move region2 v0+32
;; @0025                               v18 = load.i32 notrap aligned region3 v17
;;                                     v176 = iconst.i32 7
;; @0025                               v21 = uadd_overflow_trap v18, v176, user18  ; v176 = 7
;;                                     v182 = iconst.i32 -8
;; @0025                               v23 = band v21, v182  ; v182 = -8
;;                                     v155 = stack_addr.i64 ss0
;;                                     store notrap aligned region12 v23, v155
;;                                     v169 = iconst.i32 24
;; @0025                               v24 = uadd_overflow_trap v23, v169, user18  ; v169 = 24
;; @0025                               v26 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0025                               v27 = load.i64 notrap aligned region4 v26+32
;; @0025                               v25 = uextend.i64 v24
;; @0025                               v28 = icmp ule v25, v27
;; @0025                               brif v28, block2, block3
;;
;;                                 block2:
;;                                     v152 = load.i32 notrap aligned region12 v155
;;                                     v183 = iconst.i32 -1476394984
;; @0025                               v32 = load.i64 notrap aligned readonly can_move region5 v26+24
;; @0025                               v33 = uextend.i64 v152
;; @0025                               v34 = iadd v32, v33
;; @0025                               store user2 region8 v183, v34  ; v183 = -1476394984
;; @0025                               v37 = load.i64 notrap aligned readonly can_move region6 v0+40
;; @0025                               v38 = load.i32 notrap aligned readonly can_move region7 v37
;; @0025                               store user2 region9 v38, v34+4
;; @0025                               store.i32 notrap aligned region3 v24, v17
;; @0025                               v5 = iconst.i32 3
;; @0025                               v39 = iconst.i64 8
;; @0025                               v40 = iadd v34, v39  ; v39 = 8
;; @0025                               store user2 region10 v5, v40  ; v5 = 3
;; @0025                               trapz v152, user16
;;                                     v278 = iconst.i32 24
;; @0025                               v61 = uadd_overflow_trap v152, v278, user2  ; v278 = 24
;;                                     v144 = load.i32 notrap aligned region15 v156
;; @0025                               v64 = uextend.i64 v61
;; @0025                               v67 = iadd v32, v64
;;                                     v160 = iconst.i64 12
;; @0025                               v68 = isub v67, v160  ; v160 = 12
;; @0025                               store user2 little region11 v144, v68
;;                                     v136 = load.i32 notrap aligned region14 v157
;; @0025                               v96 = isub v67, v39  ; v39 = 8
;; @0025                               store user2 little region11 v136, v96
;;                                     v128 = load.i32 notrap aligned region13 v158
;; @0025                               v8 = iconst.i64 4
;; @0025                               v124 = isub v67, v8  ; v8 = 4
;; @0025                               store user2 little region11 v128, v124
;; @0029                               jump block1
;;
;;                                 block3 cold:
;; @0025                               v29 = isub.i64 v25, v27
;; @0025                               v30 = call fn0(v0, v29), stack_map=[i32 @ ss3+0, i32 @ ss2+0, i32 @ ss1+0, i32 @ ss0+0]
;; @0025                               jump block2
;;
;;                                 block1:
;; @0029                               return v152
;; }
