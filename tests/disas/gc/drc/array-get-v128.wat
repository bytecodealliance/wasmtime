;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc"
;;! test = "optimize"

(module
  (type $ty (array (mut v128)))

  (func (param (ref $ty) i32) (result v128)
    (array.get $ty (local.get 0) (local.get 1))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32) -> i8x16 tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0022                               trapz v2, user16
;; @0022                               v5 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0022                               v6 = load.i64 notrap aligned readonly can_move region2 v5+24
;; @0022                               v4 = uextend.i64 v2
;; @0022                               v7 = iadd v6, v4
;; @0022                               v8 = iconst.i64 24
;; @0022                               v9 = iadd v7, v8  ; v8 = 24
;; @0022                               v10 = load.i32 user2 readonly region4 v9
;; @0022                               v11 = icmp ult v3, v10
;; @0022                               trapz v11, user17
;;                                     v22 = iconst.i32 4
;;                                     v23 = ishl v3, v22  ; v22 = 4
;; @0022                               v14 = iconst.i32 32
;; @0022                               v15 = iadd v23, v14  ; v14 = 32
;; @0022                               v16 = iadd v2, v15
;; @0022                               v17 = uextend.i64 v16
;; @0022                               v20 = iadd v6, v17
;; @0022                               v21 = load.i8x16 user2 little region5 v20
;; @0025                               jump block1
;;
;;                                 block1:
;; @0025                               return v21
;; }
