"""Measure a contentless SQLite FTS5 candidate index on 100k synthetic documents."""

import csv
import shutil
import sqlite3
import tempfile
import time
from pathlib import Path

from folders import record
from search import HERE, HIT, MISSING, RESULTS, SCENE, TMP


def expression(term):
    # detail=none permits single trigrams. Quote the terms and bind the expression.
    grams = sorted({term[i : i + 3] for i in range(len(term) - 2)})
    return " AND ".join('"' + g.replace('"', '""') + '"' for g in grams)


def lookup(db, term, indexed):
    term = term.lower()
    query = "SELECT id,title,body_id FROM docs ORDER BY id DESC"
    args = ()
    if indexed and len(term) >= 3:
        query = """SELECT d.id,d.title,d.body_id FROM terms CROSS JOIN docs d ON d.id=terms.rowid
          WHERE terms MATCH ? ORDER BY terms.rowid DESC"""
        args = (expression(term),)
    rows = []
    for doc, title, index in db.execute(query, args):
        if term in title.lower() or (
            index is not None and term in bodies[index].lower()
        ):
            rows.append(doc)
            if len(rows) == 51:
                break
    return rows


bodies = [p.read_text() for p in sorted((HERE / "samples").glob("*.md"))]


def run(path):
    db = sqlite3.connect(path)
    db.executescript("""PRAGMA temp_store=MEMORY;
    CREATE TABLE docs(id INTEGER PRIMARY KEY,title TEXT,body_id INTEGER);
    CREATE VIRTUAL TABLE terms USING fts5(text,content='',detail=none,columnsize=0,tokenize='trigram case_sensitive 1');
    """)

    def docs():
        for i in range(100000):
            is_note = i % 100 >= 10
            yield (
                i + 1,
                ("Atlas " if i % 10 == 0 else "")
                + ("Fieldbook " if is_note else "Blueprint ")
                + str(i),
                ((i // 100) * 90 + (i % 100) - 10) % 10 if is_note else None,
            )

    db.executemany("INSERT INTO docs VALUES(?,?,?)", docs())
    db.commit()
    base = path.stat().st_size
    start = time.perf_counter()
    for i, title, b in docs():
        text = title + "\n" + (bodies[b] if b is not None else "")
        db.execute("INSERT INTO terms(rowid,text) VALUES(?,?)", (i, text.lower()))
        if i % 5000 == 0:
            db.commit()
            print(i, path.stat().st_size, flush=True)
            if shutil.disk_usage(TMP).free < 400 * 1024**2:
                raise RuntimeError("low disk")
    elapsed = time.perf_counter() - start
    (RESULTS / "fts-size.txt").write_text(
        f"SQLite {sqlite3.sqlite_version}, 100000 docs, {base} bytes before loading FTS, {path.stat().st_size} bytes after, {elapsed:.3f} seconds to index.\n"
    )
    with (RESULTS / "fts.csv").open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow(["docs", "case", "samples", "median_ms", "p95_ms", "max_ms"])
        for label, needle in [
            ("absent", MISSING),
            ("note_title", "fieldbook"),
            ("drawing_title", "blueprint"),
            ("shared_title", "atlas"),
            ("note_body", HIT),
            ("drawing_scene", SCENE),
            ("punctuation", "[x]"),
            ("substring", "enith lan"),
            ("short", "ry"),
        ]:
            expected = lookup(db, needle, False)
            assert len(expected) == (0 if label in ("absent", "drawing_scene") else 51)
            for mode, reps in [("scan", 3), ("fts", 20)]:
                times = []
                for _ in range(reps):
                    t = time.perf_counter_ns()
                    matches = lookup(db, needle, mode == "fts")
                    times.append((time.perf_counter_ns() - t) / 1e6)
                    assert matches == expected
                record(writer, 100000, mode + "_" + label, times)
    db.close()


if __name__ == "__main__":
    TMP.mkdir(exist_ok=True)
    RESULTS.mkdir(exist_ok=True)
    if shutil.disk_usage(TMP).free < 700 * 1024**2:
        raise RuntimeError("low disk")
    with tempfile.TemporaryDirectory(dir=TMP) as d:
        run(Path(d) / "fts.db")
