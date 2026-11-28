# Reverse Engineering the Git Index (`.git/index`)

This document walks through how Git creates, populates, and updates the binary `.git/index` file across four lifecycle stages:

1. **Step 1:** Initializing an empty repository (`git init`) and running `git status`
2. **Step 2:** Creating an untracked file (`hello.txt`) and running `git status`
3. **Step 3:** Staging the file (`git add hello.txt`) and dissecting the 104-byte `.git/index` binary
4. **Step 4:** Committing (`git commit`) and dissecting the 137-byte `.git/index` binary (the `TREE` extension)

---

## Step 1: Empty Repository + `git status`

### Commands Executed
```bash
git init
git status
```

### Directory State (`.git/`)
```text
drwxr-xr-x@  9 esteban  staff  288 Nov 24 17:00 .
drwxr-xr-x@  3 esteban  staff   96 Nov 24 17:00 ..
-rw-r--r--@  1 esteban  staff  137 Nov 24 17:00 config
-rw-r--r--@  1 esteban  staff   73 Nov 24 17:00 description
-rw-r--r--@  1 esteban  staff   23 Nov 24 17:00 HEAD
drwxr-xr-x@ 16 esteban  staff  512 Nov 24 17:00 hooks
drwxr-xr-x@  3 esteban  staff   96 Nov 24 17:00 info
drwxr-xr-x@  4 esteban  staff  128 Nov 24 17:00 objects
drwxr-xr-x@  4 esteban  staff  128 Nov 24 17:00 refs
```

### Observation: `.git/index` is NOT created
Neither `git init` nor `git status` creates `.git/index` in an empty repository.

### Why?
1. **`git init`** only creates the skeleton directory (`HEAD`, `config`, `description`, `hooks/`, `info/`, `objects/`, `refs/`).
2. When **`git status`** runs:
   - It calls `repo_read_index()` (`read-cache.c`). When `open(".git/index")` returns `ENOENT` (file not found), Git initializes an empty in-memory `struct index_state` with `cache_nr = 0` and `cache_changed = 0`.
   - It calls `refresh_index()` to check whether any tracked entries in the index have stale `stat` metadata compared to the working tree.
   - Git only writes `.git/index` to disk if `istate->cache_changed != 0`. Because there are `0` entries and no index extensions dirtied the in-memory state, `cache_changed` remains `0` and Git skips writing `.git/index`.

### What an Empty `.git/index` Looks Like (If Forced)
If you explicitly force Git to write an empty index (e.g., `git read-tree --empty`), it writes a **32-byte** binary file:

```text
Offset    Hex                                              ASCII
00000000  44 49 52 43 00 00 00 02  00 00 00 00             |DIRC........|
0000000c  02 9d 08 82 3b d8 a8 ea  b5 10 ad 6a c7 5c 82 3c |....;......j.\.<|
0000001c  fd 3e d3 1e                                      |.>..|
```

| Byte Offset | Size | Raw Hex | Decoded Value | Meaning |
| :--- | :--- | :--- | :--- | :--- |
| `0x00..0x03` | 4 B | `44 49 52 43` | `"DIRC"` | Magic signature (**DIR**ectory **C**ache) |
| `0x04..0x07` | 4 B | `00 00 00 02` | `2` (uint32 BE) | Index format version `2` |
| `0x08..0x0b` | 4 B | `00 00 00 00` | `0` (uint32 BE) | Number of index entries (`0`) |
| `0x0c..0x1f` | 20 B | `029d08823bd8a8eab510ad6ac75c823cfd3ed31e` | SHA-1 digest | SHA-1 checksum of the preceding 12 header bytes |

---

## Step 2: Create a File (`hello.txt`) + `git status`

### Commands Executed
Created `hello.txt` containing `"hello world\n"` (12 bytes), then ran:
```bash
git status
```

### Output
```text
On branch master

No commits yet

Untracked files:
  (use "git add <file>..." to include in what will be committed)
	hello.txt

nothing added to commit but untracked files present (use "git add" to track)
```

### Observation: `.git/index` Still Does Not Exist (No Change)
- **`.git/index`**: Still not created on disk.
- **`.git/objects/`**: Still completely empty (no blob created yet).

### Why?
- By default, `.git/index` only stores **tracked** entries (or entries added with `git add -N` / `--intent-to-add`).
- To find untracked files, `git status` loads the in-memory index (`0` entries), scans the working directory via `read_directory()` (`dir.c`), and compares each file on disk against the in-memory index and ignore rules.
- Because `hello.txt` is on disk but not in the index, Git reports it as **Untracked**. Since no tracked entry changed (and the optional `UNTR` untracked-cache extension is not enabled by default), `cache_changed` remains `0` and nothing is written to `.git/index`.

---

## Step 3: Stage the File (`git add hello.txt`)

