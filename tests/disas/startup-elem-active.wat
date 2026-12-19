;;! target = 'x86_64'
;;! test = 'optimize'
;;! filter = 'module_start'
;;! flags = '-Wgc -Wfunction-references'

(module
  (table 10 anyref)

  (elem (i32.const 1) (ref i31)
    (item (ref.i31 (i32.const 10)))
    (item (ref.i31 (i32.const 11)))
    (item (ref.i31 (i32.const 12)))
  )
)
;; function u2415919104:1(i64 vmctx, i64, i64, i64) -> i8 system_v {
;;     region0 = 123 ""
;;     region1 = 243 ""
;;     region2 = 72 ""
;;     region3 = 231 ""
;;     region4 = 67 ""
;;     region5 = 68 ""
;;     sig0 = (i64 vmctx, i64) tail
;;     fn0 = colocated u2415919104:0 sig0
;;     stack_map_regions = 256..288
;;
;; block0(v0: i64, v1: i64, v2: i64, v3: i64):
;;     jump block1
;;
;; block1:
;;     v7 = get_frame_pointer.i64 
;;     v6 = load.i64 notrap aligned readonly can_move region0 v0+8
;;     store notrap aligned region1 v7, v6+64
;;     v8 = get_stack_pointer.i64 
;;     store notrap aligned region2 v8, v6+56
;;     v9 = get_exception_handler_address.i64 block1, 0
;;     store notrap aligned region3 v9, v6+72
;;     try_call fn0(v0, v1), sig0, block2, [ default: block3 ]
;;
;; block2:
;;     v14 = iconst.i8 1
;;     return v14  ; v14 = 1
;;
;; block3:
;;     v11 = iconst.i64 1
;;     store notrap aligned region4 v11, v6+120  ; v11 = 1
;;     v4 = iconst.i64 0
;;     store notrap aligned region5 v4, v6+136  ; v4 = 0
;;     v13 = iconst.i8 0
;;     return v13  ; v13 = 0
;; }
;;
;; function u2415919104:0(i64 vmctx, i64) tail {
;;     region0 = 93 ""
;;     region1 = 211 ""
;;     region2 = 117 ""
;;     stack_map_regions = 256..288
;;
;; block0(v0: i64, v1: i64):
;;     v4 = load.i64 notrap aligned region1 v0+56
;;     v5 = ireduce.i32 v4
;;     v6 = uextend.i64 v5
;;     v80 = iconst.i64 4
;;     v86 = icmp ult v6, v80  ; v80 = 4
;;     trapnz v86, user6
;;     v13 = load.i64 notrap aligned region0 v0+48
;;     v97 = iconst.i32 21
;;     v2 = iconst.i32 1
;;     v108 = icmp ule v5, v2  ; v2 = 1
;;     v73 = iconst.i64 0
;;     v17 = iadd v13, v80  ; v80 = 4
;;     v36 = select_spectre_guard v108, v73, v17  ; v73 = 0
;;     store user6 aligned region2 v97, v36  ; v97 = 21
;;     v111 = iconst.i32 23
;;     v117 = iconst.i32 2
;;     v123 = icmp ule v5, v117  ; v117 = 2
;;     v125 = iconst.i64 8
;;     v51 = iadd v13, v125  ; v125 = 8
;;     v53 = select_spectre_guard v123, v73, v51  ; v73 = 0
;;     store user6 aligned region2 v111, v53  ; v111 = 23
;;     v127 = iconst.i32 25
;;     v3 = iconst.i32 3
;;     v138 = icmp ule v5, v3  ; v3 = 3
;;     v140 = iconst.i64 12
;;     v68 = iadd v13, v140  ; v140 = 12
;;     v70 = select_spectre_guard v138, v73, v68  ; v73 = 0
;;     store user6 aligned region2 v127, v70  ; v127 = 25
;;     return
;; }
