# How fast temporary files are

Measured on January 1 2027 at 1:21 AM PST, on an Intel Core i9-10910 in a Linux container (Docker on a Mac), in `/dev/shm`, with no other
build or test running in the container. The Mac itself was not idle, so differences of a few percent mean nothing.

- **ours, rustc** and **ours, Rattle** are this library, built by `cargo build --release` (rustc 1.96.1) and by Rattle's O3 (commit `3237c1496`).
  The Rattle program is built with `proved = False`, as its rule says, from the sources that `bazel build` proves.
- **tempfile 3.27.0** is built by `cargo build --release`. No public library for Rattle was compared.

Each number is for making and removing 1,000: directories (`dir`), `NamedTempFile`s (`file`), files from `tempfile_in` (`nameless`), and
directories of which 100 exist at once (`kept`). Times are milliseconds, the median of 7 runs, each itself the median of its rounds. Lower is better.

| What | tempfile 3.27.0, rustc | ours, rustc | ours, Rattle |
|---|---|---|---|
| dir | 9.76 | 8.99 | 8.15 |
| file | 5.24 | 4.92 | 5.20 |
| nameless | 2.77 | 2.83 | 2.78 |
| kept | 9.00 | 8.80 | 7.92 |

Most of that is the system's work. Directories are faster in Rattle, and files are the same within the noise.

```sh
RATTLE=/path/to/rattle/rattle OUT=/some/folder ./run.sh build
OUT=/some/folder ./run.sh measure
```

## Raw numbers

Run, what, program, median and least nanoseconds of a round.

```
1 dir original-rustc 12091205 8900478
1 dir ours-rustc 12215092 9248948
1 dir ours-rattle 9615756 8497423
1 file original-rustc 6604985 5314455
1 file ours-rustc 7015898 4580136
1 file ours-rattle 5675054 4637273
1 nameless original-rustc 3664173 3037542
1 nameless ours-rustc 2943162 2852210
1 nameless ours-rattle 2954804 2880756
1 kept original-rustc 10505149 9032516
1 kept ours-rustc 10588777 9057572
1 kept ours-rattle 9877578 7550388
2 dir original-rustc 9755104 8716062
2 dir ours-rustc 9939453 8734471
2 dir ours-rattle 8281287 7391597
2 file original-rustc 5045339 4390448
2 file ours-rustc 5013338 4345801
2 file ours-rattle 4982462 4389298
2 nameless original-rustc 2715175 2661056
2 nameless ours-rustc 2761129 2681970
2 nameless ours-rattle 2765208 2697965
2 kept original-rustc 9000844 8271058
2 kept ours-rustc 8488880 8325051
2 kept ours-rattle 8011891 7254981
3 dir original-rustc 8943702 8408806
3 dir ours-rustc 8986979 8124640
3 dir ours-rattle 7755312 7118759
3 file original-rustc 4987992 4324992
3 file ours-rustc 4563289 4308814
3 file ours-rattle 5111188 4429578
3 nameless original-rustc 2769312 2723513
3 nameless ours-rustc 2745763 2671278
3 nameless ours-rattle 2767335 2691130
3 kept original-rustc 8987244 8346082
3 kept ours-rustc 8513731 8339484
3 kept ours-rattle 8046519 7196217
4 dir original-rustc 12400889 8426213
4 dir ours-rustc 8641531 8370149
4 dir ours-rattle 7508201 7388918
4 file original-rustc 5238734 4526013
4 file ours-rustc 4587476 4423802
4 file ours-rattle 4750441 4349905
4 nameless original-rustc 2774314 2681745
4 nameless ours-rustc 2752187 2699393
4 nameless ours-rattle 2782904 2699360
4 kept original-rustc 8440007 8138303
4 kept ours-rustc 8272942 8013602
4 kept ours-rattle 7119954 7012119
5 dir original-rustc 9323972 7922294
5 dir ours-rustc 8562956 7758335
5 dir ours-rattle 8153480 6919871
5 file original-rustc 4317851 4156632
5 file ours-rustc 4232996 4092981
5 file ours-rattle 5610843 4528520
5 nameless original-rustc 2722871 2685705
5 nameless ours-rustc 2829863 2661925
5 nameless ours-rattle 2757448 2699163
5 kept original-rustc 8856274 8260293
5 kept ours-rustc 8844327 8299898
5 kept ours-rattle 7507291 7412821
6 dir original-rustc 9544198 8524765
6 dir ours-rustc 8898676 8444224
6 dir ours-rattle 7765082 7372038
6 file original-rustc 5955912 4824906
6 file ours-rustc 5625261 4612321
6 file ours-rattle 5198880 4557882
6 nameless original-rustc 3425373 2899536
6 nameless ours-rustc 3074188 2863506
6 nameless ours-rattle 3615819 3155549
6 kept original-rustc 12386024 10196794
6 kept ours-rustc 9705864 8935588
6 kept ours-rattle 7917996 7545996
7 dir original-rustc 9756637 8966588
7 dir ours-rustc 12226817 8975375
7 dir ours-rattle 10024059 7706702
7 file original-rustc 5744331 4933163
7 file ours-rustc 4917895 4645252
7 file ours-rattle 5234893 4718400
7 nameless original-rustc 3039316 2984809
7 nameless ours-rustc 3021432 2910486
7 nameless ours-rattle 3048338 2984766
7 kept original-rustc 9236572 8659376
7 kept ours-rustc 8797808 8553301
7 kept ours-rattle 7409038 7323787
```