### Commands Executed
```bash
git add hello.txt
```

### What Changed on Disk
1. **Created the blob object** `.git/objects/3b/18e512dba79e4c8300dd08aeb37f8e728b8dad`:
   - `SHA1("blob 12\0hello world\n") = 3b18e512dba79e4c8300dd08aeb37f8e728b8dad`
2. **Created `.git/index`** (**104 bytes**) by writing `.git/index.lock` and atomically renaming it to `.git/index`.

### Raw Hex Dump of `.git/index` (104 Bytes)
```text
00000000: 44 49 52 43 00 00 00 02 00 00 00 01 6b 06 09 bb  DIRC........k...
00000010: 0b 7a 5e 07 6b 06 09 bb 0b 7a 5e 07 01 00 00 0f  .z^.k....z^.....
00000020: 02 29 c3 c0 00 00 81 a4 00 00 01 f5 00 00 00 14  .)..............
00000030: 00 00 00 0c 3b 18 e5 12 db a7 9e 4c 83 00 dd 08  ....;......L....
00000040: ae b3 7f 8e 72 8b 8d ad 00 09 68 65 6c 6c 6f 2e  ....r.....hello.
00000050: 74 78 74 00 bf 8a 6c 66 6d 44 f7 41 79 12 c2 e7  txt...lfmD.Ay...
00000060: db fa 5b 24 f8 44 b0 03                          ..[$.D..
```

### Complete Byte-by-Byte Dissection

#### A. 12-Byte Header (`0x00..0x0b`)
| Offset | Size | Hex | Decoded Value | Description |
| :--- | :--- | :--- | :--- | :--- |
| `0x00..0x03` | 4 B | `44 49 52 43` | `"DIRC"` | Magic signature (**DIR**ectory **C**ache) |
| `0x04..0x07` | 4 B | `00 00 00 02` | `2` | Index format version 2 (uint32 big-endian) |
| `0x08..0x0b` | 4 B | `00 00 00 01` | `1` | Number of index entries (`1` entry) |

#### B. Index Entry #1: `hello.txt` (72 Bytes: `0x0c..0x53`)
Each index entry caches the file's `lstat(2)` metadata so subsequent `git status` or `git diff` commands can detect whether the file was modified without re-reading and re-hashing its contents:

| Offset | Size | Hex | Decoded Value | Description (Verified against `os.lstat("hello.txt")`) |
| :--- | :--- | :--- | :--- | :--- |
| `0x0c..0x0f` | 4 B | `6b 06 09 bb` | `1,795,557,819` | `ctime` seconds (inode metadata change timestamp) |
| `0x10..0x13` | 4 B | `0b 7a 5e 07` | `192,568,839` | `ctime` nanosecond fraction |
| `0x14..0x17` | 4 B | `6b 06 09 bb` | `1,795,557,819` | `mtime` seconds (content modification timestamp) |
| `0x18..0x1b` | 4 B | `0b 7a 5e 07` | `192,568,839` | `mtime` nanosecond fraction |
| `0x1c..0x1f` | 4 B | `01 00 00 0f` | `16,777,231` | `st_dev` (filesystem device ID) |
| `0x20..0x23` | 4 B | `02 29 c3 c0` | `36,291,520` | `st_ino` (filesystem inode number) |
| `0x24..0x27` | 4 B | `00 00 81 a4` | `0100644` (octal) | `mode`: top 4 bits `1000` = regular file (`010` octal), low 9 bits `110100100` = `0644` permissions (non-executable) |
| `0x28..0x2b` | 4 B | `00 00 01 f5` | `501` | `st_uid` (user ID) |
| `0x2c..0x2f` | 4 B | `00 00 00 14` | `20` | `st_gid` (group ID) |
| `0x30..0x33` | 4 B | `00 00 00 0c` | `12` | `st_size` (file size in bytes: `"hello world\n"`) |
| `0x34..0x47` | 20 B | `3b 18 e5 12 db a7 9e 4c 83 00 dd 08 ae b3 7f 8e 72 8b 8d ad` | `3b18e512...` | 20-byte SHA-1 of the staged blob object (`SHA1("blob 12\0hello world\n")`) |
| `0x48..0x49` | 2 B | `00 09` | `0b0000_0000_0000_1001` | **16-bit Flags** (see detailed breakdown below) |
| `0x4a..0x52` | 9 B | `68 65 6c 6c 6f 2e 74 78 74` | `"hello.txt"` | Entry path relative to repository root |
| `0x53` | 1 B | `00` | NUL + 8-byte alignment | `1..8` NUL bytes (`0x00`) to NUL-terminate the path **and** pad the total entry size to a multiple of 8 bytes (`62 fixed + 9 name + 1 pad = 72 bytes = 9 × 8`) |

