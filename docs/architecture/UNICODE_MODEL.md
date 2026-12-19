# Text units and conversion contract

Canonical storage is unnormalized UTF-8. Preserve optional BOM as serialization metadata and mixed line separators byte for byte. Logical offset zero follows the BOM. Invalid UTF-8 or unsupported encoding opens as a read-only byte view. Allow explicit export to a different path with preview. No implicit replacement characters on save.

|Type|Meaning and rules|
|---|---|
|ByteOffset, ByteSpan|Checked u64 offset and ordered half-open range within a snapshot. Checked conversion to platform usize and protocol widths. EOF valid.|
|ScalarIndex, Utf16Index|Whole-document Unicode scalar or UTF-16 unit count. Reject surrogate interiors on conversion to edit positions.|
|LineIndex, LinePosition|Zero-based logical line and negotiated column unit. LF ends a line. CRLF is indivisible for editing. Lone CR remains content. Trailing LF produces a final empty line.|
|GraphemeBoundary|Extended grapheme edge for user movement, deletion and hit testing. Never count code points as visible cells.|
|VisualRow, PixelPoint, DisplayColumn|Wrap/fold-dependent positions bound to pane, layout epoch, scale and affinity. Column is a tab-grid convention. Pixels use explicit logical and physical types.|
|TerminalCell|Grid row/column under chosen emulator width rules, independent of pixel and text offsets.|

## Fallible snapshot operations

- checked_span(start,end) rejects reversed, out-of-bounds, mismatched tokens, split UTF-8 and CRLF interiors. Constructor checks byte neighbors without scanning a whole line. Internal raw I/O spans may split code points and cannot be used for edits.
- to_line_position(byte,encoding) finds line start, subtracts prefix metrics and returns UTF-8 bytes, UTF-16 units or UTF-32 scalars. from_line_position verifies content length and exact round trip. Never silently snap an invalid mutation. Use indexed prefix counts O(log n) plus leaf scan. Without a metric, scan the line O(line bytes) with lazy checkpoints for hot long lines. Bound memory, perform slow conversions off UI. Fallible wrappers must precede any panicking library API.
- Example a😀 followed by CRLF then b has line-zero ends at byte 5, UTF-16 column 3. UTF-16 column 2 and byte 6 cannot be edit endpoints. Next line starts at 7. A language adapter with different CR semantics must translate via a reversible projection or decline edits.
- Tree-sitter points use LF rows and byte columns. Compute start and old end against old bytes and new end against new bytes. LSP uses negotiated encoding with UTF-16 default for the 3.17 baseline. Reject unrepresentable protocol widths. A protocol edit may address scalar boundaries within a grapheme. Show exact changes, flag cluster splits and require explicit review. Interactive carets remain on grapheme edges.
- next_boundary and previous_boundary use pinned [UAX 29](https://www.unicode.org/reports/tr29/) rules across chunk edges. Cache segmentation context and invalidate through convergence. Regional indicators and combining runs can require long scans. Never assume a fixed look-behind. Defer movement with visible pending state if necessary.
- Layout uses [UAX 9](https://www.unicode.org/reports/tr9/) for paragraph direction and visual ordering. Map cluster advances to logical ranges including ligatures, zero-width marks and emoji. Logical and visual arrows are explicit commands. At directional seams retain leading/trailing affinity, paint disjoint selection rectangles. Tab advances to the next configured stop from line origin. Terminal width tables are separately versioned.
- IME preedit is view-local overlay with base token, replacement span and candidate rectangle. Do not send tentative text to history, providers or other views. Commit once. Cancel on focus loss, invalid base or platform cancellation. Suppress duplicate text events. Native range queries and assistive selection use the same checked maps.

Pin Unicode data versions with conformance fixtures. Property tests cover scalar and protocol round trips, normalization preservation, split chunks, empty and very long lines, mixed terminators, bidi and inverse edits. See [test strategy](TESTING_STRATEGY.md).
