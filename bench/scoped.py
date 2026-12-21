"""Integration benchmark for scoped trigram lookups on disposable SQLite files."""

import concurrent.futures
import csv
import os
import shutil
import sqlite3
import tempfile
import threading
import time
from pathlib import Path

from depth import parent
from folders import RESULTS, TMP, TREE, record
from scoped_build import SCHEMA, build, connect
from search import HIT, MISSING, SCENE
from trigram import expression

# A capped posting list avoids ordering millions of FTS hits by the edit timestamp.
# Above the cap, fall back to checking ordered documents until 51 exact matches.
PROBE = (
    """hits AS MATERIALIZED (SELECT rowid FROM terms WHERE terms MATCH :q LIMIT 4097)"""
)
UP = """EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=:root)
AND EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=d.folder)
AND EXISTS(WITH RECURSIVE lineage(id) AS (
   SELECT d.folder UNION ALL SELECT f.parent FROM lineage l
   JOIN folders f ON f.w=:w AND f.id=l.id WHERE f.parent IS NOT NULL)
   SELECT 1 FROM lineage WHERE id=:root)"""
FIELDS = "d.id,d.kind,d.title,d.edited,d.folder,(SELECT body FROM bodies b WHERE b.id=d.body_id AND d.kind='note')"

BASE = "d.w=:w AND d.trash IS NULL"
ORDER = " ORDER BY edited DESC,id DESC"


def query(indexed, local):
    prefix = TREE if local else "WITH "
    condition = "d.folder IN (SELECT id FROM permitted)" if local else UP
    # A NULL workspace key skips the recent index entirely for a short hit list.
    bound = (
        "d.w=(CASE WHEN (SELECT count(*) FROM hits)>4096 THEN :w END) AND d.trash IS NULL"
        if indexed
        else BASE
    )
    where = bound + " AND " + condition
    recent = f"SELECT {FIELDS} FROM docs d INDEXED BY {'local' if local else 'recent'} WHERE {where}"
    if indexed:
        prefix += PROBE + " "
        recent = f"""SELECT {FIELDS} FROM hits h CROSS JOIN docs d ON d.id=h.rowid
        WHERE (SELECT count(*) FROM hits)<=4096 AND {BASE} AND {UP}
        UNION ALL {recent}"""
    else:
        prefix = TREE.rstrip(", ") + " " if local else ""
    return prefix + recent + ORDER


def search(db, term, root=0, actor=1, indexed=True):
    term = term.lower()
    use = indexed and len(term) >= 3
    sql = query(use, root != 0)
    args = {"q": expression(term) if use else "", "root": root, "w": 1, "actor": actor}
    rows = db.execute(sql, args)
    page = []
    for doc, kind, title, edited, folder, body in rows:
        pos = body.lower().find(term) if body else -1
        if pos >= 0 or term in title.lower():
            page.append(
                (
                    doc,
                    kind,
                    title,
                    edited,
                    folder,
                    (body or "")[max(0, pos - 24) : max(0, pos - 24) + 200],
                )
            )
            if len(page) == 51:
                break
    return page


CASES = [
    ("absent", MISSING, 0, 1),
    ("drawing_scene", SCENE, 0, 1),
    ("note_title", "Fieldbook", 0, 1),
    ("drawing_title", "Blueprint", 0, 1),
    ("shared_title", "atlas", 0, 1),
    ("note_body", HIT, 0, 1),
    ("substring", "enith lan", 0, 1),
    ("rare_title", "Fieldbook 54321", 0, 1),
    ("rare_body", "## Review 999", 0, 1),
    ("short_hit", "ry", 0, 1),
    ("branch_body", HIT, 11, 1),
    ("leaf_title", "fieldbook", 1112, 1),
    ("sparse_body", HIT, 0, 2),
    ("sparse_rare", "## Review 999", 0, 2),
    ("denied", "Fieldbook", 11, 2),
    ("literal", "[x]", 0, 1),
    ("repeated", "aaaaaa", 0, 1),
]


def reference(db):
    # Independent ordered pass over synthetic metadata with cached per-template
    # substring truth. Folder ancestry is calculated in Python, not the query.
    bank = {i: b.lower() for i, b in db.execute("SELECT id,body FROM bodies")}
    matches = {
        term: {i for i, b in bank.items() if term.lower() in b}
        for _, term, _, _ in CASES
    }
    expected = {name: [] for name, *_ in CASES}
    members = {0: set(range(100000)), 11: set(), 1112: {1112}}
    for folder in range(100000):
        node = folder
        while node is not None:
            if node == 11:
                members[11].add(folder)
            node = parent(node, 100000)
    pending = [
        (name, term.lower(), members[root], actor, matches[term])
        for name, term, root, actor in CASES
        if actor == 1 or root % 97 == 0
    ]
    for doc, title, body, folder in db.execute(
        "SELECT id,title,body_id,folder FROM docs WHERE w=1 AND trash IS NULL ORDER BY edited DESC,id DESC"
    ):
        title = title.lower()
        for case in pending[:]:
            name, term, allowed, actor, matching = case
            if (
                (body in matching or term in title)
                and folder in allowed
                and (actor == 1 or folder % 97 == 0)
            ):
                expected[name].append(doc)
                if len(expected[name]) == 51:
                    pending.remove(case)
    assert not expected["absent"] and not expected["drawing_scene"]
    assert 54322 in expected["rare_title"]
    return expected


