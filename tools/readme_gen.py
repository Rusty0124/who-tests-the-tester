#!/usr/bin/env python3
"""Generates README.md from the freeze-era evidence loaded by report.py."""
import importlib.util, json, pathlib, collections

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("report", HERE / "report.py")
rep = importlib.util.module_from_spec(spec); spec.loader.exec_module(rep)
EL = rep.EL
ROOT, EV, TGT = EL.ROOT, EL.EV, EL.TGT
rd = EL.rd
TAB = chr(9)

def comma(n):
    return format(int(n), ",") if isinstance(n, int) else str(n)

def _fz(name):
    o = {"execs": 0, "cov": 0, "oom": 0, "timeout": 0, "crash": 0}
    for l in (rd(EV / name, "") or "").splitlines():
        if l.startswith("#") and "oom/timeout/crash:" in l:
            try:
                o["execs"] = int(l.split("#", 1)[1].split(":")[0])
                t = l.split()
                for i, x in enumerate(t):
                    if x == "cov:" and i + 1 < len(t): o["cov"] = int(t[i + 1])
                q = l[l.find("oom/timeout/crash:") + 18:].split()[0].split("/")
                o["oom"], o["timeout"], o["crash"] = int(q[0]), int(q[1]), int(q[2])
            except Exception:
                pass
    return o

d = rep.load()
hdr = rd(TGT / "upstream" / "stb_image.h", "") or ""
line1 = hdr.splitlines()[0] if hdr else ""
version = line1.split(" - ")[1].split(" ")[0] if " - " in line1 else "unknown"
up_sha = (rd(TGT / "upstream" / "UPSTREAM_SHA", "") or "").strip()[:7]
abi = len(d["abi"])
translated = sorted(d["translated"])
untr = [f for f in rep.FORMATS if f not in d["translated"]]
un_upper = ", ".join(f.upper() for f in untr)
translated_desc = " and ".join(f.upper() for f in translated) if translated else "no"
inter = rep.interop_info(d) or {}
txt = d["interop"] or ""
gen_jpeg = txt.count("gen_corpus/jpeg/")
fixed = (inter.get("files") or 0) - gen_jpeg
same = inter.get("same")
png = rep.fam_stats(d["runs"], "Core").get("png", collections.Counter())
jpeg = rep.fam_stats(d["jpeg"]["jpeg_gen1m_a13b.jsonl"], "Core").get("jpeg", collections.Counter())
ja = rep.fam_stats(d["jpeg"]["jpeg_gen1m_a13b.jsonl"], "Core").get("?", collections.Counter())
cb = rep.disclosure_stats(d)["cb_prefix"]
a8b = d.get("a8b") or {}
png_fz = _fz("a8b_fuzz_png.log")
jpg_fz = _fz("a8b_fuzz_jpeg.log")
bs = rep.bench_stats(d).get("png") or {}
js = (d.get("jpeg_speed") or {}).get("summary") or {}
ov = js.get("overall") or {}
rr = (js.get("groups") or {}).get("real") or {}
gg = (js.get("groups") or {}).get("generated") or {}
up = (d.get("up") or {}).get("totals") or {}
ac = d.get("anticheat") or ""
oom = d.get("oom") or ""
oom_ok = ("C   :" in oom and "Rust:" in oom and "outofmem" in oom)
asserts = rep.disclosure_stats(d)["asserts"]

