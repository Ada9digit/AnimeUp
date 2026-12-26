# AnimeUp core in Blood (experimental)

A port of the portable logic in `src/lib.rs` to [Blood](https://github.com/anomalyco/blood) 0.0.23 (pre-alpha, not for production). The Rust app is unchanged and remains the real program.

| Rust (`src/lib.rs`) | Blood (`blood/core.blood`) |
|---|---|
| `is_video`, `is_output_name`, `unique_dst` | same names |
| `Model::file_name`, `Enc::args` | `model_file`, `encoder_args` |
| `default_chunk`, `valid_jobs` | same names |
| `parse_probe`, `rate_text` | same names |

Not ported: the GUI (`eframe`), the ncnn/ffmpeg frame pipeline, the updater and the folder scan. The CLI (`blood/main.blood`) only prints names and probes a file.

```
blood test      # 4 tests, mirrors the Rust unit tests
blood build     # -> ./animeup
./animeup name FILE [OUTDIR] [SCALE]
./animeup probe FILE [FFMPEG]
```
