# PuzzleBox

Generate nested maze puzzle boxes as solid STEP files for CAD or binary STL
files for printing. Build with Rust 1.94 or newer. `make puzzlebox` builds the
same CLI as Cargo. The generator does not require OpenSCAD or a CAD installation.

```sh
cargo run --release --locked -- --seed 42 --out-file puzzlebox.step
cargo run --release --locked -- --parts 4 --flip --core-solid --seed 42 --out-file layered.step
cargo run --release --locked -- --parts 4 --flip --core-solid --seed 42 --part 2 --out-file layer-2.stl
cargo run --release --locked -- --help
```

- `--parts` sets the total number of components, including the core and outer
  cap. `--inside` puts the first maze on the inner wall of its receiving layer.
  `--flip` alternates inner and outer grooves at successive joints.
- `--core-solid` replaces the hollow core with a plug and moves the storage
  cavity into the second piece. `--core-height` and `--core-diameter` still
  describe the space for the contents. Adjust `--core-gap` for additional
  headroom and `--base-gap` for clearance between floors.
- Use `--helix 0` for a straight maze. A nonzero helix rise must be divisible
  by the nub count. Use `--test` to print straight fit tracks before committing
  to a full puzzle. `--park-vertical` changes the final channel to vertical.
  `--park-thickness` adds an optional snap ridge.
- `--text-end 'Lid\Core'` labels the ends from the outside in. `--text-side`
  accepts one label per outer face, also separated by backslashes.
  `--text-inside` engraves the inside floors. To select a font, supply a TTF or
  OTF path using `--text-font` or `--text-font-end`.

By default the output contains all parts laid out separately. Use `--part N`
to export just that part, counting outward from 1. Use the same seed and
settings for all parts of one box. The generator prints its chosen seed if you
omit one. Install the printed layers from the core out. For each new layer,
turn it over, align its nubs with the groove openings, and follow the maze to
the stop.

STEP contains one named, closed faceted solid per component, in millimetres.
Open it directly in SolidCraft. It imports as a base solid that can be edited
with subsequent CAD operations. The original puzzle parameters are set through
the Rust CLI. STEP export simplifies the facets for CAD import and checks that
each shell remains closed. STL preserves the full tessellation for printing.
With no output path the CLI writes binary STL to stdout.

For a CGI installation, place the built `puzzlebox` beside `webform.cgi` and
configure the server to execute the wrapper as CGI. The wrapper runs the Rust
generator for both the form and the file download.

The native port retains RevK's A-shaped finish on the outside maze. Its
surface profiles, lettering and random mazes differ from the original C
implementation. Generate all parts of a box together using the Rust CLI.
The original source is retained as a reference.

Original design and generator copyright 2019 Adrian Kennard. See LICENSE.
The AJK mark is intended for tasteful, noncommercial prints. The A&A mark is
copyright and trademark Andrews & Arnold Ltd, with the original source's
conditions on its use.
