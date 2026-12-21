"""Build the disposable scoped search fixture. No MimePad imports or settings."""

import csv
import random
import shutil
import sqlite3
import time

from depth import parent
from folders import RESULTS, TMP
from trigram import bodies

SCHEMA = """
CREATE TABLE folders(w INTEGER,id INTEGER,parent INTEGER,PRIMARY KEY(w,id)) WITHOUT ROWID;
CREATE INDEX children ON folders(w,parent,id);
CREATE TABLE allowed(w INTEGER,actor INTEGER,folder INTEGER,PRIMARY KEY(w,actor,folder)) WITHOUT ROWID;
CREATE TABLE docs(id INTEGER PRIMARY KEY,w INTEGER,folder INTEGER,kind TEXT,title TEXT,body_id INTEGER,edited INTEGER,trash INTEGER);
CREATE INDEX recent ON docs(w,edited DESC,id DESC,folder) WHERE trash IS NULL;
CREATE INDEX local ON docs(w,folder,edited DESC,id DESC) WHERE trash IS NULL;
CREATE TABLE bodies(id INTEGER PRIMARY KEY,body TEXT);
CREATE VIRTUAL TABLE terms USING fts5(text,content='',detail=none,columnsize=0,tokenize='trigram case_sensitive 1');
"""


def connect(path):
    db = sqlite3.connect(path)
    db.executescript(
        "PRAGMA cache_size=-32768;PRAGMA temp_store=MEMORY;PRAGMA synchronous=FULL;"
    )
    return db


def variants():
    rng = random.Random(44)
    words = [word for b in bodies for word in b.split()[:60] if word.isalpha()]
    for i in range(1000):
        paragraph = " ".join(rng.choices(words, k=18))
        yield i, bodies[i % 10] + f"\n\n## Review {i}\n\n" + paragraph + "\n"


def init(db):
    db.executescript(SCHEMA)
    db.executemany(
        "INSERT INTO folders VALUES(1,?,?)",
        ((i, parent(i, 100000)) for i in range(100000)),
    )
    db.execute("INSERT INTO allowed SELECT 1,1,id FROM folders")
    db.execute("INSERT INTO allowed SELECT 1,2,id FROM folders WHERE id%97=0")
    db.executemany("INSERT INTO bodies VALUES(?,?)", variants())
    db.commit()


def document(i):
    note = i % 100 >= 10
    kind = "note" if note else "drawing"
    title = (
        ("Atlas " if i % 10 == 0 else "")
        + ("Fieldbook " if note else "Blueprint ")
        + str(i)
    )
    body = ((i // 100) * 90 + (i % 100) - 10) % 1000 if note else None
    return (i + 1, 1, (i * 73) % 100000, kind, title, body, (i * 31337) % 1000003, None)


def grow(db, path, start, stop, writer):
    bank = dict(db.execute("SELECT id,body FROM bodies"))
    load = build = 0
    for i in range(start, stop, 5000):
        if shutil.disk_usage(TMP).free < 300 * 1024**2:
            raise RuntimeError("low disk")
        batch = [document(j) for j in range(i, i + 5000)]
        t = time.perf_counter()
        db.executemany("INSERT INTO docs VALUES(?,?,?,?,?,?,?,?)", batch)
        db.commit()
        load += time.perf_counter() - t
        t = time.perf_counter()
        db.executemany(
            "INSERT INTO terms(rowid,text) VALUES(?,?)",
            ((row[0], (row[4] + "\n" + bank.get(row[5], "")).lower()) for row in batch),
        )
        db.commit()
        build += time.perf_counter() - t
        if (i + 5000) % 100000 == 0:
            print(
                i + 5000,
                path.stat().st_size,
                round(load, 2),
                round(build, 2),
                flush=True,
            )
            writer.writerow(
                [i + 5000, path.stat().st_size, round(load, 3), round(build, 3)]
            )
            load = build = 0
    db.execute("ANALYZE")
    db.commit()


def build(path, start, stop):
    db = connect(path)
    if start == 0:
        init(db)
    assert db.execute("SELECT count(*) FROM docs").fetchone() == (start,)
    with (RESULTS / "scoped-build.csv").open("a" if start else "w") as f:
        writer = csv.writer(f, lineterminator="\n")
        if not start:
            writer.writerow(["docs", "database_bytes", "batch_load_s", "batch_fts_s"])
        grow(db, path, start, stop, writer)
    db.close()
