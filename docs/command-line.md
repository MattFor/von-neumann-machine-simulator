# Command Line

`run` runs a program without the window and prints its output, one value per line:

```sh
von-neumann-machine-simulator run tests/programs/lmc-add.asm --machine lmc --input 12,30
```

- `--machine standard|johnny|bonsai|lmc|marie|cardiac|sap1` picks the machine. Without it, a file
  runs on the set it carries, `.ram` on Johnny and JSON on Standard; `.asm` needs it.
  A `.ram` file runs on `johnny` or `bonsai`, a `.mas` file only on `marie`, and every
  file is checked against the machine it runs on, as **Open** does.
- `--input 1,2,-3` is what `IN` reads. `0x` and `0b` values are words in the machine's
  encoding, so `0xFFFF` is -1 on MARIE. `--input ""` is no input; an empty item between
  commas is an error.
- `--max-steps N` stops after `N` instructions (100000 by default).
- `--trace` prints every instruction to stderr: address, word, mnemonic and the
  accumulator after it.

The exit code says how it ended: 0 halted, 1 bad arguments or file, 2 step limit
reached, 3 waiting for input with none left, 141 the reader went away (`| head`), as with
other tools. A run also says which on stderr. `--help` lists all of it, and `--version`
prints the version. Without
arguments the window opens, and with only a file it opens that.
[`tests/programs`](../tests/programs) has textbook programs for every machine.

`check` runs programs through the cases of an [exercise](exercises.md) and prints a line for
each:

```sh
von-neumann-machine-simulator check assets/exercises.json tests/programs/lmc-*.asm --exercise "Add two numbers" --machine lmc
```

- `--exercise` names one of the file, by its number or its title. A file with one exercise
  needs none.
- `--machine` works as for `run`. Without it the machine of the exercise counts.

It exits with 0 when every program is right and 4 when one is wrong or does not load.

`convert` loads a program and saves it in the format of the output file's extension,
`.json`, `.ram`, `.asm` or `.mas`:

```sh
von-neumann-machine-simulator convert tests/programs/marie-add.asm add.mas --machine marie
```

`--machine` works as for `run`. A program the output format cannot hold, like a Standard one
as `.ram`, is refused with exit code 1; a conversion that works exits with 0.
