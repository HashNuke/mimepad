"""Fetch the visible breadcrumb segments with one page of subtree results."""

import csv
import json
import shutil
import sqlite3
import tempfile
from pathlib import Path

from depth import UP, add_recent_indexes, parent, seed
from folders import (
    RESULTS,
    SCHEMA,
    SUBTREE,
    TMP,
    check,
    open_db,
    params,
    record,
    sample,
)


def with_paths(page):
    # Both source pages already check the selected root and every document folder.
    return f"""WITH RECURSIVE items(kind,id,edited,folder,title,snippet,starred)
    AS MATERIALIZED ({page}),
    trail(leaf,id,parent,name,depth) AS (
      SELECT f.id,f.id,f.parent,f.name,0 FROM (SELECT DISTINCT folder FROM items) x
      CROSS JOIN folders f ON f.w=:w AND f.id=x.folder
      UNION ALL
      SELECT t.leaf,f.id,f.parent,f.name,t.depth+1 FROM trail t
      CROSS JOIN folders f ON f.w=:w AND f.id=t.parent
      CROSS JOIN allowed a ON a.w=f.w AND a.actor=:actor AND a.folder=f.id
    ), paths AS (
      SELECT leaf,json_group_array(json_array(id,name)) AS segments
      FROM (SELECT * FROM trail ORDER BY leaf,depth DESC) GROUP BY leaf
    )
    SELECT i.*,p.segments FROM items i JOIN paths p ON p.leaf=i.folder
    ORDER BY i.edited DESC,i.id DESC,i.kind"""


def check_paths():
    db = sqlite3.connect(":memory:")
    db.executescript(SCHEMA)
    check(db)
    sql = with_paths(SUBTREE)
    seen = []
    db.set_trace_callback(seen.append)
    rows = db.execute(sql, params(1)).fetchall()
    assert len(seen) == 1
    assert json.loads(rows[1][-1]) == [[1, "A"], [2, "B"], [3, "D"]]
    assert rows[1][-1] == rows[2][-1]
    restricted = db.execute(sql, params(1, 2)).fetchall()
    assert json.loads(restricted[0][-1]) == [[3, "D"]]
    assert not db.execute(sql, params(2, 2)).fetchall()
    db.close()


if __name__ == "__main__":
    check_paths()

    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    if shutil.disk_usage(TMP).free < 700 * 1024**2:
        raise RuntimeError("low disk")
    with tempfile.TemporaryDirectory(dir=TMP) as directory:
        db = open_db(Path(directory) / "paths.db")
        seed(db, 100000)
        add_recent_indexes(db)
        with (RESULTS / "paths.csv").open("w") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(
                ["docs", "case", "samples", "median_ms", "p95_ms", "max_ms"]
            )
            for scope, root, sql in [
                ("root", 0, UP),
                ("branch", 11, SUBTREE),
                ("leaf", 1111, SUBTREE),
                ("root_down", 0, SUBTREE),
            ]:
                expected = db.execute(sql, params(root)).fetchall()
                if scope == "root":
                    (RESULTS / "paths-plan.txt").write_text(
                        "\n".join(
                            row[-1]
                            for row in db.execute(
                                "EXPLAIN QUERY PLAN " + with_paths(sql), params(root)
                            )
                        )
                        + "\n"
                    )
                rows, times = sample(db, with_paths(sql), params(root), 20)
                assert [row[:-1] for row in rows] == expected
                for row in rows:
                    node = row[3]
                    segments = []
                    while node is not None:
                        segments.append([node, f"Folder {node:06}"])
                        node = parent(node, 100000)
                    assert json.loads(row[-1]) == segments[::-1]
                record(writer, 1000000, scope, times)
        db.close()