def writes(db, writer, size):
    # Explicit contentless delete needs the exact old input.
    def patch(doc, suffix):
        title, body = db.execute(
            "SELECT title,body FROM docs d JOIN bodies b ON b.id=d.body_id WHERE d.id=?",
            (doc,),
        ).fetchone()
        old = (title + "\n" + body).lower()
        new = title + suffix if suffix else title.removesuffix(" glacierxyz")
        db.execute(
            "INSERT INTO terms(terms,rowid,text) VALUES('delete',?,?)", (doc, old)
        )
        db.execute("UPDATE docs SET title=? WHERE id=?", (new, doc))
        db.execute(
            "INSERT INTO terms(rowid,text) VALUES(?,?)",
            (doc, (new + "\n" + body).lower()),
        )

    for label in ("move", "edit"):
        samples = []
        for i in range(20):
            doc = 91 + i * 100
            before = time.perf_counter_ns()
            with db:
                if label == "edit":
                    patch(doc, " glacierxyz")
                else:
                    db.execute(
                        "UPDATE docs SET folder=(folder+1)%100000 WHERE id=?", (doc,)
                    )
            samples.append((time.perf_counter_ns() - before) / 1e6)
        record(writer, size, label + "_commit", samples)
        if label == "edit":

            def edited_ids():
                return {
                    r[0]
                    for r in db.execute(
                        "SELECT rowid FROM terms WHERE terms MATCH ?",
                        (expression("glacierxyz"),),
                    )
                }

            assert edited_ids() == {91 + i * 100 for i in range(20)}
            assert len(search(db, "glacierxyz")) == 20
            with db:
                for i in range(20):
                    patch(91 + i * 100, "")
            assert not edited_ids()
            assert not search(db, "glacierxyz")
        else:
            with db:
                for i in range(20):
                    db.execute(
                        "UPDATE docs SET folder=(folder+99999)%100000 WHERE id=?",
                        (91 + i * 100,),
                    )


