"""Standalone synthetic SQLite folder benchmark. Run with Python 3.11+."""

import concurrent.futures
import csv
import math
import shutil
import sqlite3
import statistics
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
TMP = HERE.parent / "tmp"
RESULTS = HERE / "results"
REPS = 40
SCHEMA = """
CREATE TABLE folders(w INTEGER,id INTEGER,parent INTEGER,name TEXT,PRIMARY KEY(w,id));
CREATE INDEX children ON folders(w,parent,name,id);
CREATE TABLE allowed(w INTEGER,actor INTEGER,folder INTEGER,PRIMARY KEY(w,actor,folder)) WITHOUT ROWID;
CREATE TABLE favorites(actor INTEGER,kind TEXT,id INTEGER,PRIMARY KEY(actor,kind,id)) WITHOUT ROWID;
"""
TABLES = ("notes", "drawings")
for table in TABLES:
    SCHEMA += f"""
    CREATE TABLE {table}(id INTEGER PRIMARY KEY,w INTEGER,folder INTEGER,title TEXT,body TEXT,edited INTEGER,trash INTEGER);
    CREATE INDEX {table}_page ON {table}(w,folder,edited DESC,id DESC) WHERE trash IS NULL;
    """
CHILDREN = """
SELECT f.id,f.name,EXISTS(SELECT 1 FROM folders c JOIN allowed a
 ON a.w=c.w AND a.folder=c.id AND a.actor=:actor
 WHERE c.w=f.w AND c.parent=f.id)
FROM folders f JOIN allowed g ON g.w=f.w AND g.folder=f.id AND g.actor=:actor
WHERE f.w=:w AND f.parent=:root
AND EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=:root)
ORDER BY f.name"""
TREE = """WITH RECURSIVE tree(id) AS (
 SELECT id FROM folders WHERE w=:w AND id=:root
 UNION ALL SELECT f.id FROM tree t CROSS JOIN folders f ON f.w=:w AND f.parent=t.id
), permitted(id) AS MATERIALIZED (
 SELECT id FROM tree WHERE EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=id)
 AND EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=:root)
), """


def page(recursive, cursor=False, upwards=False):
    condition = (
        "folder IN (SELECT id FROM permitted)"
        if recursive
        else "folder=:root AND EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=:root)"
    )
    if upwards:
        condition = """EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder=:root)
    AND EXISTS(SELECT 1 FROM allowed WHERE w=:w AND actor=:actor AND folder={table}.folder)
    AND EXISTS(WITH RECURSIVE lineage(id) AS (
        SELECT {table}.folder UNION ALL SELECT f.parent FROM lineage l
        JOIN folders f ON f.w=:w AND f.id=l.id WHERE f.parent IS NOT NULL)
        SELECT 1 FROM lineage WHERE id=:root)"""
    index = "recent" if upwards else "page"
    seek = (
        """AND (edited,id)<=(:time,:id)
            AND ((edited,id)<(:time,:id) OR :kind<'{kind}')"""
        if cursor
        else ""
    )
    arms = [
        f"""SELECT '{table}' kind,id,edited,folder FROM {table} INDEXED BY {table}_{index}
               WHERE w=:w AND trash IS NULL AND {condition.format(table=table)} {seek.format(kind=table)}"""
        for table in TABLES
    ]
    return (
        (TREE if recursive else "WITH ")
        + "page AS MATERIALIZED ("
        + " UNION ALL ".join(arms)
        + """
       ORDER BY edited DESC,id DESC,kind LIMIT 51 OFFSET :skip)
    SELECT p.kind,p.id,p.edited,p.folder,coalesce(n.title,d.title),coalesce(substr(n.body,1,200),''),
      EXISTS(SELECT 1 FROM favorites WHERE actor=:actor AND kind=p.kind AND id=p.id)
    FROM page p LEFT JOIN notes n ON p.kind='notes' AND n.w=:w AND n.id=p.id
    LEFT JOIN drawings d ON p.kind='drawings' AND d.w=:w AND d.id=p.id
    ORDER BY p.edited DESC,p.id DESC,p.kind"""
    )


DIRECT, SUBTREE = page(False), page(True)

CURSOR = page(True, True)


def params(root, actor=1, skip=0):
    return {"root": root, "w": 1, "actor": actor, "skip": skip}


def check(db):
    # A, B, D, C, unrelated, same ID in a second workspace, trash, equal IDs/kinds.
    db.executescript("""
    INSERT INTO folders VALUES(1,1,NULL,'A'),(1,2,1,'B'),(1,3,2,'D'),(1,4,1,'C'),(1,5,NULL,'AA'),(2,1,NULL,'A');
    INSERT INTO allowed VALUES(1,1,1),(1,1,2),(1,1,3),(1,1,4),(1,1,5),(1,2,1),(1,2,3);
    INSERT INTO notes VALUES(1,1,1,'a','a',1,NULL),(2,1,2,'b','b',2,NULL),(3,1,3,'d','d',3,NULL),
    (4,1,4,'c','c',4,NULL),(5,1,5,'other','',5,NULL),(6,2,1,'foreign','',6,NULL),(7,1,1,'trash','',7,1);
    INSERT INTO drawings VALUES(3,1,3,'canvas','{}',3,NULL);
    """)
    assert [r[4] for r in db.execute(SUBTREE, params(1))] == [
        "c",
        "canvas",
        "d",
        "b",
        "a",
    ]
    assert [
        r[4] for r in db.execute(CURSOR, dict(params(1), time=3, id=3, kind="drawings"))
    ] == ["d", "b", "a"]
    assert [r[4] for r in db.execute(SUBTREE, params(1, 2))] == ["canvas", "d", "a"]
    assert not db.execute(SUBTREE, params(2, 2)).fetchall()
    assert db.execute(CHILDREN, params(1)).fetchall() == [(2, "B", 1), (4, "C", 0)]
    assert not db.execute(CHILDREN, params(2, 2)).fetchall()
    assert db.execute(CHILDREN, params(2)).fetchall() == [(3, "D", 0)]
    assert (
        db.execute(DIRECT, params(3)).fetchall()
        == db.execute(SUBTREE, params(3)).fetchall()
    )


