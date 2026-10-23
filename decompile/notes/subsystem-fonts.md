# Fonts: the section, the record, and what the three fonts are

GameMaker draws text with its own bitmap fonts, not system text, and the game's
code calls `draw_text` 76 times. So the font data is on the parity-critical path:
same glyph sheet, same per-character metrics, or the text will not land where the
original put it.

## Section

`FUN_0051a090` (0x0051a090), reached from the loader's `"Loading fonts"` step:

    u32 version == 800 (0x320)
    u32 count
    count x [ u32 length ][ zlib stream ]     one record per font slot
        record: u32 present, and when present the name and the CFont payload;
                an empty slot is a record whose payload begins with 0

The runtime keeps a `CFont*` array and a parallel name array, which is why the
font names are runtime strings rather than record fields the way rooms hold
theirs.

## Record

Decoded from `FUN_005191a0` (0x005191a0) and confirmed by consuming the real
records:

    u32 present                 1 for a real font
    u32 name_len, bytes         the font's GameMaker name ("font0")
    u32 version                 0x320
    u32 face_len, bytes         the face name ("Arial")
    u32 size                    point size as written in the editor
    u32 bold                    read as a byte by the parser (low byte of the dword)
    u32 italic                  likewise
    u32 first_char              lowest character code in the sheet
    u32 last_char               highest
    6 x 256 x u32               per-character tables, 1 KiB apart in the object:
                                +0x1c, +0x41c, +0x81c, +0xc1c, +0x101c, +0x141c
    u32 bitmap_width
    u32 bitmap_height
    bitmap_width * bitmap_height bytes    one byte per pixel, the glyph sheet

The six tables plus the header are exactly 6,188 bytes, which is the `CFont`
instance size the RTTI reports - an independent confirmation that the field list
is complete. Each record ends with four bytes my decode does not consume yet
(consumed `len - 4` on all three), so one trailing dword is still unaccounted for;
it is not the bitmap and does not affect parsing the glyphs.

## The three fonts

| Name | Face | Size | Chars | Bitmap | Record |
| --- | --- | --- | --- | --- | --- |
| `font0` | Arial | 12 | 32..127 | 256 x 76 | 25,658 B |
| `leveldrawer` | Arial | 14 | 32..127 | 256 x 115 | 35,648 B |
| `Discriptionfont` | Arial | 15 | 32..127 | 128 x 102 | 19,268 B |

All three cover printable ASCII 32..127. The sheet is one glyph atlas wide enough
for the whole range, and the six tables carry the per-character metrics and
source rectangles - which table is which is a task for whoever ports `draw_text`,
because the handler decides it and that is cheaper to read than to guess.

## Still open

* The trailing dword of each record.
* Which of the six tables is which (x, y, width, height, advance, offset), to be
  read from the `draw_text` handler rather than inferred.
* Whether the engine scales glyphs or only blits them, which decides whether the
  port needs a resampling path for text at all.

## Progress on the tables (measured, not settled)

Reading the 256-entry tables for three characters in each font gives a shape that
rules some guesses out but does not settle the others:

| font | char | tables |
| --- | --- | --- |
| font0 | A | 0, 18, 38, 0, 0, 0 |
| font0 | g | 0, 1, 18, 0, 0, 0 |
| font0 | 0 | 0, 9, 4, 0, 0, 0 |
| leveldrawer | A | 0, 22, 46, 0, 0, 0 |
| Discriptionfont | A | 0, 16, 68, 0, 0, 0 |

Table 0 and tables 3..5 are zero for these characters, so the metrics live in
tables 1 and 2. Table 2 is not an advance (it descends A -> g -> 0), and table 1
is not a y coordinate (A and g share 18 in font0 while their shapes occupy
different rows). The next step is to rasterise the atlas and read the glyph
positions off it, which the renderer can now do.

## The atlas, rendered

