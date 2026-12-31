# `files`: reading and writing files and folders

Paths are text, relative to the folder the program runs in. A file that can't be read, written or found stops the program with a message that says why; use `files.exists` first or `attempt` when that's expected.

```rove
use files
```

## Contents

### `files.read(path)`

All the text in a file.

### `files.lines(path)`

The lines of a file, as a list of text.

`for line in files.lines(path)` reads a big file a piece at a time and never
holds all of it, so a file larger than your computer's memory is fine. Written
as `let all = files.lines(path)`, the whole list is in memory.

### `files.write(path, text)`

Make or replace a file holding this text.

### `files.append(path, text)`

Add text to the end of a file, making it if needed.

### `files.exists(path)`

True if there is a file or folder at this path.

### `files.delete(path)`

Delete a file, or a folder with nothing in it.

### `files.list(folder) <deep: no | yes = no>`

The names in a folder, in order ("." is the folder it runs in).
`<deep: yes>` gives every file in the folders inside it too, as paths
like `"guide/start.md"`, and leaves out the folders themselves.

### `files.is_folder(path)`

True if this path is a folder.

### `files.make_folder(path)`

Make a folder, and any folders above it that are missing.

### `files.copy(from, to)`

Copy a file, or a folder with everything in it.

### `files.move(from, to)`

Move or rename a file or folder.

### `files.delete_folder(path)`

Delete a folder and everything in it.

### `files.size(path)`

How many bytes a file holds.

### `files.modified(path)`

When a file last changed, in seconds since 1970 (like time.seconds()).

### `files.temp_folder()`

Make a new, empty folder for temporary files, and give back its path.

### `files.wait_for_change(paths, seconds)`

Wait until a file in a path or list of paths (folders all the way down) changes, appears or goes, and give back which; [] if the seconds pass first (0 waits as long as it takes).

### `files.full_path(path)`

The full path of a file or folder, from the top of the disk, with any links followed; nothing if it isn't there.

## Example

```rove
use files

let folder = files.temp_folder()
let path = "{folder}/notes.txt"
files.write(path, "one\ntwo\n")
files.append(path, "three\n")
print(files.lines(path), files.size(path))
files.make_folder("{folder}/old/2025")
files.copy(path, "{folder}/old/notes.txt")
print(files.list(folder), files.is_folder("{folder}/old"))
files.delete_folder(folder)
print(files.exists(folder))
```

```output
["one", "two", "three"] 14
["notes.txt", "old"] true
false
```
