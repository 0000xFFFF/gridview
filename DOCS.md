## Use
- Open a folder via the path box, CLI arg (e.g. ```gridview .```, ```gridview ~/Pictures```), or drag & drop a folder onto the window
- Columns slider, or Ctrl+scroll / pinch
- Grouping/sorting: by folder / date modified / date created (day or month), or by pixel size (width × height). All modes support ascending or descending order. CLI: `-s/--sort <mode> -o/--order asc|desc`, always recursive
- Compact checkbox (top bar) or `-C` / `--compact`: packs small groups side by side, each group gets its own gray shade, hover a tile to see its group name
- Find: `Ctrl+F` or the 🔍 Find button (top right) opens a search box. It matches the path relative to the opened folder (sub directories included); the query is split into words and every word must occur, in any order, case-insensitive. Matches are outlined, everything else is dimmed. `Enter` / `Shift+Enter` (or `F3` / `Shift+F3`, or the ▲ ▼ buttons) jump to the next / previous hit, `Esc` closes it
- Hover a tile to see its relative path
- Single file mode: `gridview photo.jpg` (or open a file with it from your file manager, the desktop entry is registered for every supported image/video type) shows just that file. `Esc` then loads its folder, scrolls to the file and highlights it for a moment
- Click a tile to select it (`Ctrl+click` toggles, `Shift+click` selects a range); double-click a tile for the viewer: Left/Right = prev/next, Esc = close, Enter = open in system player. Mouse wheel (or pinch, or `+` / `-`) zooms towards the cursor, `0` or a double click resets; once zoomed in, drag to move around (the cursor turns into a hand)
- Hold and drag with the middle mouse button to pan/scroll the grid (with kinetic inertia after release)
- Drag with the left mouse button to rubber-band select: left-to-right selects tiles fully inside the rectangle (blue), right-to-left selects every tile it touches (green, dashed). `Ctrl`/`Shift` while dragging adds to the current selection
- `Delete` or right-click → Move to Trash moves the selected files to the OS trash / recycle bin, after a confirmation dialog (Windows and Linux)
- Right click a tile, or the viewer, for Open externally / Show in folder / Copy path / Move to Trash

Cache (thumbnails + image sizes) lives in `~/.cache/gridview`; delete it any time.

Files on an **encrypted drive** (LUKS/dm-crypt incl. LVM or RAID on top of it, VeraCrypt, eCryptfs, gocryptfs, ...) are cached on that drive instead, in `<mount point>/.gridview-cache`, so thumbnails and file names never leak to the unencrypted system drive. If the drive isn't writable nothing is cached for it. Choose the behaviour with `--cache`:

- `auto` (default): on the drive only when it is detected as encrypted (detection is Linux-only)
- `drive`: always on the drive the files are on (use this for BitLocker/fscrypt/ZFS encryption, which aren't detected)
- `central`: always in `~/.cache/gridview`
