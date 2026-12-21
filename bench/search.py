"""Measure streaming literal body search with a bounded physical corpus."""

import csv
import shutil
import sqlite3
import tempfile
import time
from pathlib import Path

from depth import parent
from folders import HERE, RESULTS, TMP, TREE

COUNT = 1_000_000
POOL = 10_000
MISSING = "unlisted cinnamon semaphore"
SCENE = "sapphire anchor"
HIT = "zenith lantern"
QUERY = (
    TREE
    + """ hits AS (
 SELECT d.id,d.title,b.body FROM docs d
 LEFT JOIN bodies b ON d.kind='note' AND b.id=d.body_id
 WHERE d.w=:w AND d.folder IN (SELECT id FROM permitted)
 ORDER BY d.id DESC
) SELECT * FROM hits"""
)


def scan(db, term, limit):
    start = time.perf_counter_ns()
    rows = db.execute(QUERY, {"root": 0, "w": 1, "actor": 1})
    found = 0
    kinds = set()
    for i, (doc, title, body) in enumerate(rows, 1):
        if term in title.lower() or (body and term in body.lower()):
            found += 1
            kinds.add("drawing" if doc % 100 < 10 else "note")
        if i % 100000 == 0 or found == limit:
            yield i, found, (time.perf_counter_ns() - start) / 1e6, kinds
        if found == limit:
            break


def run(path, total, steps=False):
    prefix = "wide-" if total == 100000 else ""
    notes = [p.read_text() for p in sorted((HERE / "samples").glob("*.md"))]
    assert len(notes) == 10 and sum(HIT in text.lower() for text in notes) == 1
    assert all(MISSING not in text.lower() for text in notes)
    db = sqlite3.connect(path)
    db.executescript("""
    PRAGMA cache_size=-32768;
    CREATE TABLE folders(w,id,parent,PRIMARY KEY(w,id));
    CREATE INDEX children ON folders(w,parent,id);
    CREATE TABLE allowed(w,actor,folder,PRIMARY KEY(w,actor,folder));
    CREATE TABLE docs(id INTEGER PRIMARY KEY,w,folder,title,kind,body_id);
    CREATE TABLE bodies(id INTEGER PRIMARY KEY,body TEXT);
    """)
    db.executemany(
        "INSERT INTO folders VALUES(1,?,?)",
        ((i, parent(i, total)) for i in range(total)),
    )
    db.execute("INSERT INTO allowed SELECT 1,1,id FROM folders")
    db.executemany(
        "INSERT INTO bodies VALUES(?,?)", ((i, notes[i % 10]) for i in range(POOL))
    )
    db.execute("INSERT INTO bodies VALUES(-1,?)", (SCENE,))

    def grow(start, stop):
        # Ten drawings followed by ninety notes per hundred. IDs also give recency order.
        db.execute(
            """WITH RECURSIVE seq(i) AS (SELECT ? UNION ALL SELECT i+1 FROM seq WHERE i+1<?)
        INSERT INTO docs SELECT i,1,(i*73)%?,
        (CASE WHEN i%10=0 THEN 'Atlas ' ELSE '' END) ||
        (CASE WHEN i%100<10 THEN 'Blueprint ' ELSE 'Fieldbook ' END) ||i,
        CASE WHEN i%100<10 THEN 'drawing' ELSE 'note' END,
        CASE WHEN i%100>=10 THEN ((i/100)*90+(i%100)-10 )%? ELSE -1 END FROM seq""",
            (start, stop, total, POOL),
        )
        db.commit()

    if steps:
        with (RESULTS / "steps.csv").open("w") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(["docs", "case", "scanned", "matches", "ms"])
            for size in range(100000, COUNT + 1, 100000):
                grow(size - 100000, size)
                assert db.execute("SELECT count(*) FROM docs").fetchone() == (size,)
                for label, needle in [
                    ("absent", MISSING),
                    ("note_title", "fieldbook"),
                    ("drawing_title", "blueprint"),
                    ("note_body", HIT),
                    ("shared_title", "atlas"),
                ]:
                    scanned, hits, elapsed, kinds = list(scan(db, needle, 51))[-1]
                    if needle == MISSING:
                        assert scanned == size and hits == 0
                    else:
                        assert hits == 51
                    writer.writerow([size, label, scanned, hits, round(elapsed, 3)])
                out.flush()
                print(size, flush=True)
        compare_storage(db)
        db.close()
        return
    grow(0, COUNT)
    assert db.execute("SELECT count(*) FROM docs WHERE body_id>=0").fetchone() == (
        900000,
    )
    plan = [
        r[-1]
        for r in db.execute(
            "EXPLAIN QUERY PLAN " + QUERY, {"root": 0, "w": 1, "actor": 1}
        )
    ]
    (RESULTS / (prefix + "search-plan.txt")).write_text(
        "SQLite " + sqlite3.sqlite_version + "\n" + "\n".join(plan) + "\n"
    )
    print(path.stat().st_size, flush=True)
    with (RESULTS / (prefix + "search.csv")).open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["case", "run", "rows_read", "matches", "ms"])
        for run in range(1, 4):
            for i, hits, elapsed, kinds in scan(db, MISSING, 51):
                assert hits == 0
                writer.writerow(["absent", run, i, hits, round(elapsed, 3)])
                out.flush()
            assert i == COUNT
            print(run, elapsed, flush=True)
        for i, hits, elapsed, kinds in scan(db, SCENE, 51):
            assert not kinds and hits == 0
        assert i == COUNT
        writer.writerow(["drawing_scene", 1, i, hits, round(elapsed, 3)])
        for label, needle, expected in [
            ("note_body", HIT, {"note"}),
            ("note_title", "fieldbook", {"note"}),
            ("drawing_title", "blueprint", {"drawing"}),
            ("shared_title", "atlas", {"note", "drawing"}),
        ]:
            for run in range(1, 21):
                [(i, hits, elapsed, kinds)] = scan(db, needle, 51)
                assert hits == 51 and kinds == expected
                writer.writerow([label, run, i, hits, round(elapsed, 3)])
    db.close()