Rendering font0's 256x76 atlas shows a plain four-row glyph sheet of printable
ASCII 32..127, in code order:

```
row 0  ! " # $ % & ' ( ) * + , - . / 0 1 2 3 4 5 6 7 8 9 : ; < = > ? @
row 1  A B C D E F G H I J K L M N O P Q R S T U V W
row 2  X Y Z [ \ ] ^ _ ` a b c d e f g h i j k l m n o p q r s t u
row 3  w x y z { | } ~
```

76 / 4 = 19, so the rows are 19 pixels tall and the sheet is a fixed grid, which
is what makes table 1 and table 2 worth re-reading: for 'A' they are 18 and 38,
and 18 is exactly one row boundary while 38 is two. The mapping is still not
settled, but the atlas is no longer unknown, and the next measurement is the ink
bounds of a few glyphs against those numbers.

Rendered to `docs/screenshots/atlas_font0.png`.

## The table measurement, and what it rules out

Ink bounds measured off the atlas (leftmost inked column, top row, width, height)
against the six tables, for chars where the ink is unambiguous:

| font | char | tables [t0,t1,t2] | ink (x, y, w, h) |
| --- | --- | --- | --- |
| font0 | A | 0, 18, 38 | 0, 22, 11, 12 |
| font0 | g | 0, 1, 18 | 120, 41, 8, 15 |
| font0 | 0 | 0, 9, 4 | 112, 3, 7, 12 |
| font0 | W | 0, 0, 1 | 242, 22, 8, 12 |
| leveldrawer | A | 0, 22, 46 | 0, 29, 11, 27 |
| Discriptionfont | A | 0, 16, 68 | 0, 25, 5, 22 |

Nothing in the tables matches an ink coordinate: `A`'s table says 18 and 38 while
its ink is at x 0, y 22. What the tables *do* look like is a per-character
sequence in code order (A 18 -> B 38 -> ...), which is a horizontal *cursor*, not
a rectangle. So the tables are a layout, and the atlas is a fixed grid; text can be
laid out from the atlas geometry alone, and glyph *drawing* is left open rather
than implemented from a mapping that the measurements contradict.

W and A share an ink height in font0 but W's tables are 0 and 1, which is another
sign the numbers are a cursor that wraps at a row boundary rather than geometry.

## The metric accessor, decompiled

`draw_text` (`table_0055430c`) hands the string to `FUN_00549908`, and every
per-character query in that drawer goes through `FUN_00518ee4(font, ch)`:

```c
ch = ch & 0xff;
if (font->first <= ch && ch <= font->last)
    return *(u32 *)(font + 0x101c + ch * 4);
if (font->first < 0x21 && 0x1f < font->last)
    return *(u32 *)(font + 0x109c);            // 0x101c + 0x20 * 4