L = []
L.append("Verimun")
L.append("")
L.append('Code and evidence for "Who Tests the Tester? Measuring Differential Testing of an LLM-Assisted C-to-Rust Translation" (ReCode 2027).')
L.append("")
L.append("An experiment in testing an AI-assisted C-to-Rust translation where the evidence is the product. The target is stb_image.h " + version + " (upstream commit " + up_sha + "). The question: can AI coding agents, running unattended, translate a real C library into safe Rust and produce evidence that the Rust behaves the same as the C?")
L.append("")
L.append("Status: research artifact for the paper above, not a finished product, no formal equivalence argument. Nothing here has been reviewed by an outside party.")
L.append("")
L.append('Raw logs and run outputs under evidence/ are unedited: they carry the build machine\'s own paths and the working shorthand "c2r" (C-to-Rust), used throughout development before this repo took the Verimun name.')
_drift = rep.tag_drift() if rep.frozen_key() != rep.MARKER_KEY else None
if _drift:
    L.append("")
    L.append("Evidence describes tag " + _drift["tag"] + "; main has changed " + str(_drift["count"]) +
             " files since (" + ", ".join(_drift["files"][:20]) + "). Read " + rep.repo_url() + "/tree/" +
             _drift["tag"] + " for the evidence as published.")
L.append("")
L.append("What is translated")
L.append("")
L.append("The " + translated_desc + " decoders, into a Rust core (#![forbid(unsafe_code)]) behind a C-ABI shim of " + str(abi) + " symbols. Other formats (" + un_upper + ") are not translated. There is no C fallback in the shim: a load of an untranslated format returns NULL and sets the failure reason to " + chr(34) + "not translated" + chr(34) + "; the original C decoder is not run. The upstream run confirms this for BMP, PGM and PPM.")
L.append("")
L.append("What the evidence says (freeze-era files only)")
L.append("evidence" + TAB + "result")
L.append("Interop: Rust shim vs original C, " + str(fixed) + " fixed files + " + str(gen_jpeg) + " generated JPEGs (2026-10-20)" + TAB + str(same) + " of " + str((inter.get("same") or 0) + (inter.get("diff") or 0)) + " supported files byte-identical. The reference is clang -O2 -fwrapv -DSTBI_NO_SIMD; plain malloc/free, no custom allocator.")
if a8b:
    _t = a8b.get("triage") or {}
    _eo = a8b.get("equivalents_out") or {}
    _wc = a8b.get("wrong_call_rate") or {}
    _sc = a8b.get("scores") or {}
    _eq = " / ".join("%.2f" % _eo[k]["pct"] for k in ("hangs_caught", "hangs_excluded", "hangs_missed") if k in _eo)
    _raw = " / ".join("%.2f" % _sc[k] for k in ("hangs_caught", "hangs_excluded", "hangs_missed") if k in _sc)
    a8b_row = (f"A8b: {comma(a8b.get('registered_total'))} registered; {comma(a8b.get('caught'))} caught, "
               f"{comma(a8b.get('missed'))} missed, {comma(a8b.get('hangs'))} hangs, {comma(a8b.get('unviable'))} unviable; "
               f"raw {_raw}; equivalents-out (E only) {_eq}; {comma(_t.get('real_gap'))} real gap, {comma(_t.get('equivalent'))} equivalent, "
               f"{comma(_t.get('untestable_at_scale'))} untestable at scale, {comma(_t.get('unconfirmed'))} unconfirmed; "
               f"{_wc.get('prior_disproven')}/{_wc.get('prior_calls')} prior wrong-call rate on E claims. "
               "Details: evidence/stb_image/MUTATION_A8B.md.")
else:
    a8b_row = "not run"