#### C. Deep Dive: The 2-Byte (16-Bit) Flags Field (`00 09` at `0x48..0x49`)
Git packs 4 distinct fields into the 16 bits at offset `0x48..0x49`:

```text
Hex:       0         0         0         9
Binary:  0 0 0 0   0 0 0 0   0 0 0 0   1 0 0 1
         │ │ └─┬┘  └────────────┬────────────┘
         │ │   │                │
         │ │   │                └── Bits 11..0 (12 bits): Filename length = 000000001001₂ = 9 ("hello.txt")
         │ │   └─────────────────── Bits 13..12 (2 bits): Merge stage     = 00₂ = 0 (no merge conflict)
         │ └─────────────────────── Bit 14      (1 bit) : Extended flag   = 0₂  = false
         └───────────────────────── Bit 15      (1 bit) : Assume-valid    = 0₂  = false
```

1. **Bit 15 (1 bit) — `assume-unchanged` (`CE_VALID`):**
   - Normally `0`.
   - Running `git update-index --assume-unchanged hello.txt` flips Bit 15 to `1` (`00 09` $\rightarrow$ `80 09`), instructing Git not to `lstat()` the file on disk and to assume it has not been modified.
2. **Bit 14 (1 bit) — `extended` (`CE_EXTENDED`):**
   - Always `0` in Index Version 2.
   - Set to `1` (`00 09` $\rightarrow$ `40 09`) in Index Version 3+ when an entry needs an extra 2-byte extended flags field (such as `git add -N` / `--intent-to-add` or `--skip-worktree`).
3. **Bits 13..12 (2 bits) — `stage` (Merge Conflict Stage `0..3`):**
   - `0` (`00`): Normal file (not in a merge conflict).
   - During a merge conflict, Git stores up to **3 separate entries** for the same filename in `.git/index`, distinguished by these 2 bits:
     - Stage `1` (`01` $\rightarrow$ `10 09`): Common ancestor (*base*)
     - Stage `2` (`10` $\rightarrow$ `20 09`): Current branch (*ours* / `HEAD`)
     - Stage `3` (`11` $\rightarrow$ `30 09`): Incoming branch (*theirs*)
   - Shown by `git ls-files --stage` (`100644 3b18e512... 0 hello.txt`).
4. **Bits 11..0 (12 bits) — `name_length` (`0..4095`):**
   - Stores the byte length of the path string (`"hello.txt"` = `9` bytes = `0x009`).
   - If the path length is $\ge 4095$ bytes, Git stores `0xFFF` (`4095`) and scans until the NUL terminator.

| State of `hello.txt` | Binary (16 bits) | Hex in `.git/index` |
| :--- | :--- | :--- |
| Normal staged/tracked file | `0` `0` `00` `000000001001` | **`00 09`** |
| Conflict — Base version (Stage 1) | `0` `0` `01` `000000001001` | **`10 09`** |
| Conflict — Ours version (Stage 2) | `0` `0` `10` `000000001001` | **`20 09`** |
| Conflict — Theirs version (Stage 3) | `0` `0` `11` `000000001001` | **`30 09`** |
| Marked `--assume-unchanged` | `1` `0` `00` `000000001001` | **`80 09`** |

#### D. 20-Byte SHA-1 Checksum Trailer (`0x54..0x67`)
| Offset | Size | Hex | Description |
| :--- | :--- | :--- | :--- |
| `0x54..0x67` | 20 B | `bf 8a 6c 66 6d 44 f7 41 79 12 c2 e7 db fa 5b 24 f8 44 b0 03` | SHA-1 digest of the first 84 bytes (`0x00..0x53`) |

---

## Step 4: Commit (`git commit -m "initial commit"`)

### Commands Executed
```bash
git commit -m "initial commit"
```

### What Changed on Disk
1. Created the root **tree object**: `.git/objects/68/aba62e560c0ebc3396e8ae9335232cd93a3f60`
2. Created the **commit object**: `.git/objects/e9/90e7c9ddbe5d49d3d51ef788273fc31caa54af`
3. Rewrote **`.git/index`**, increasing its size from **104 bytes** to **137 bytes** (**+33 bytes**).

