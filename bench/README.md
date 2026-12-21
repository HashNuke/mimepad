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

The [ten Markdown fixtures](samples/) total 116,934 bytes. Each is copied 1,000 times into a shared pool of 10,000 physical bodies. Each of the 900,000 notes references a body, so one full scan processes about 10.5 GB of logical Markdown. Available disk space precluded inline copies at full scale. Repeated text and cached pages can give optimistic results for diverse, cold data. [Inline comparison](results/inline.csv) reads the same contiguous 10,000 documents in both layouts without hierarchy work and verifies exact equality before timing. This small check cannot predict cold I/O at 1M.

### FTS5 substring pilot

[Matching results](results/fts.csv) and [build cost](results/fts-size.txt) compare two isolated matching strategies on 100,000 documents. Both read titles from SQLite and use the same ten templates in Python memory. Each document contributes a single index entry with its title and, for notes only, Markdown. This experiment excludes folder traversal, authorization, body I/O and snippet rendering. Compare scan and FTS within this file only.

The contentless FTS5 table uses `tokenize='trigram case_sensitive 1'`, `detail=none` and `columnsize=0`. Lowercase both sides consistently. Bind an AND expression of quoted, distinct three-character fragments. Verify candidates against the title and note body separately to reject out-of-order and cross-field matches. Queries under three characters fall back to a scan. See [SQLite trigram tokenizer](https://www.sqlite.org/fts5.html#the_trigram_tokenizer). The benchmark checks the same ordered first 51 IDs for both methods. Scan has three timed runs and the indexed path has twenty. Treat maxima and percentiles from small samples as descriptive.

The median missing term fell from 446.97 ms to 1.49 ms. A substring within words fell from 2.80 to 0.86 ms. A very common note title rose from 0.026 to 0.61 ms. Building the index added 91,344,896 bytes in 30.06 s, excluding the source bodies. The repeated vocabulary makes storage extrapolation unreliable. Before adopting this design measure varied text, index maintenance, short queries, sparse grants and combined scope plus search on the SQLite build shipped with MimePad.

## Scoped FTS5 benchmark

Run `python3 -B bench/scoped.py` from the project root for the longer experiment. Allow several minutes, at least 1.5 GiB of free space and SQLite with FTS5 trigram and dbstat support. The script creates only disposable databases and the `scoped-*` reports. Do not run these timings alongside other benchmarks. The original 100k trial used a snapshot while the separate 1M build continued. After exploratory runs restored edited rows, the recorded 100k snapshot contained previously updated FTS segments. The reproduction script makes a clean snapshot and runs serially. The 1M file grew from the original unedited 100k checkpoint.

### Fixture and timing

- SQLite holds 100,000 folders with four levels below the root. Both datasets have 90% notes and 10% drawings. Synthetic IDs stand in for unique search keys. The edit order differs from insertion order. Each note references one of 1,000 deterministic variations of the ten source notes, with a review number and a short generated paragraph. Each note has one FTS entry containing its full normalized title and Markdown separated by a newline. Only titles enter the index for drawings.
- To fit disk limits, source bodies share a pool of about 12 MB. Each folder repeats the same kind and body template every 100,000 documents. Vocabulary and source I/O are consequently much less diverse than in production. Read index storage as the sum of `terms_*` object sizes. Database file size includes other indexes, metadata and unused pages. [Build timings](results/scoped-build.csv) cover one 100k batch per row. The load and index columns include their respective commits in 5,000-row groups. They exclude fixture generation, initial schema setup and ANALYZE.
- A search issues one SQL statement. For terms of at least three characters the statement probes up to 4,097 trigram candidates. With at most 4,096 candidates it checks their workspace, active state, requested folder grant, actual folder grant and ancestor chain. Above this experimental cutoff it streams the permitted scope in recent order. At the root this checks ancestors of recent candidates. Subfolders use recursive enumeration and the folder index. Short strings skip the probe. Consequently the timings measure a hybrid search policy. Broad hits do not all come from FTS.
- Python verifies the lowercase literal separately against the title and note body, builds a snippet up to 200 characters and stops at 51 exact matches. Candidate IDs alone never count toward the page. A separate reference pass checks ordered result IDs with Python folder membership, cached template matches and the known grant rules. Actor 1 has full access and actor 2 has only every 97th folder. The small in-memory checks cover hidden ancestors, same folder ID in two workspaces, trash, tied edits, disjoint trigram matches, quoted input, Unicode lowercasing and drawing scene exclusion.
- Each normal case has one warm-up and 20 measured calls. Fresh uses five new SQLite connections. Eviction hints use three new connections and a best-effort per-file OS cache eviction request on Linux. No machine-wide cache operation is performed. Connection setup and eviction requests are outside the timer. The four-reader row combines 80 requests across four connections, rotating a miss, a common body hit, a selective body hit and sparse permissions. No concurrent writers.
- The scan controls disable FTS while retaining scope and literal verification. Treat single slow probes as observations. `short_miss` searches for `qq`. `common_grams_miss` searches for `ing ing`, whose constituent trigrams occur together in over 4,096 documents even though the phrase is absent. Write cases include 20 individual FULL synchronous commits. A move changes folder only. A title edit deletes the old FTS entry and inserts a replacement with unchanged pooled Markdown. Both leave synthetic edit time unchanged. Raw FTS IDs and verified results are checked after adding and reverting a unique title marker. These are isolated operations, not autosave or network timings.

### Recorded scoped results

[100k measurements](results/scoped-100000.csv) and [1M measurements](results/scoped-1000000.csv) use the same search cases and 100,000 folders with four levels below the root. Warm first-page medians in milliseconds include fetching and checking text, building snippets and checking grants. The measured search code generates the snippets. A separate reference pass checks IDs and order outside the timer.

| Search | 100k documents | 1M documents |
| --- | ---: | ---: |
| No matching trigram candidates | 0.65 | 0.57 |
| Frequent note title | 1.97 | 1.97 |
| Drawing title | 7.73 | 8.40 |
| Shared title across types | 7.04 | 7.36 |
| Frequent Markdown text | 9.92 | 11.87 |
| Within-word fragment | 8.78 | 10.03 |
| Selective title | 7.03 | 46.59 |
| Selective Markdown text | 8.40 | 68.70 |
| Markdown text under a depth-two folder | 12.30 | 53.83 |
| Markdown text with sparse grants | 32.65 | 32.17 |

[1M candidate counts](results/scoped-1000000-hits.csv) distinguish the two paths. For example, 20 trigram candidates produced 11 literal title matches. The same 2,070 body candidates filled the unrestricted page and produced 20 visible results for the sparse actor. A count of 4,097 signals the scan fallback. Over ten batches, FTS population took 344.724 seconds plus 25.278 seconds loading document rows. FTS objects occupied [879.91 MiB](results/scoped-1000000-sizes.csv) at 1M. The file occupied about 985 MiB including the small shared source pool. This storage figure excludes the cost of keeping a separate physical copy of every note body.

**Slow paths at 1M.** Two single requests with the hybrid policy exceeded one second. A two-character miss took 16.73 seconds and a longer miss composed of common trigrams took 15.62 seconds. In the latter case the probe overflowed and the scan read the full scope. For comparison, disabling FTS entirely gave 17.05 seconds for the ordinary missing term and 14.75 seconds for the selective title. A frequently matched note body took 8.31 ms median with scanning alone. This baseline includes ancestor checks, nonsequential edit order and snippet creation, so compare with the scoped rows in this experiment.

**Other costs at 1M.** Four concurrent readers measured 179.38 ms p95. Selective Markdown reached 420.60 ms median after per-file eviction hints. Moving a note took 1.30 ms median. Title replacement with reindexing took 2.10 ms median and 18.46 ms p95. The data supports testing a different overflow strategy and explicit short-query handling before any interactive latency promise.

### Document pages with breadcrumbs

Run `python3 -B bench/paths.py` for the [breadcrumb timings](results/paths.csv) and [root plan](results/paths-plan.txt). This uses the same million documents, 100,000 folders and four descendant levels as the large depth test. An in-memory test traces a single statement, checks siblings and stops the visible path at a hidden ancestor. The query materializes one authorized page, finds its distinct containing folders and walks their visible parents. It returns an ordered JSON array of ID and name pairs with each document. The test compares all other fields against the original page and independently reconstructs each expected path.

After three warm-ups, 20 timed SQLite calls per scope gave these median latencies for the first page in edit order.

| Scope | Traversal | Rows including lookahead | Median | p95 |
| --- | --- | ---: | ---: | ---: |
| Root | Check ancestors of recent candidates | 51 | 0.83 ms | 0.89 ms |
| Depth-two branch | Enumerate subtree | 51 | 2.51 ms | 2.96 ms |
| Leaf | Enumerate subtree | 10 | 0.07 ms | 0.09 ms |
| Root comparison | Enumerate subtree | 51 | 211.96 ms | 258.63 ms |

The breadcrumb joins start at the limited page and use indexed folder and grant lookups. The root comparison shows the cost of enumerating all folders. The fixture has one large root and full grants for timing. The recent-first path can scan much further with sparse grants or a small subtree. These isolated results exclude HTTP, browser rendering and parsing the returned JSON.
