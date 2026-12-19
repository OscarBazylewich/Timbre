"""Times today's app on one whole run of the curve jobs in the fixtures, the same jobs as the Rust
`cargo run --release --example whole_run`: reading the sample files, every preview, every fit-curve case, every
point count and every GraphicEQ text of finite filters. Works on a temporary copy of the app (recycled after).

    ".venv\\Scripts\\python.exe" rust\\tools\\time_whole_run.py [runs]

Writes reports\\curves-whole-run-python.json.
"""
import copy
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
sys.path.insert(0, os.path.join(ROOT, "app", "tools"))
sys.path.insert(0, HERE)


def main():
    import app_copy
    from fixtures_common import recycle
    runs = int(sys.argv[1]) if len(sys.argv) > 1 else 3
    base, top = app_copy.make_copy()
    try:
        app_copy.use_copy(top)
        from eq import engines, settings
        import textfile
        for m in (engines, settings, textfile):
            assert os.path.realpath(m.__file__).startswith(os.path.realpath(top) + os.sep), m.__file__
        fx = json.load(open(os.path.join(ROOT, "rust", "curves", "tests", "fixtures", "curves.json"), encoding="utf-8"))
        texts_files = {f["path"]: None for f in fx["files"]}
        bytes_text = {b["name"]: b["text"] for b in fx["bytes"]}

        def cfg_of(site, adjust=None):
            cfg = copy.deepcopy(settings.DEFAULTS)
            cfg["site"] = dict(site)
            if adjust is not None:
                cfg["target_adjust"] = dict(adjust)
            return cfg

        def one_run():
            for p in texts_files:  # reading the sample files
                texts_files[p] = textfile.read_fr(os.path.join(ROOT, p))

            def text(r):
                return texts_files[r["file"]] if "file" in r else fx["crafted"][r["crafted"]] if "crafted" in r else bytes_text[r["bytes"]]
            for p in fx["previews"]:
                try:
                    engines.preview_curve(cfg_of(p["site"]), [text(t) for t in p["texts"]])
                except Exception:  # (a refused one counts as done)
                    pass
            for case in fx["loads"]:
                try:
                    engines.load_curves(cfg_of(case["site"], case["adjust"]), [text(t) for t in case["measurements"]], text(case["target"]))
                except Exception:
                    pass
            for c in fx["count_points"]:
                engines.count_points(text(c))
            for g in fx["graphic"]:
                if all(isinstance(f[k], (int, float)) for f in g["filters"] for k in ("freq", "gain", "q")):
                    engines.graphic_eq_text(cfg_of(dict(settings.DEFAULTS["site"], sample_rate=g["rate"])), [dict(f, enabled=True) for f in g["filters"]])

        one_run()  # (the engine's first start and the caches, as in the app after its first use)
        times = []
        for _ in range(runs):
            t0 = time.perf_counter()
            one_run()
            times.append(time.perf_counter() - t0)
        print("today's app, one whole run:", ", ".join(f"{t:.3f} s" for t in times))
        out = os.path.join(ROOT, "reports", "curves-whole-run-python.json")
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with open(out, "w", encoding="utf-8") as fh:
            json.dump({"seconds": times}, fh)
    finally:
        os.chdir(ROOT)
        recycle(base)


if __name__ == "__main__":
    main()
