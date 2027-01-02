# Exercises

The **Exercises** tab has 21 tasks, from printing a number to sorting three. Most work on any
machine with input and output. The others are for Johnny, Bonsai, MARIE or SAP-1 and use their
cells.

![The exercise "Add two numbers", where a program that subtracts gets one of three cases right](images/exercises.png)

**Start** goes to the Machine tab with the task above the machine. A custom program stays there,
an example makes room. **Start Empty** does the same with an empty memory, and asks before it
erases a custom program.

**Check** runs the program through every case, each from the start, and says what went wrong:
`printed 18 instead of 42`, `still running after 100000 instructions` or
`waits for another number instead of halting`. The count of right cases stays beside the button
until the program changes. Pressed on the Exercises tab, it runs the program of the previous tab,
Assembly or Machine. A solved exercise stays marked in the list, also after a restart of the app.

## Custom exercises

Write a JSON file with one exercise or a list of them:

```json
[
  {
    "title": "Average",
    "task": "Read two numbers and print their average, rounded down.",
    "machine": "lmc",
    "cases": [
      { "input": [4, 10], "output": [7] },
      { "input": [3, 4], "output": [3] }
    ]
  },
  {
    "title": "Swap",
    "task": "Swap the numbers in cells 100 and 101.",
    "machine": "johnny",
    "cases": [
      { "before": [[100, 6], [101, 7]], "after": [[100, 7], [101, 6]] }
    ]
  }
]
```

| Field       | Meaning                                                                     |
|-------------|-----------------------------------------------------------------------------|
| `title`     | The name in the list and for `--exercise`                                   |
| `task`      | What to do                                                                  |
| `machine`   | A name `--machine` takes. Leave it out for any machine                      |
| `max_steps` | The most instructions a case may take, 100000 if left out, at most 10000000 |
| `cases`     | What the program is given and what must come out                            |

A case has any of these fields. A misspelled field is an error, so it cannot pass unnoticed.

| Field    | Meaning                                                             |
|----------|---------------------------------------------------------------------|
| `input`  | The numbers `IN` reads, in order                                    |
| `output` | Every number the program must print, in order. Left out, it is none |
| `before` | Cells to set before the run, as `[address, number]`                 |
| `after`  | What cells must hold after it                                       |

Addresses and numbers are decimal, also on MARIE. A program must halt, and it may not wait for
more numbers than the case gives.

Students open the file with **Open Exercises** or drop it on the window. The tab shows them
every case. To mark with cases they have not seen, keep a second file with the same titles.

## Marking a class

`check` runs any number of programs through one exercise and prints a line for each:

```sh
von-neumann-machine-simulator check homework.json handed-in/*.asm --exercise Average
```

```
ok    handed-in/anna.asm: all 2 cases
FAIL  handed-in/ben.asm: 0 of 2 cases. Given 4, 10: printed 14 instead of 7
FAIL  handed-in/eve.asm: line 6: unknown label avrage
```

The number of right programs goes to stderr. The exit code is 0 when all are right and 4 when
one is wrong, so it also works in an autograder. The machine of the exercise counts, whatever
instruction set a `.json` program brings. `--machine` picks another one.
