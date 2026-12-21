;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc -O gc-heap-reservation=4294967296 -O gc-heap-guard-size=0"
;;! test = "optimize"

;; With a 4 GiB reservation and no guard region, a 1-byte access at any 32-bit
;; index is still inside the reservation, so the `i8` access has no
;; object-size checks. A 2-byte access at index `u32::MAX` would not be, so the
;; `i16` access keeps them.

(module
  (type $i8 (array (mut i8)))
  (type $i16 (array (mut i16)))

  (func (param (ref $i8) i32) (result i32)
    (array.get_u $i8 (local.get 0) (local.get 1))
  )

  (func (param (ref $i16) i32) (result i32)
    (array.get_u $i16 (local.get 0) (local.get 1))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32) -> i32 tail {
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
;; @002d                               trapz v2, user16
;; @002d                               v4 = uextend.i64 v2
;; @002d                               v5 = iconst.i64 0xffff_ffe4
;; @002d                               v6 = icmp ugt v4, v5  ; v5 = 0xffff_ffe4
;; @002d                               v12 = iconst.i64 0
;; @002d                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @002d                               v8 = load.i64 notrap aligned readonly can_move region2 v7+24
;; @002d                               v9 = iadd v8, v4
;; @002d                               v10 = iconst.i64 24
;; @002d                               v11 = iadd v9, v10  ; v10 = 24
;; @002d                               v13 = select_spectre_guard v6, v12, v11  ; v12 = 0
;; @002d                               v14 = load.i32 user2 readonly region4 v13
;; @002d                               v15 = icmp ult v3, v14
;; @002d                               trapz v15, user17
;; @002d                               v18 = iconst.i32 28
;; @002d                               v19 = iadd v3, v18  ; v18 = 28
;; @002d                               v20 = iadd v2, v19
;; @002d                               v21 = uextend.i64 v20
;; @002d                               v24 = iadd v8, v21
;; @002d                               v25 = load.i8 user2 little region5 v24
;; @0030                               jump block1
;;
;;                                 block1:
;; @002d                               v26 = uextend.i32 v25
;; @0030                               return v26
;; }
;;
;; function u0:1(i64 vmctx, i64, i32, i32) -> i32 tail {
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 160 ""
;;     region3 = 196 ""
;;     region4 = 108 ""
;;     region5 = 214 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32):
;; @0037                               trapz v2, user16
;; @0037                               v4 = uextend.i64 v2
;; @0037                               v5 = iconst.i64 0xffff_ffe4
;; @0037                               v6 = icmp ugt v4, v5  ; v5 = 0xffff_ffe4
;; @0037                               v12 = iconst.i64 0
;; @0037                               v7 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0037                               v8 = load.i64 notrap aligned readonly can_move region2 v7+24
;; @0037                               v9 = iadd v8, v4
;; @0037                               v10 = iconst.i64 24
;; @0037                               v11 = iadd v9, v10  ; v10 = 24
;; @0037                               v13 = select_spectre_guard v6, v12, v11  ; v12 = 0
;; @0037                               v14 = load.i32 user2 readonly region4 v13
;; @0037                               v15 = icmp ult v3, v14
;; @0037                               trapz v15, user17
;; @0037                               v17 = uextend.i64 v14
;;                                     v39 = iconst.i64 1
;;                                     v40 = ishl v17, v39  ; v39 = 1
;; @0037                               v19 = iconst.i64 32
;; @0037                               v20 = ushr v40, v19  ; v19 = 32
;; @0037                               trapnz v20, user2
;;                                     v45 = iadd v14, v14
;; @0037                               v22 = iconst.i32 28
;; @0037                               v23 = uadd_overflow_trap v45, v22, user2  ; v22 = 28
;; @0037                               v27 = uadd_overflow_trap v2, v23, user2
;; @0037                               v30 = uextend.i64 v27
;; @0037                               v33 = iadd v8, v30
;;                                     v57 = iadd v3, v3
;; @0037                               v26 = iadd v57, v22  ; v22 = 28
;; @0037                               v28 = isub v23, v26
;; @0037                               v29 = uextend.i64 v28
;; @0037                               v34 = isub v33, v29
;; @0037                               v35 = load.i16 user2 little region5 v34
;; @003a                               jump block1
;;
;;                                 block1:
;; @0037                               v36 = uextend.i32 v35
;; @003a                               return v36
;; }