### Raw Hex Dump of `.git/index` After Commit (137 Bytes)
```text
00000000: 44 49 52 43 00 00 00 02 00 00 00 01 6b 06 09 bb  DIRC........k...
00000010: 0b 7a 5e 07 6b 06 09 bb 0b 7a 5e 07 01 00 00 0f  .z^.k....z^.....
00000020: 02 29 c3 c0 00 00 81 a4 00 00 01 f5 00 00 00 14  .)..............
00000030: 00 00 00 0c 3b 18 e5 12 db a7 9e 4c 83 00 dd 08  ....;......L....
00000040: ae b3 7f 8e 72 8b 8d ad 00 09 68 65 6c 6c 6f 2e  ....r.....hello.
00000050: 74 78 74 00 54 52 45 45 00 00 00 19 00 31 20 30  txt.TREE.....1 0
00000060: 0a 68 ab a6 2e 56 0c 0e bc 33 96 e8 ae 93 35 23  .h...V...3....5#
00000070: 2c d9 3a 3f 60 9f cb b0 d2 e7 ea 06 9f 08 d6 81  ,.:?`...........
00000080: 3f 8e 56 79 f1 4f bc 12 3c                       ?.Vy.O..<
```

### Exact Binary Diff: Before vs. After `git commit`

#### A. Bytes `0x00..0x53` (First 84 Bytes): 100% Identical
- The 12-byte `"DIRC"` header and the 72-byte `hello.txt` entry are **completely unchanged**.
- **`git commit` does not empty `.git/index`**. The index always keeps the full snapshot of all tracked files in the repository. `git status` reports a clean working tree after committing because the index's snapshot now matches `HEAD`'s tree.

#### B. Bytes `0x54..0x74` (33 New Bytes Inserted): The `TREE` (Cache-Tree) Extension
Immediately after the last index entry (`0x53`) and before the 20-byte checksum trailer, Git inserted a **33-byte `TREE` extension**:

| Offset | Size | Hex | Decoded Value | Description |
| :--- | :--- | :--- | :--- | :--- |
| `0x54..0x57` | 4 B | `54 52 45 45` | `"TREE"` | Extension signature (**Cache-Tree**). Because the first byte is uppercase ASCII (`'A'..'Z'`), Git treats it as an optional cache extension. |
| `0x58..0x5b` | 4 B | `00 00 00 19` | `25` (uint32 BE) | Byte length of the `TREE` extension payload (`0x19` = 25 bytes). |
| `0x5c` | 1 B | `00` | `""` + NUL | NUL-terminated directory path for this tree node (`""` = repository root directory). |
| `0x5d..0x5e` | 2 B | `31 20` | `"1 "` | ASCII decimal count of index entries covered by this tree (`"1"`), followed by a space (`0x20`). |
| `0x5f..0x60` | 2 B | `30 0a` | `"0\n"` | ASCII decimal count of subtrees under this directory (`"0"`), followed by a newline (`0x0a`). |
| `0x61..0x74` | 20 B | `68 ab a6 2e 56 0c 0e bc 33 96 e8 ae 93 35 23 2c d9 3a 3f 60` | `68aba62e...` | 20-byte binary SHA-1 of the root **tree object** created for the commit (`68aba62e560c0ebc3396e8ae9335232cd93a3f60`). |

#### C. Bytes `0x75..0x88` (Last 20 Bytes): Updated SHA-1 Checksum Trailer
| Offset | Size | Hex | Description |
| :--- | :--- | :--- | :--- |
| `0x75..0x88` | 20 B | `9f cb b0 d2 e7 ea 06 9f 08 d6 81 3f 8e 56 79 f1 4f bc 12 3c` | New SHA-1 digest of the preceding 117 bytes (`0x00..0x74`) |

### Why Does `git commit` Add the `TREE` Extension?
1. **$O(1)$ Staged-Change Detection (`HEAD` vs. Index):** On future `git status` runs, Git compares the root tree SHA-1 in `HEAD` (`68aba62e...`) with the root tree SHA-1 cached in the index's `TREE` extension (`68aba62e...`). Because they match, Git immediately knows nothing is staged without comparing individual entries.
2. **Incremental Tree Generation:** If you later modify and `git add` a file inside one subdirectory of a large repository, Git only invalidates that directory's cache-tree entry (writing `"-1 "` for its entry count), while reusing the cached 20-byte tree SHA-1s for all untouched directories on the next commit.

---

## Summary Table

| Step | Action | `.git/index` Size | What Changed in `.git/index` |
| :--- | :--- | :--- | :--- |
| **1** | `git init` + `git status` | *Does not exist* | Nothing written: 0 entries in memory and `cache_changed == 0`. |
| **2** | Create `hello.txt` + `git status` | *Does not exist* | Nothing written: untracked files live only in the working tree, not in `.git/index`. |
| **3** | `git add hello.txt` | **104 bytes** | Created `.git/index`: **12B** `DIRC` header (v2, 1 entry) + **72B** entry (`lstat` cache + blob SHA-1 `3b18e512...` + flags `0x0009` + `"hello.txt\0"`) + **20B** SHA-1 trailer. |
| **4** | `git commit` | **137 bytes** (+33B) | Header + `hello.txt` entry unchanged (`84B`), inserted **33B** `TREE` extension caching the root tree SHA-1 (`68aba62e...`), updated **20B** SHA-1 trailer. |
