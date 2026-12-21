# Nested folder research

This isolated SQLite experiment measures the cost of listing documents, expanding one folder and searching titles and Markdown. It uses synthetic data. The commands never start MimePad, read its configuration or open an installed notebook. Run from the project root using Python 3.11+ with SQLite supporting FTS5 trigrams. Keep at least 1 GiB free. Each script creates disposable files in the ignored project `tmp/` directory and replaces its own CSV and plan files under `bench/results/`. Run sequentially with assertions enabled.

```sh
python3 -B bench/folders.py
python3 -B bench/depth.py
python3 -B bench/search.py
python3 -B bench/trigram.py
```

## How to read the results

The recorded run used Linux x86-64, Python 3.14.4 and SQLite 3.46.1. Timings use a monotonic clock and include Python row retrieval. No disk cache flushing, HTTP, Rust/Laravel processing, UI rendering or live authentication. Folder identities are compact synthetic integers. Grants model exact visibility in one workspace. Navigation hints only consider visible direct children. The fixture tests include a second workspace, denied root, separately granted descendant, trash and equal IDs across kinds.

### Browsing

- [folders.csv](results/folders.csv) grows separate notes and drawings tables in 100,000-document steps. One root, ten children per folder through three levels below it, 1,111 folders, 90% notes. A deterministic permutation distributes documents across folders. Direct means only the selected folder. Root includes the entire subtree. Sparse grants allow the root and every tenth folder. A direct page serves fewer eligible documents than a root page.
- A single statement selects 51 keys in edit order with ID descending and kind ascending as tie breakers. It fetches titles, up to 200 characters of Markdown, folder IDs and favorite flags for those keys. A page displays 50 and uses the extra row to decide whether there is another page. Listing uses compact bodies, no path formatting or scene rendering. Indexes contain keys and timestamps. No document is copied per ancestor.
- Read timings discard three warm-ups per case. CSV files report median, nearest-rank p95 and maximum in milliseconds. There are 40 samples per main read, 200 single-row moves in one rolled-back transaction excluding commit, and four concurrent readers at 1M with 50 timed requests each. Page 101 compares skipping 5,000 rows with seeking past the previous page's last key. The script verifies identical output.
- [depth.csv](results/depth.csv) holds document count at 1M. Both trees have four levels below the root. The first three have 10, 100 and 1,000 folders. The last has 10,000 or 98,889. Each expansion verifies immediate IDs and child hints. Each document query has 20 timed samples. Depth 0 means root. The 100k-folder leaf returns only ten documents.
- **Down** enumerates descendant folders and uses the per-folder indexes. **Up** scans a workspace recency index and checks the ancestors of each candidate until a page fills. They return identical rows at the three tested depths. [Walk](results/walk.txt) verifies all 20,000 pages using the upward approach and a cursor. The extra recency indexes grew the 100k-folder database from 321,748,992 to 342,380,544 bytes. A broad root benefits from recent matches. A selective folder or sparse permission set can force the upward query to check many candidates. Depth alone cannot predict selectivity.

### Search

[Steps](results/steps.csv) records a fresh request for each term after every 100,000 inserts with 100,000 folders. [Wide search](results/wide-search.csv) and [smaller tree](results/search.csv) use 1M documents with 100,000 and 1,111 folders respectively. Their absent-term rows are cumulative checkpoints within three full scans. Positive terms have 20 requests each, stopping at 51 hits. An additional full scan checks that a drawing scene term produces zero hits. The query streams documents by descending synthetic ID, which represents recency. Python checks literal lowercase substrings of every title and note bodies only. The query materializes permitted folders first. This tests matching costs, with no snippet rendering.

The [ten Markdown fixtures](notes/) total 116,934 bytes. Each is copied 1,000 times into a shared pool of 10,000 physical bodies. Each of the 900,000 notes references a body, so one full scan processes about 10.5 GB of logical Markdown. Available disk space precluded inline copies at full scale. Repeated text and cached pages can give optimistic results for diverse, cold data. [Inline comparison](results/inline.csv) reads the same contiguous 10,000 documents in both layouts without hierarchy work and verifies exact equality before timing. This small check cannot predict cold I/O at 1M.

### FTS5 substring pilot

[Matching results](results/fts.csv) and [build cost](results/fts-size.txt) compare two isolated matching strategies on 100,000 documents. Both read titles from SQLite and use the same ten templates in Python memory. Each document contributes a single index entry with its title and, for notes only, Markdown. This experiment excludes folder traversal, authorization, body I/O and snippet rendering. Compare scan and FTS within this file only.

The contentless FTS5 table uses `tokenize='trigram case_sensitive 1'`, `detail=none` and `columnsize=0`. Lowercase both sides consistently. Bind an AND expression of quoted, distinct three-character fragments. Verify candidates against the title and note body separately to reject out-of-order and cross-field matches. Queries under three characters fall back to a scan. See [SQLite trigram tokenizer](https://www.sqlite.org/fts5.html#the_trigram_tokenizer). The benchmark checks the same ordered first 51 IDs for both methods. Scan has three timed runs and the indexed path has twenty. Treat maxima and percentiles from small samples as descriptive.

The median missing term fell from 446.97 ms to 1.49 ms. A substring within words fell from 2.80 to 0.86 ms. A very common note title rose from 0.026 to 0.61 ms. Building the index added 91,344,896 bytes in 30.06 s, excluding the source bodies. The repeated vocabulary makes storage extrapolation unreliable. Before adopting this design measure varied text, index maintenance, short queries, sparse grants and combined scope plus search on the SQLite build shipped with MimePad.