return *(u32 *)(font + 0x101c + font->first * 4);
```

So the number the drawer accumulates per character is **one 256-entry u32 table
indexed by the character code**, at class offset `+0x101c`, with a fallback to the
entry for `first_char` when the code is out of range. That is the advance.

`+0x101c` is one of six 0x400-byte arrays, so this is the fifth of the six tables
in the class, not the first: whatever the stream order maps to class order, the
advance lives at `+0x101c`. The remaining five still need their accessors found -
each is read somewhere in the drawer or the renderer - which is a bounded search
now that one is pinned.

## The six tables, settled - and the mapping that is not

`FUN_00518948`, the font builder, writes all six arrays, which names them:

| class offset | table | evidence |
| --- | --- | --- |
| `+0x1c` | glyph **x** in the atlas | written where the builder places the glyph |
| `+0x41c` | glyph **y** | written with it |
| `+0x81c` | glyph **width** | the builder advances x by `width + 1` |
| `+0xc1c` | glyph **height** | allocated alongside, not written per glyph |
| `+0x101c` | **advance** | `= A + B + C`, the three character metrics |
| `+0x141c` | **left bearing** | `= A` |

So the six tables are understood, and the drawer's metric accessor
(`FUN_00518ee4` -> `+0x101c`) indexes the advance.

What is *not* settled is the stream-to-class mapping. Reading font0's stream
tables gives, for every glyph, a zero in the height slot and widths that do not
match the ink bounds measured off the atlas. Drawing from those numbers produces
an empty string, which a test now asserts rather than hides.

Two possibilities remain: the stream order is not the class order (the loader may
transpose or reorder), or the height is a font-wide field rather than a per-glyph
one and the per-glyph slot means something else. Settling it needs the font
*loader* decompiled the way the builder was, which is the next step.

## The height is font-wide; the x/width mapping is not settled

Falling back to the font's size when the per-glyph height slot reads zero makes
text draw: 2,750 lit pixels where there were none. But the glyph boxes are wrong,
so the output is a run of repeated fragments, not the string. The remaining defect
is exactly the x/width mapping: font0's tables give 0 for every glyph's x and a
monotonic sequence in the slots after it (18, 38, ...), which looks like a cursor
advanced per character rather than absolute rectangles.

So: height solved (font-wide), advance solved (fifth table), x and width still
open. The test asserts that text draws and prints that the boxes are not yet
correct, so neither the progress nor the defect can quietly disappear.

## The builder confirmed, and what it means for the stream

`FUN_00518948` is not just a writer of the six arrays - it is the **font builder**,
and it builds them from GDI. The calls are `FUN_0042bb1c` (GetCharABCWidths) for
`abcA/abcB/abcC`, and the writes are:

```
0x81c[ch]  = abcB + 1                  width
0x101c[ch] = abcA + abcB + abcC        advance
0x141c[ch] = abcA                      left bearing
0xc1c[ch]  = local_c                   height (one value for the whole font)
0x1c[ch]   = cursor x                  placed by the builder
0x41c[ch]  = row y                     placed by the builder
cursor += width + 1;  if (cursor + width > atlas_width) { cursor = 0; row += height + 1; }
```

So the six tables are a **layout the engine computes**, not data it reads: it asks
Windows for metrics, draws each glyph into a freshly allocated sheet, and records
where it put it. `+0x181c` is the sheet width, `+0x1820` its height.

That settles the class completely and explains the stream puzzle: the record's six
tables are a *serialised copy* of the same layout, so they must be in the same six
slots - x, y, width, height, advance, bearing. Font0's stream gives 0 in the width
slot and a monotonic run in the next, which means the record's order is **not** the
class order after all, or the loader applies the builder's wrap before writing.

Either way the port can sidestep it: the atlas the stream carries was built by this
exact algorithm (four rows of 19), so the port can walk the sheet the same way -
fixed row, cursor plus width plus one, wrapping - and derive the same rectangles
the original used rather than trusting the stored numbers.

## SOLVED: the record stores the tables character-major

The six tables are not six arrays of 256; they are 256 **records of six u32**, in
the order the builder writes them: x, y, width, height, advance, bearing. Reading
them with a 256-entry stride produces the periodic sequence that looked like a
cursor and blocked three earlier attempts.

Transposed, every value lands where the atlas says it should:

| char | x | y | w | h | advance | bearing |
| --- | --- | --- | --- | --- | --- | --- |
| A | 0 | 19 | 10 | 18 | 11 | 1 |
| B | 11 | 19 | 10 | 18 | 11 | 1 |
| C | 22 | 19 | 11 | 18 | 12 | 1 |
| D | 34 | 19 | 11 | 18 | 12 | 1 |
| g | 125 | 38 | 8 | 18 | 9 | 1 |
| 0 | 104 | 0 | 8 | 18 | 9 | 1 |

`B` starts exactly one pixel after `A` ends plus its bearing, the height is 18 for
every glyph (19 rows with the builder's +1), and the atlas contains the glyphs at
those rectangles. Text now renders: `docs/screenshots/font_rendered.png`.
