;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=copying"
;;! test = "optimize"
(module
  (type $ty (array (mut i64)))

  (func (param (ref $ty) i32 i32) (result i64 i64)
    (array.get $ty (local.get 0) (local.get 1))
    (array.get $ty (local.get 0) (local.get 2))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32) -> i64, i64 tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32):
;; @0024                               trapz v2, user16
;; @0024                               v6 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0024                               v7 = load.i64 notrap aligned readonly can_move region2 v6+24
;; @0024                               v5 = uextend.i64 v2
;; @0024                               v8 = iadd v7, v5
;; @0024                               v9 = iconst.i64 16
;; @0024                               v10 = iadd v8, v9  ; v9 = 16
;; @0024                               v11 = load.i32 user2 readonly region4 v10
;; @0024                               v12 = icmp ult v3, v11
;; @0024                               trapz v12, user17
;;                                     v41 = iconst.i32 3
;;                                     v42 = ishl v3, v41  ; v41 = 3
;; @0024                               v15 = iconst.i32 24
;; @0024                               v16 = iadd v42, v15  ; v15 = 24
;; @0024                               v17 = iadd v2, v16
;; @0024                               v18 = uextend.i64 v17
;; @0024                               v21 = iadd v7, v18
;; @0024                               v22 = load.i64 user2 little region5 v21
;; @002b                               v30 = icmp ult v4, v11
;; @002b                               trapz v30, user17
;;                                     v44 = ishl v4, v41  ; v41 = 3
;; @002b                               v34 = iadd v44, v15  ; v15 = 24
;; @002b                               v35 = iadd v2, v34
;; @002b                               v36 = uextend.i64 v35
;; @002b                               v39 = iadd v7, v36
;; @002b                               v40 = load.i64 user2 little region5 v39
;; @002e                               jump block1
;;
;;                                 block1:
;; @002e                               return v22, v40
;; }