L.append("Mutation testing (cargo-mutants, A8b)" + TAB + a8b_row + " cargo-mutants' baseline test ran the core package only; every mutant was built and tested against core and harness (debug.log, baseline.log).")
L.append("Differential: PNG a13b" + TAB + comma(png.get("compared", 0)) + " compared, " + str(png.get("divergences", 0)) + " divergences, " + str(png.get("unsupported", 0)) + " unsupported; " + comma(png.get("cases", 0)) + " cases")
L.append("Differential: JPEG a13b" + TAB + comma(jpeg.get("compared", 0)) + " compared, " + str(jpeg.get("divergences", 0)) + " divergences, " + str(jpeg.get("unsupported", 0)) + " unsupported; " + comma(jpeg.get("cases", 0)) + " cases")
L.append("Shim differential" + TAB + "not run at freeze (the Phase-B runs are core-only; the shim is covered by interop, threaded and upstream tests, not by a shim-vs-C differential)")
L.append("libFuzzer differential (A8b, 30 min per family)" + TAB + "PNG " + comma(png_fz["execs"]) + " execs, " + str(png_fz["crash"]) + " crashes, " + str(png_fz["oom"]) + " OOM, cov " + str(png_fz["cov"]) + "; JPEG " + comma(jpg_fz["execs"]) + " execs, " + str(jpg_fz["crash"]) + " crashes, " + str(jpg_fz["oom"]) + " OOM, cov " + str(jpg_fz["cov"]) + ". Logs: evidence/stb_image/a8b_fuzz_png.log and a8b_fuzz_jpeg.log. The JPEG OOMs are harness memory-budget artifacts: libFuzzer hit its RSS cap in the combined C+Rust process, not a decoder crash (FUZZ_A8B.md; combined-process libFuzzer RSS cap, not a decoder crash).")
L.append("PNG speed (A8b, bench profile)" + TAB + "median Rust core / C -O2 " + ("%.2f" % bs["median"] if bs else "not run") + "× (n=" + str(bs.get("n", 0)) + ", " + str(bs.get("over", 0)) + " over 1.5×)")
L.append("JPEG speed (A8b, bench profile)" + TAB + "all " + str(ov.get("files", 0)) + " decoded files: core/noSIMD " + ("%.2f" % ov.get("median_core_vs_nosimd", 0)) + "×, core/SSE2 " + ("%.2f" % ov.get("median_core_vs_sse2", 0)) + "×; shim/noSIMD " + ("%.2f" % ov.get("median_shim_vs_nosimd", 0)) + "×, shim/SSE2 " + ("%.2f" % ov.get("median_shim_vs_sse2", 0)) + "×; real n=" + str(rr.get("files", 0)) + " (" + ("%.2f" % rr.get("median_core_vs_nosimd", 0)) + "×/" + ("%.2f" % rr.get("median_core_vs_sse2", 0)) + "×), generated n=" + str(gg.get("files", 0)) + " (" + ("%.2f" % gg.get("median_core_vs_nosimd", 0)) + "×/" + ("%.2f" % gg.get("median_core_vs_sse2", 0)) + "×); " + str(js.get("skipped", 0)) + " skipped")
L.append("OOM replay (A8b)" + TAB + ("C and Rust both return outofmem; criterion 4 passes on measurement" if oom_ok else "not reproduced"))
L.append("Upstream tests (A8b)" + TAB + str(up.get("shim_pass", 0)) + " shim passes of " + str(up.get("c_pass", 0)) + " C passes; " + str(up.get("unsupported", 0)) + " unsupported (not translated); 0 shim failures")
_w = sum(1 for l in ac.splitlines() if l.lstrip().startswith("warning:"))
L.append("Lint / anti-cheat (A8b)" + TAB + ("SELFTEST PASS" if "SELFTEST PASS" in ac else "not run") + "; clippy " + str(_w) + " warnings")
L.append("Where " + chr(34) + "same as the C" + chr(34) + " breaks")
L.append("")
L.append("The C decoder has undefined behaviour on some inputs (signed integer overflow in the JPEG inverse DCT). Equivalence is defined against the freeze build worker_release_nosimd: clang -O2 -fwrapv -DSTBI_NO_SIMD, calloc-initialised heap, plain realloc, and a stack zero-initialised with -ftrivial-auto-var-init=zero. The stack flag is required because the C reads uninitialised stack in the PNG palette path (F-5, FINDINGS.md).")
L.append("")
_mm = rep.sse2_info()
L.append("SIMD (SSE2 vs scalar C, gcc): " + (str(_mm["diff"]) + " of " + str(_mm["files"]) + " JPEG files differ, max per-channel difference " + str(_mm["max"]) + ", shape/status differences " + str(_mm["shape"]) + "; scalar C aborts on signed overflow (UB) on " + str(_mm["ub"]) + " files, " + str(_mm["ub_diff"]) + " of which also differ. The differential compares Rust with the scalar build, so these are differences between two C builds. Source: evidence/stb_image/a8b_speed_r2/sse2_magnitude_gcc_20261020_122005.txt." if _mm else "not run at freeze."))
L.append("")
L.append("Flags by check: interop C is clang -O2 -fwrapv -DSTBI_NO_SIMD (Rust shim -O1); threaded C and shim are clang -O1 -g -pthread; fuzz C is clang -O1 -g -fsanitize=address -fwrapv -DSTBI_NO_SIMD -ftrivial-auto-var-init=zero.")
L.append("")
L.append("Disclosures")
L.append("")
L.append("Compared vs successful decodes: the differential counts compared requests, not only successful decodes; failures and unsupported cases are listed separately.")
L.append(str(asserts) + " C asserts were excluded from the differential; " + str(cb) + " JPEG-run cases were counted as cb_prefix_took_untranslated_loader; separately, the A6 history has 30 equivalence calls, 10 of which were disproven (evidence/stb_image/MUTATION_A8B.md); the pre-freeze A10 plain build had 273 divergences in 991,566 compared (evidence/stb_image/divergences.md; recorded as history, not counted as freeze evidence); cargo-mutants' baseline test ran the core package only; every mutant was built and tested against core and harness (debug.log, baseline.log); the A6-family baseline is hardened, not blind (evidence/stb_image/MUTATION_A8B.md); testhooks.rs mutants are test-only hooks, not public-API coverage; the slow-unit is C 0.179 s vs Rust 0.486 s; criterion 3 is met by the a13b runs.")
L.append("")
L.append("Upstream findings")
L.append("")
L.append("Two bugs in stb_image.h " + version + ", found while translating (reported upstream 2026-10-12 as nothings/stb #2012 and #2013; both open, no reply as of 2026-10-15):")
L.append("")
L.append("stbi_is_16_bit() returns 0 for 16-bit PSD files on GCC and Clang.")
L.append("stbi_zlib_decode_malloc_guesssize() never returns when initial_size is 0.")
L.append("Limitations")
L.append("One library, two formats, a " + str(fixed) + "-file fixed corpus plus " + str(gen_jpeg) + " generated JPEGs.")
L.append("No formal equivalence argument. The evidence is testing, fuzzing and mutation analysis.")
L.append("Equivalence is defined against one C build because of the undefined behaviour above.")
L.append("No test covers the deliberate zlib hang fix yet (it is a known survivor).")
L.append("The C-ABI shim used about 2.00x the core's peak RSS on the two large JPEG fuzz artifacts (2.66 vs 1.33 GiB and 1.74 vs 0.87 GiB), under the 6 GB cap. Open finding (red-team #3); not fixed.")
L.append("The pre-registration and its amendments are in BENCHMARK.md. Earlier mutation figures were measured with a test suite that no longer exists and are not reported.")
L.append("Layout")
L.append("")
L.append("BENCHMARK.md (pre-registered criteria and amendments), evidence/stb_image/ (raw results and reports), targets/stb_image/ (upstream copy, Rust core, shim, harness, corpus), tools/ (run scripts).")
L.append("")
L.append("Reproduce the checks with make verify-quick and make interop (they need the toolchain recorded in DEVLOG.md; I have not tested them on a clean machine).")
L.append("")
L.append("License")
L.append("")
L.append("This project's own code is licensed under either of MIT (LICENSE-MIT) or Apache-2.0 (LICENSE-APACHE), at your option. targets/stb_image/upstream/ is Sean Barrett's stb library, available under his MIT or public-domain terms; see targets/stb_image/upstream/LICENSE. targets/stb_image/corpus/libjpeg-turbo-testimages/ carries its own license file.")
L.append("")
(ROOT / "README.md").write_text(chr(10).join(L))
print("README.md written:", len(L), "lines")
