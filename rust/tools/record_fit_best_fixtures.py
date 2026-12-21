"""Copies a sample of the fit-method study's results as the fixture the app's Best fit method (rust/fit, Method::Best)
is checked against in every run (rust/fit/tests/fixtures/best.json). No fit runs here and the app isn't started: it
reads the study harness's result files of the winner, U-p4g2-1e4-all-r2, on the bench and the app-like runs
(reports/fit-methods-2026-12-20/round2/U-p4g2-1e4-all-r2__bench.json and __app.json; the curves are fit.json's).

    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_best_fixtures.py
    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_best_fixtures.py --self-test   its own checks (no file written)

The sample: tasks chosen with a fixed seed (2 without shelves, one with each shelf, one with both), each on a problem
chosen with the same seed, every count from 1 to TOP filters. best.json holds the jobs ([problem, task]), TOP, and the
harness's columns and rows for those EQs as the file has them (each number as Python reads it, so Rust reads the same
bits); and "app": the harness's app-like run of the app's sample pair (its name, its place in the harness's list,
which seeds its tasks, and its pick).
"""

import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WORKTREE = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(WORKTREE, "rust", "fit", "tests", "fixtures", "best.json")
SEED = 20261221
TOP = 8
WINNER = "U-p4g2-1e4-all-r2"
SAMPLE_RUN = "auto | Truthear GATe - B&K 5128, 10 seatings | Diffuse field 5128 -1dB per octave (AutoEq).csv"


def study_folder():
    """The study's folder: in this project's folder, or the main folder a worktree is inside."""
    here = WORKTREE
    while True:
        folder = os.path.join(here, "reports", "fit-methods-2026-12-20")
        if os.path.isdir(folder):
            return folder
        parent = os.path.dirname(here)
        if parent == here:
            sys.exit("the study's folder reports\\fit-methods-2026-12-20 isn't here")
        here = parent


def choose(tasks, problems, seed=SEED):
    """The sample's jobs: 2 tasks without shelves, then one with the low shelf, the high one and both."""
    rng = random.Random(seed)
    shelves = lambda t: (tasks[t]["shelves"]["low"], tasks[t]["shelves"]["high"])
    plain = [t for t in range(len(tasks)) if shelves(t) == (False, False)]
    chosen = rng.sample(plain, 2)
    for want in ((True, False), (False, True), (True, True)):
        chosen.append(rng.choice([t for t in range(len(tasks)) if shelves(t) == want]))
    return [[rng.randrange(problems), t] for t in chosen]


def sample(result, jobs, top=TOP):
    cols = result["columns"]
    at = {c: i for i, c in enumerate(cols)}
    want = {tuple(j) for j in jobs}
    rows = [r for r in result["eqs"] if (r[at["problem"]], r[at["task"]]) in want and r[at["count"]] <= top]
    keep = ["problem", "task", "count", "rms", "ear", "cost_saved", "cost", "saved"]
    return keep, [[r[at[c]] for c in keep] for r in rows]


def self_test():
    tasks = [{"shelves": {"low": lo, "high": hi}} for lo, hi in [(False, False)] * 36 + [(True, False), (False, True), (True, True)]]
    jobs = choose(tasks, 8)
    assert len(jobs) == 5 and [j[1] for j in jobs][2:] == [36, 37, 38] and all(0 <= j[0] < 8 for j in jobs), jobs
    assert choose(tasks, 8) == jobs, "the choice repeats"
    result = {"columns": ["problem", "task", "count", "rms", "ear", "cost_saved", "cost", "saved", "fits"],
              "eqs": [[0, 1, n, 0.1 * n, 0.2, 3.0, 2.5, n, 9] for n in range(1, 17)] + [[1, 1, 1, 1.0, 1.0, 1.0, 1.0, 1, 1]]}
    keep, rows = sample(result, [[0, 1]], top=3)
    assert keep[-1] == "saved" and rows == [[0, 1, n, 0.1 * n, 0.2, 3.0, 2.5, n] for n in (1, 2, 3)], rows
    print("ok: the sample's choice and copy")


def main():
    if "--self-test" in sys.argv[1:]:
        self_test()
        return
    folder = study_folder()
    with open(os.path.join(folder, "round2", f"{WINNER}__bench.json"), encoding="utf-8") as f:
        result = json.load(f)
    with open(os.path.join(WORKTREE, "rust", "fit", "tests", "fixtures", "fit.json"), encoding="utf-8") as f:
        bench = json.load(f)["bench"]
    assert result["problems"] == [p["name"] for p in bench["problems"]], "the harness's problems are fit.json's bench"
    jobs = choose(bench["tasks"], len(bench["problems"]))
    columns, rows = sample(result, jobs)
    assert len(rows) == len(jobs) * TOP, (len(rows), jobs)
    with open(os.path.join(folder, "round2", f"{WINNER}__app.json"), encoding="utf-8") as f:
        runs = json.load(f)["runs"]
    number = [r["run"] for r in runs].index(SAMPLE_RUN)
    out = {
        "made_by": "rust/tools/record_fit_best_fixtures.py",
        "source": f"reports/fit-methods-2026-12-20/round2/{WINNER}__bench.json",
        "options": result["options"],
        "seed": SEED,
        "top": TOP,
        "jobs": jobs,
        "columns": columns,
        "eqs": rows,
        "app": {"run": SAMPLE_RUN, "number": number, "pick": runs[number]["pick"]},
    }
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    print(f"{OUT}: {len(jobs)} jobs {jobs}, {len(rows)} EQs")


if __name__ == "__main__":
    main()