def compare_storage(db):
    # Both scans use the same descending ID slice, with no hierarchy work.
    pooled = """SELECT d.id,d.title,b.body FROM docs d
      LEFT JOIN bodies b ON d.kind='note' AND b.id=d.body_id WHERE d.id>=990000 ORDER BY d.id DESC"""
    db.execute(
        "CREATE TABLE inline_sample(id INTEGER PRIMARY KEY,title TEXT,body TEXT)"
    )
    db.execute("INSERT INTO inline_sample " + pooled)
    inline = "SELECT * FROM inline_sample ORDER BY id DESC"
    assert all(
        x == y for x, y in zip(db.execute(pooled), db.execute(inline), strict=True)
    )
    with (RESULTS / "inline.csv").open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["storage", "run", "rows_read", "ms"])
        for run in range(1, 6):
            for storage, sql in [("inline", inline), ("pool", pooled)]:
                start = time.perf_counter_ns()
                count = 0
                for _, title, body in db.execute(sql):
                    if MISSING in title.lower() or (body and MISSING in body.lower()):
                        raise AssertionError("unexpected match")
                    count += 1
                assert count == 10000
                writer.writerow(
                    [
                        storage,
                        run,
                        count,
                        round((time.perf_counter_ns() - start) / 1e6, 3),
                    ]
                )


if __name__ == "__main__":
    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    if shutil.disk_usage(TMP).free < 500 * 1024**2:
        raise RuntimeError("low disk")
    for total in (100000, 1111):
        with tempfile.TemporaryDirectory(dir=TMP) as d:
            run(Path(d) / "search.db", total)
    with tempfile.TemporaryDirectory(dir=TMP) as d:
        run(Path(d) / "steps.db", 100000, steps=True)
