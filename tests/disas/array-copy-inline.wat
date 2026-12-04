;;! target = 'x86_64'
;;! test = 'optimize'
;;! flags = '-Wgc'

;; A small, constant-length `array.copy` is expanded inline as wide loads
;; followed by stores instead of calling the `memory_copy` libcall. The byte
;; range is covered greedily with the widest convenient access, so 7 `i32`s (28
;; bytes) become an `i8x16` + `i64` + `i32`, and every chunk is loaded before any
;; is stored so overlapping ranges still copy correctly.

(module
  (type $a (array (mut i32)))

  (func $copy (param (ref $a) i32 (ref $a) i32)
    (array.copy $a $a (local.get 0) (local.get 1) (local.get 2) (local.get 3) (i32.const 7))
  )
)
;; function u0:0(i64 vmctx, i64, i32, i32, i32, i32) tail {
;;     region0 = 8 "VMContext+0x8"
;;     region1 = 67108888 "VMStoreContext+0x18"
;;     region2 = 67108896 "VMStoreContext+0x20"
;;     region3 = 67108904 "VMStoreContext+0x28"
;;     region4 = 536870912 "GcHeap"
;;     gv0 = vmctx
;;     gv1 = load.i64 notrap aligned readonly can_move region0 gv0+8
;;     gv2 = load.i64 notrap aligned region1 gv1+24
;;     stack_limit = gv2
;;
;;                                 block0(v0: i64, v1: i64, v2: i32, v3: i32, v4: i32, v5: i32):
;; @002a                               trapz v2, user16
;; @002a                               v8 = load.i64 notrap aligned readonly can_move region0 v0+8
;; @002a                               v9 = load.i64 notrap aligned readonly can_move region2 v8+32
;; @002a                               v7 = uextend.i64 v2
;; @002a                               v10 = iadd v9, v7
;; @002a                               v11 = iconst.i64 16
;; @002a                               v12 = iadd v10, v11  ; v11 = 16
;; @002a                               v13 = load.i32 user2 readonly region4 v12
;; @002a                               v15 = uextend.i64 v3
;;                                     v85 = iconst.i64 7
;; @002a                               v19 = iadd v15, v85  ; v85 = 7
;; @002a                               v14 = uextend.i64 v13
;; @002a                               v20 = icmp ugt v19, v14
;; @002a                               trapnz v20, user17
;; @002a                               trapz v4, user16
;; @002a                               v33 = uextend.i64 v4
;; @002a                               v36 = iadd v9, v33
;; @002a                               v38 = iadd v36, v11  ; v11 = 16
;; @002a                               v39 = load.i32 user2 readonly region4 v38
;; @002a                               v41 = uextend.i64 v5
;; @002a                               v45 = iadd v41, v85  ; v85 = 7
;; @002a                               v40 = uextend.i64 v39
;; @002a                               v46 = icmp ugt v45, v40
;; @002a                               trapnz v46, user17
;; @002a                               v71 = load.i64 notrap aligned region3 v8+40
;;                                     v86 = iconst.i64 0
;; @002a                               v25 = iconst.i64 20
;; @002a                               v26 = iadd v10, v25  ; v25 = 20
;;                                     v93 = iconst.i64 2
;;                                     v94 = ishl v15, v93  ; v93 = 2
;; @002a                               v30 = iadd v26, v94
;; @002a                               v32 = select_spectre_guard v20, v86, v30  ; v86 = 0
;; @002a                               v61 = select_spectre_guard v20, v86, v85  ; v86 = 0, v85 = 7
;; @002a                               v63 = select_spectre_guard v46, v86, v61  ; v86 = 0
;;                                     v98 = ishl v63, v93  ; v93 = 2
;; @002a                               v73 = uadd_overflow_trap v32, v98, user2
;; @002a                               v72 = iadd v9, v71
;; @002a                               v74 = icmp ugt v73, v72
;; @002a                               trapnz v74, user2
;; @002a                               v52 = iadd v36, v25  ; v25 = 20
;;                                     v96 = ishl v41, v93  ; v93 = 2
;; @002a                               v56 = iadd v52, v96
;; @002a                               v58 = select_spectre_guard v46, v86, v56  ; v86 = 0
;; @002a                               v80 = uadd_overflow_trap v58, v98, user2
;; @002a                               v81 = icmp ugt v80, v72
;; @002a                               trapnz v81, user2
;; @002a                               v82 = load.i8x16 notrap aligned little region4 v58
;; @002a                               v83 = load.i64 notrap aligned little region4 v58+16
;; @002a                               v84 = load.i32 notrap aligned little region4 v58+24
;; @002a                               store notrap aligned little region4 v82, v32
;; @002a                               store notrap aligned little region4 v83, v32+16
;; @002a                               store notrap aligned little region4 v84, v32+24
;; @002e                               jump block1
;;
;;                                 block1:
;; @002e                               return
;; }
