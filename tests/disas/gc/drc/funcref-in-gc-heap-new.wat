;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc"
;;! test = "optimize"

(module
  (type $ty (struct (field (mut funcref))))

  (func (param funcref) (result (ref $ty))
    (struct.new $ty (local.get 0))
  )
)
;; function u0:0(i64 vmctx, i64, i64) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 130 ""
;;     region3 = 134 ""
;;     region4 = 160 ""
;;     region5 = 147 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     sig0 = (i64 vmctx, i64) -> i64 tail
;;     sig1 = (i64 vmctx, i32, i32, i32, i32) -> i32 tail
;;     fn0 = colocated u805306368:24 sig0
;;     fn1 = colocated u805306368:23 sig1
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i64):
;; @0020                               v3 = call fn0(v0, v2)
;; @0020                               v6 = iconst.i32 -1342177280
;; @0020                               v7 = load.i64 notrap aligned readonly can_move region2 v0+40
;; @0020                               v8 = load.i32 notrap aligned readonly can_move region3 v7
;; @0020                               v5 = iconst.i32 32
;; @0020                               v9 = iconst.i32 8
;; @0020                               v10 = call fn1(v0, v6, v8, v5, v9)  ; v6 = -1342177280, v5 = 32, v9 = 8
;; @0020                               v4 = ireduce.i32 v3
;; @0020                               v11 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0020                               v12 = load.i64 notrap aligned readonly can_move region4 v11+24
;; @0020                               v13 = uextend.i64 v10
;; @0020                               v14 = iadd v12, v13
;; @0020                               v15 = iconst.i64 24
;; @0020                               v16 = iadd v14, v15  ; v15 = 24
;; @0020                               store user2 little region5 v4, v16
;; @0023                               jump block1
;;
;;                                 block1:
;; @0023                               return v10
;; }
