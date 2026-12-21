;;! target = "x86_64"
;;! flags = "-W function-references,gc -C collector=drc"
;;! test = "optimize"

;; With the default GC heap reservation, every 32-bit GC heap index plus the
;; element size lands in the reservation or guard region, so `array.get` in a
;; loop has no object-size checks, only the null check, the length load and
;; the `index < len` check.

(module
  (type $ty (array (mut i32)))

  (func (param (ref $ty)) (result i32)
    (local $i i32) (local $sum i32)
    (loop $loop
      (local.set $sum
        (i32.add (local.get $sum)
                 (array.get $ty (local.get 0) (local.get $i))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $loop (i32.lt_u (local.get $i) (i32.const 100))))
    (local.get $sum)
  )
)
;; function u0:0(i64 vmctx, i64, i32) -> i32 tail {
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
;;                                 block0(v0: i64, v1: i64, v2: i32):
;; @001d                               v3 = iconst.i32 0
;; @0027                               v8 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @0027                               v9 = load.i64 notrap aligned readonly can_move region2 v8+24
;; @0027                               v7 = uextend.i64 v2
;; @0027                               v10 = iadd v9, v7
;; @0027                               v11 = iconst.i64 24
;; @0027                               v12 = iadd v10, v11  ; v11 = 24
;;                                     v31 = iconst.i32 2
;; @0027                               v17 = iconst.i32 28
;; @002f                               v26 = iconst.i32 1
;; @0036                               v28 = iconst.i32 100
;; @001f                               jump block2(v3, v3)  ; v3 = 0, v3 = 0
;;
;;                                 block2(v4: i32, v6: i32):
;; @0027                               trapz.i32 v2, user16
;; @0027                               v34 = iadd.i64 v10, v11  ; v11 = 24
;; @0027                               v13 = load.i32 user2 readonly region4 v34
;; @0027                               v14 = icmp ult v6, v13
;; @0027                               trapz v14, user17
;;                                     v35 = iconst.i32 2
;;                                     v36 = ishl v6, v35  ; v35 = 2
;; @0027                               v37 = iconst.i32 28
;; @0027                               v38 = iadd v36, v37  ; v37 = 28
;; @0027                               v19 = iadd.i32 v2, v38
;; @0027                               v20 = uextend.i64 v19
;; @0027                               v23 = iadd.i64 v9, v20
;; @0027                               v24 = load.i32 user2 little region5 v23
;; @002f                               v39 = iconst.i32 1
;; @0031                               v40 = iadd v6, v39  ; v39 = 1
;; @0036                               v41 = iconst.i32 100
;; @0039                               v42 = icmp ult v40, v41  ; v41 = 100
;; @002a                               v25 = iadd v4, v24
;; @003a                               brif v42, block2(v25, v40), block4
;;
;;                                 block4:
;; @003c                               jump block3
;;
;;                                 block3:
;; @003f                               jump block1
;;
;;                                 block1:
;; @003f                               return v25
;; }