def open_db(path):
    db = sqlite3.connect(path)
    db.executescript(
        "PRAGMA cache_size=-32768; PRAGMA temp_store=MEMORY; PRAGMA journal_mode=DELETE;"
    )
    return db


def sample(db, sql, p, n):
    times = []
    for i in range(n + 3):
        start = time.perf_counter_ns()
        rows = db.execute(sql, p).fetchall()
        elapsed = (time.perf_counter_ns() - start) / 1e6
        if i >= 3:
            times.append(elapsed)
    return rows, times


def record(writer, size, label, times):
    writer.writerow(
        [
            size,
            label,
            len(times),
            round(statistics.median(times), 4),
            round(sorted(times)[math.ceil(0.95 * len(times)) - 1], 4),
            round(max(times), 4),
        ]
    )


def run(path):
    db = open_db(path)
    db.executescript(SCHEMA)
    db.executemany(
        "INSERT INTO folders VALUES(1,?,?,?)",
        ((i, (i - 1) // 10 if i else None, f"Folder {i:04}") for i in range(1111)),
    )
    db.executescript("""INSERT INTO allowed SELECT 1,1,id FROM folders;
    INSERT INTO allowed SELECT 1,2,id FROM folders WHERE id%10=0;""")
    cases = {
        "expand_root": (CHILDREN, params(0)),
        "expand_child": (CHILDREN, params(1)),
        "direct": (DIRECT, params(0)),
        "leaf": (SUBTREE, params(111)),
        "branch": (SUBTREE, params(1)),
        "root": (SUBTREE, params(0)),
        "sparse": (SUBTREE, params(0, 2)),
        "page_101": (SUBTREE, params(0, 1, 5000)),
    }
    with (RESULTS / "folders.csv").open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["docs", "case", "samples", "median_ms", "p95_ms", "max_ms"])
        for size in range(100000, 1000001, 100000):
            if shutil.disk_usage(TMP).free < 400 * 1024**2:
                raise RuntimeError("low disk")
            for table, count in zip(TABLES, [90000, 10000]):
                start = (size // 100000 - 1) * count
                body = (
                    "An offline edit should remain visible while the network reconnects. "
                    * 4
                    if table == "notes"
                    else '{"elements":[]}'
                )
                db.execute(
                    f"""WITH RECURSIVE seq(i) AS (SELECT ? UNION ALL SELECT i+1 FROM seq WHERE i<?)
                INSERT INTO {table} SELECT i,1,(i*73)%1111,'Document '||i,?,(i*31337)%1000003,NULL FROM seq""",
                    (start + 1, start + count, body),
                )
                db.execute(
                    f"INSERT INTO favorites SELECT 1,?,id FROM {table} WHERE id>? AND id%17=0",
                    (table, start),
                )
            db.commit()
            db.execute("ANALYZE")
            db.commit()
            for label, (sql, p) in cases.items():
                rows, times = sample(db, sql, p, REPS)
                assert len(rows) == (10 if sql == CHILDREN else 51)
                if label == "root":
                    expected = db.execute("""SELECT 'notes' kind,id,edited FROM notes UNION ALL
                        SELECT 'drawings',id,edited FROM drawings ORDER BY edited DESC,id DESC,kind LIMIT 51""").fetchall()
                    assert [r[:3] for r in rows] == expected
                record(writer, size, label, times)
            previous = db.execute(SUBTREE, params(0, 1, 4999)).fetchone()
            cursor = dict(params(0), time=previous[2], id=previous[1], kind=previous[0])
            next_rows, times = sample(db, CURSOR, cursor, REPS)
            assert next_rows == db.execute(SUBTREE, params(0, 1, 5000)).fetchall()
            record(writer, size, "cursor_101", times)
            times = []
            db.execute("BEGIN")
            for i in range(1, 201):
                start = time.perf_counter_ns()
                db.execute(
                    "UPDATE notes SET folder=?,edited=edited+1 WHERE id=? AND w=1",
                    ((i * 73 + 1) % 1111, i),
                )
                times.append((time.perf_counter_ns() - start) / 1e6)
            db.rollback()
            record(writer, size, "move_in_tx", times)
            out.flush()
            print(size, path.stat().st_size, flush=True)
        (RESULTS / "plan.txt").write_text(
            "SQLite "
            + sqlite3.sqlite_version
            + "\n"
            + "\n".join(
                row[-1]
                for row in db.execute("EXPLAIN QUERY PLAN " + SUBTREE, params(0))
            )
            + "\n"
        )

        def worker(_):
            conn = open_db(path)
            try:
                return sample(conn, SUBTREE, params(0), 50)[1]
            finally:
                conn.close()

        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            record(
                writer,
                size,
                "four_readers",
                [ms for run in pool.map(worker, range(4)) for ms in run],
            )
    db.close()


if __name__ == "__main__":
    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    test = sqlite3.connect(":memory:")
    test.executescript(SCHEMA)
    check(test)
    test.close()
    with tempfile.TemporaryDirectory(dir=TMP) as d:
        run(Path(d) / "folders.db")