def measure(path, size):
    db = connect(path)
    assert db.execute("SELECT count(*) FROM docs").fetchone() == (size,)
    meta = list(db.execute("SELECT name,sum(pgsize) FROM dbstat GROUP BY name"))
    with (RESULTS / f"scoped-{size}-sizes.csv").open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["object", "bytes"])
        writer.writerows(meta)
    print("checking", size, flush=True)
    expected = reference(db)
    args = {"q": expression(HIT), "root": 0, "w": 1, "actor": 1}
    (RESULTS / f"scoped-{size}-plan.txt").write_text(
        "\n".join(
            r[-1] for r in db.execute("EXPLAIN QUERY PLAN " + query(True, False), args)
        )
        + "\n"
    )
    with (RESULTS / f"scoped-{size}.csv").open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(["docs", "case", "samples", "median_ms", "p95_ms", "max_ms"])

        def timed(conn, case, count, indexed=True):
            name, term, root, actor = case
            times = []
            for _ in range(count):
                before = time.perf_counter_ns()
                rows = search(conn, term, root, actor, indexed=indexed)
                times.append((time.perf_counter_ns() - before) / 1e6)
                assert [r[0] for r in rows] == expected[name], (
                    name,
                    rows[:1],
                    expected[name][:1],
                )
            return times

        with (RESULTS / f"scoped-{size}-hits.csv").open("w") as counts:
            cw = csv.writer(counts, lineterminator="\n")
            cw.writerow(["case", "postings_capped_4097", "page_rows"])
            for case in CASES:
                name, term, _root, _actor = case
                candidates = (
                    len(
                        db.execute(
                            "SELECT rowid FROM terms WHERE terms MATCH ? LIMIT 4097",
                            (expression(term.lower()),),
                        ).fetchall()
                    )
                    if len(term) >= 3
                    else None
                )
                cw.writerow([name, candidates, len(expected[name])])
                timed(db, case, 1)
                times = timed(db, case, 20)
                print(
                    size,
                    name,
                    candidates,
                    len(expected[name]),
                    round(max(times), 2),
                    flush=True,
                )
                record(writer, size, name, times)
                f.flush()
        for case in [CASES[0], CASES[5], CASES[8]]:
            fresh = []
            for _ in range(5):
                new = connect(path)
                fresh += timed(new, case, 1)
                new.close()
            record(writer, size, "fresh_" + case[0], fresh)
        if hasattr(os, "posix_fadvise") and hasattr(os, "POSIX_FADV_DONTNEED"):
            # Only advise on this disposable file. Never flush the system cache.
            db.close()
            for case in [CASES[0], CASES[5], CASES[8]]:
                times = []
                for _ in range(3):
                    with path.open("rb") as handle:
                        os.posix_fadvise(handle.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
                    new = connect(path)
                    times += timed(new, case, 1)
                    new.close()
                record(writer, size, "evict_hint_" + case[0], times)
            db = connect(path)
        barrier = threading.Barrier(4)

        def worker(n):
            conn = connect(path)
            try:
                barrier.wait(timeout=10)
                return [
                    timed(conn, CASES[(0, 5, 8, 12)[(i + n) % 4]], 1)[0]
                    for i in range(20)
                ]
            finally:
                conn.close()

        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            record(
                writer,
                size,
                "four_readers",
                [ms for run in pool.map(worker, range(4)) for ms in run],
            )
        for case in [CASES[0], CASES[5], CASES[7]]:
            times = timed(db, case, 3 if case[0] == "note_body" else 1, False)
            record(writer, size, "scan_" + case[0], times)
            print("scan", case[0], times, flush=True)
        for label, needle in [("short_miss", "qq"), ("common_grams_miss", "ing ing")]:
            assert not db.execute(
                "SELECT 1 FROM bodies WHERE instr(lower(body),?) LIMIT 1", (needle,)
            ).fetchone()
            if len(needle) >= 3:
                assert (
                    db.execute(
                        "SELECT count(*) FROM terms WHERE terms MATCH ?",
                        (expression(needle),),
                    ).fetchone()[0]
                    > 4096
                )
            start = time.perf_counter()
            results = search(db, needle)
            assert not results
            elapsed = (time.perf_counter() - start) * 1000
            record(writer, size, label, [elapsed])
            print(label, elapsed, flush=True)

        writes(db, writer, size)
    db.close()


def check():
    db = sqlite3.connect(":memory:")
    db.executescript(SCHEMA)
    db.executescript("""
    INSERT INTO folders VALUES(1,0,NULL),(1,1,0),(1,2,1),(1,3,0),(2,0,NULL);
    INSERT INTO allowed VALUES(1,1,0),(1,1,1),(1,1,2),(1,1,3),(1,2,0),(1,2,2);
    INSERT INTO bodies VALUES(1,'abcdef'),(2,'abc bcd cde def'),(3,'canvasword');
    INSERT INTO docs VALUES
    (1,1,0,'note','root',1,5,NULL),
    (2,1,1,'note','partial',2,9,NULL),
    (3,1,2,'drawing','Abcdef',3,5,NULL),
    (4,1,3,'note','sibling',1,1,NULL),
    (5,2,0,'note','outside',1,7,NULL),
    (6,1,1,'note','trash',1,7,1),
    (7,1,1,'note','quoted "sum" Iİ',2,8,NULL);
    """)
    for doc, title, body in db.execute(
        "SELECT d.id,d.title,CASE WHEN d.kind='note' THEN b.body ELSE '' END FROM docs d JOIN bodies b ON d.body_id=b.id"
    ):
        db.execute(
            "INSERT INTO terms(rowid,text) VALUES(?,?)",
            (doc, (title + "\n" + body).lower()),
        )
    for indexed in (False, True):
        for needle, root, actor, ids in [
            ("abcdef", 0, 1, [3, 1, 4]),
            ("abcdef", 1, 1, [3]),
            ("abcdef", 1, 2, []),
            ("abcdef", 0, 2, [3, 1]),
            ("canvasword", 0, 1, []),
            ('"sum"', 0, 1, [7]),
            (" Iİ", 0, 1, [7]),
            ("bc", 1, 1, [2, 7, 3]),
        ]:
            assert [r[0] for r in search(db, needle, root, actor, indexed)] == ids, (
                needle,
                root,
                actor,
            )
    db.close()


if __name__ == "__main__":
    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    check()
    with tempfile.TemporaryDirectory(dir=TMP) as directory:
        path = Path(directory) / "benchmark.db"
        build(path, 0, 100000)
        with tempfile.TemporaryDirectory(dir=TMP) as snapshot:
            small = Path(snapshot) / "100k.db"
            shutil.copyfile(path, small)
            measure(small, 100000)
        build(path, 100000, 1000000)
        measure(path, 1000000)
