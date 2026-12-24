;;! target = "x86_64"
;;! test = "optimize"
;;! filter = "wasm[1]--function"
;;! flags = "-C inlining=y -Wconcurrency-support=y"

;; The callee here imports `canon context.get`, so the adapter is *not*
;; thread-transparent and the `enter-sync-call`/`exit-sync-call` calls must
;; still be emitted.

(component
  (component $A
    (core func $cget (canon context.get i32 0))

    (core module $M
      (import "" "cget" (func $cget (result i32)))
      (func (export "f'") (param i32) (result i32)
        (i32.add (local.get 0) (call $cget))
      )
    )

    (core instance $m
      (instantiate $M
        (with "" (instance (export "cget" (func $cget))))
      )
    )

    (func (export "f") (param "x" u32) (result u32)
      (canon lift (core func $m "f'"))
    )
  )

  (component $B
    (import "f" (func $f (param "x" u32) (result u32)))

    (core func $f' (canon lower (func $f)))

    (core module $N
      (import "" "f'" (func $f' (param i32) (result i32)))
      (func (export "g'") (result i32)
        (call $f' (i32.const 1234))
      )
    )

    (core instance $n
      (instantiate $N
        (with "" (instance (export "f'" (func $f'))))
      )
    )

    (func (export "g") (result u32)
      (canon lift (core func $n "g'"))
    )
  )

  (instance $a (instantiate $A))
  (instance $b
    (instantiate $B
      (with "f" (func $a "f"))
    )
  )

  (export "g" (func $b "g"))
)
;; function u1:0(i64 vmctx, i64) -> i32 tail {
;;     ss0 = explicit_slot 32, align = 8
;;     region0 = 123 ""
;;     region1 = 25 ""
;;     region2 = 42 ""
;;     region3 = 67 ""
;;     region4 = 173 ""
;;     region5 = 135 ""
;;     region6 = 68 ""
;;     region7 = 162 ""
;;     region8 = 206 ""
;;     region9 = 85 ""
;;     region10 = 113 ""
;;     region11 = 57 ""
;;     region12 = 209 ""
;;     region13 = 237 ""
;;     region14 = 126 ""
;;     region15 = 221 ""
;;     region16 = 71 ""
;;     region17 = 93 ""
;;     region18 = 184 ""
;;     region19 = 174 ""
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+16
;;     gv3 = vmctx
;;     gv4 = load.i64 notrap aligned readonly can_move region0 gv3+8
;;     gv5 = load.i64 notrap aligned region1 gv4+16
;;     gv6 = vmctx
;;     gv7 = load.i64 notrap aligned readonly can_move region0 gv6+8
;;     gv8 = load.i64 notrap aligned region1 gv7+16
;;     sig0 = (i64 vmctx, i64, i32) -> i32 tail
;;     sig1 = (i64 vmctx, i64) tail
;;     sig2 = (i64 vmctx, i64, i32, i32) tail
;;     sig3 = (i64 vmctx, i64, i32) -> i32 tail
;;     sig4 = (i64 vmctx, i64) tail writes(region3, region4, region5, region6, region7, region8, region9, region10)
;;     sig5 = (i64 vmctx, i64) -> i32 tail
;;     fn0 = colocated u2:0 sig0
;;     fn1 = colocated u0:0 sig3
;;     fn2 = colocated u2147483648:17 sig5
;;     stack_map_regions = 256..288
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64):
;; @0123                               jump block2
;;
;;                                 block2:
;;                                     jump block6
;;
;;                                 block6:
;; @0123                               v3 = load.i64 notrap aligned readonly can_move region2 v0+72
;;                                     v9 = load.i64 notrap aligned readonly can_move region11 v3+232
;;                                     v10 = load.i32 notrap aligned region12 v9
;;                                     trapz v10, user26
;;                                     jump block9
;;
;;                                 block9:
;;                                     v15 = load.i64 notrap aligned readonly can_move region0 v3+8
;;                                     v16 = load.i64 notrap aligned region3 v15+120
;;                                     v14 = stack_addr.i64 ss0
;;                                     store notrap aligned region13 v16, v14
;;                                     v8 = iconst.i32 0
;;                                     store notrap aligned region14 v8, v14+8  ; v8 = 0
;;                                     v12 = iconst.i32 1
;;                                     store notrap aligned region15 v12, v14+12  ; v12 = 1
;;                                     v17 = load.i32 notrap aligned region4 v15+112
;;                                     store notrap aligned region16 v17, v14+16
;;                                     store notrap aligned region4 v8, v15+112  ; v8 = 0
;;                                     v19 = load.i32 notrap aligned region5 v15+116
;;                                     store notrap aligned region17 v19, v14+20
;;                                     store notrap aligned region5 v8, v15+116  ; v8 = 0
;;                                     v21 = load.i64 notrap aligned region6 v15+136
;;                                     store notrap aligned region18 v21, v14+24
;;                                     store notrap aligned region3 v14, v15+120
;;                                     jump block15
;;
;;                                 block15:
;;                                     v22 = load.i64 notrap aligned readonly can_move region2 v3+72
;;                                     v24 = load.i64 notrap aligned readonly can_move region0 v22+8
;;                                     v25 = load.i32 notrap aligned region4 v24+112
;;                                     jump block16
;;
;;                                 block16:
;;                                     jump block11
;;
;;                                 block11:
;;                                     jump block12
;;
;;                                 block12:
;;                                     store.i64 notrap aligned region3 v16, v15+120
;;                                     store.i32 notrap aligned region4 v17, v15+112
;;                                     store.i32 notrap aligned region5 v19, v15+116
;;                                     jump block14
;;
;;                                 block14:
;;                                     jump block7
;;
;;                                 block7:
;;                                     jump block4
;;
;;                                 block4:
;;                                     jump block3
;;
;;                                 block3:
;;                                     jump block17
;;
;;                                 block17:
;; @0125                               jump block1
;;
;;                                 block1:
;; @0120                               v2 = iconst.i32 1234
;;                                     v38 = iadd.i32 v25, v2  ; v2 = 1234
;; @0125                               return v38
;; }
