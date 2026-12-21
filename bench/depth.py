"""One million documents, four levels below the root. Compare narrow and broad scopes."""

import csv
import shutil
import tempfile
import time
from pathlib import Path

from folders import (
    CHILDREN,
    RESULTS,
    SCHEMA,
    SUBTREE,
    TABLES,
    TMP,
    open_db,
    page,
    params,
    record,
    sample,
)


def parent(i, total):
    if i == 0:
        return None
    if i < 1111:
        return (i - 1) // 10
    return 111 + ((i - 1111) * 1000) // (total - 1111)


def seed(db, total):
    db.executescript(SCHEMA)
    db.executemany(
        "INSERT INTO folders VALUES(1,?,?,?)",
        ((i, parent(i, total), f"Folder {i:06}") for i in range(total)),
    )
    db.execute("INSERT INTO allowed SELECT 1,1,id FROM folders")
    for table, count in zip(TABLES, [900000, 100000]):
        body = (
            "An offline edit should remain visible while the network reconnects. " * 4
            if table == "notes"
            else '{"elements":[]}'
        )
        db.execute(
            f"""WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<?)
          INSERT INTO {table} SELECT i,1,(i*73)%?,'Document '||i,?,(i*31337)%1000003,NULL FROM seq""",
            (count, total, body),
        )
        db.execute(
            f"INSERT INTO favorites SELECT 1,?,id FROM {table} WHERE id%17=0", (table,)
        )
    db.commit()
    db.execute("ANALYZE")
    db.commit()


def add_recent_indexes(db):
    for table in TABLES:
        db.execute(
            f"""CREATE INDEX {table}_recent ON {table}(w,edited DESC,id DESC,folder) WHERE trash IS NULL"""
        )
    db.execute("ANALYZE")
    db.commit()


def run(path, total, writer):
    db = open_db(path)
    seed(db, total)
    expected = {}
    for depth, root in enumerate([0, 1, 11, 111, 1111]):
        children, times = sample(db, CHILDREN, params(root), 40)
        assert [r[0] for r in children] == [
            i for i in range(total) if parent(i, total) == root
        ]
        assert all(r[2] == (depth < 3) for r in children)
        record(writer, total, f"expand_{depth}", times)
        rows, times = sample(db, SUBTREE, params(root), 20)
        expected[root] = rows
        assert len(rows) == (10 if depth == 4 and total == 100000 else 51)
        for row in rows:
            i = row[3]
            while i != root:
                assert i is not None
                i = parent(i, total)
        record(writer, total, f"down_{depth}", times)
        print(
            total, depth, len(children), len(rows), sum(times) / len(times), flush=True
        )
    before = path.stat().st_size
    add_recent_indexes(db)
    print(
        "bytes before and after recent indexes", before, path.stat().st_size, flush=True
    )
    for depth, root in enumerate([0, 1, 11]):
        rows, times = sample(db, UP, params(root), 20)
        assert rows == expected[root]
        record(writer, total, f"up_{depth}", times)
    if total == 100000:
        walk(db)
        for name, sql in [("down", SUBTREE), ("up", UP)]:
            (RESULTS / f"{name}-plan.txt").write_text(
                "\n".join(
                    r[-1] for r in db.execute("EXPLAIN QUERY PLAN " + sql, params(0))
                )
                + "\n"
            )
    db.close()


# Reuse the identical page projection and tie order. Reverse the traversal only
# for large branches. Check exact grants on the requested root and candidate.
UP = page(False, upwards=True)
UP_NEXT = page(False, cursor=True, upwards=True)


def walk(db):
    seen = {"notes": bytearray(900001), "drawings": bytearray(100001)}
    p = params(0)
    previous = None
    start = time.perf_counter()
    for number in range(20000):
        rows = db.execute(UP_NEXT if number else UP, p).fetchall()
        assert len(rows) == (50 if number == 19999 else 51)
        for kind, doc, edited, *_ in rows[:50]:
            assert doc > 0 and not seen[kind][doc]
            seen[kind][doc] = 1
            key = (-edited, -doc, kind)
            assert previous is None or previous < key
            previous = key
        p.update(time=edited, id=doc, kind=kind)
    assert not db.execute(UP_NEXT, p).fetchall()
    assert sum(seen["notes"]) == 900000 and sum(seen["drawings"]) == 100000
    (RESULTS / "walk.txt").write_text(
        f"100000 folders, 20000 pages of 50, 900000 unique notes, 100000 unique drawings, strictly ordered, {time.perf_counter() - start:.3f} seconds including Python validation.\n"
    )


if __name__ == "__main__":
    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    with (RESULTS / "depth.csv").open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["folders", "case", "samples", "median_ms", "p95_ms", "max_ms"])
        for total in (11111, 100000):
            if shutil.disk_usage(TMP).free < 700 * 1024**2:
                raise RuntimeError("low disk")
            with tempfile.TemporaryDirectory(dir=TMP) as d:
                run(Path(d) / "depth.db", total, writer)
            out.flush()
