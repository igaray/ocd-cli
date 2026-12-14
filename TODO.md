TODO:
- big: pattern match, maintenance, tui, id3, elephant, logging
- MAINTENANCE
  - [ ] use https://github.com/baoyachi/shadow-rs to remove build time hacks for version string
  - [ ] use tracing for logging
    - https://github.com/igaray/ocd-cli/issues/36
  - DOCUMENT
    - [ ] add examples to README
      - https://github.com/igaray/ocd-cli/issues/50
  - TESTING
    - [ ] setup ci coverage
      - https://github.com/igaray/ocd-cli/issues/42
    - [ ] add failure tests to lexer
      - https://github.com/igaray/ocd-cli/issues/20
    - [ ] add failure tests to lalrpop parser
      - https://github.com/igaray/ocd-cli/issues/21
    - [ ] move lalrpop tests to main mrn module and make parser-implementation agnostic, and use test cases to test the different parsers.
      - https://github.com/igaray/ocd-cli/issues/49
  - MRN
    - [ ] move thread rng from pattern_match module to config
    - [x] implement range checks for index tokens and florbs
    - [x] bug: improve insert error message
      - https://github.com/igaray/ocd-cli/issues/19
    - [x] bug: fix multiple periods in filename
      - https://github.com/igaray/ocd-cli/issues/33
- MRN
  - [ ] FEAT make index show i / total
  - [ ] FEAT allow index ranges in interactive reordering
  - [ ] FEAT immediate invalid index error detection and retry in interactive reordering
  - [ ] BUG correct padding in interactive reorder when index > 10 and field is only one character
  - [ ] BUG `ocd mrn --dry-run --git "p '_{X}' '{1}'"` produces:
    - no capture on "index.md"
    - rename of "index.md" to "./"
  - [ ] BUG better error message when strings are double quoted instead of single-quoted. in general, review when 'invalid token' is printed and see if more context can be provided
  - [ ] FEAT fold tss into mrn as an instruction
    - https://github.com/igaray/ocd-cli/issues/47
    - https://github.com/igaray/ocd-cli/issues/25
    - plan creation:
      - compare ocd::tss::create_plan vs ocd:mrn::create_plan
      - make non-recursive cases use walkdir anyway by limiting max depth as in tss
      - add maxdepth arg
      - general structure:
        - walk dir to generate file list
        - apply filters according to config, see how to integrate walkdir better with glob
        - integrate tss image and hidden file filters optionally
    - the plan actions must change so that actions include both move and rename optionally
    - the plan actions must also include a noop, and each instruction application should check that it actually changes something
    - the plan must also change so that all intermediate steps are recorded, and the final action is the one that has all changes to be applied.
    - maybe actions must distinguish between full path, filename, and extension somehow
    - maybe extension modifications should be an action component
    - tss must be a token in the lalrpop grammar
    - tss must be a rule in the lalrpop grammar
    - test lexer and parser
    - the tss instruction will:
      - take the file path and name, try to find a date in it, and if will move the file into a folder named after the date
      - the final plan application must ensure that folders are created, and created folder and registered
    - double check and unify the filesystem manipulation code
      - compare ocd::rename_file vs ocd::fs_rename_file
      - ocd::move_file
  - [x] FEAT improve ea (renamed to `em`; the quotes stay)
    - https://github.com/igaray/ocd-cli/issues/37
  - [ ] FEAT refactor case commands
    - [ ] https://github.com/igaray/ocd-cli/issues/32
    - [ ] collapse join/split into case conversions, rethink the case join/split instructions, maybe just have to_{camel,snake,kebab}
  - [ ] FEAT more robust interactive reorder
    - no panic, return result
    - make user input more robust, not just a single-space-separated list of correct indices, use proper tokenizer
- TSS
  - [ ] (?) FEAT add an option to tss to select/restrict data source
        this is to allow controlling how the destination function works,
        mostly to disallow filesystem metadata
  - [ ] (?) FEAT add an option to allow the user to specify which extensions are considered image files.
- User interface
  - [ ] do something with the output of the external git command when using git to rename files.
  - [ ] review output wrt verbosity levels
    - https://github.com/igaray/ocd-cli/issues/31
  - [ ] FEAT prettier interactive reorder
    - use ariadne for showing each field index
  - [ ] FEAT prettier table output
    - https://github.com/igaray/ocd-cli/issues/28
  - [ ] FEAT progress bar while renaming
    - https://github.com/igaray/ocd-cli/issues/29
  - [ ] FEAT add interactive mode with RATATUI
    - https://github.com/igaray/ocd-cli/issues/48
    - mrn program input field
    - file listing options panel with glob input field
    - interactive preview of buffer modification
    - view filename buffer state for every instruction
    - decouple the engine from the ui, use a channel to inform events and allow ui to decide on presentation.
    - implement a tracing subscriber that captures logs when in tui mode and prints them in a separate tab
- ID3 fixer
  - https://github.com/igaray/ocd-cli/issues/51
- Elephant Mode
  - https://github.com/igaray/ocd-cli/issues/52
  - file lock to ensure singleton daemon process
  - configuration file
  - sqlite database for known files
  - system notifications on new file detection on osx and linux

---
# Old Documentation

* Examples

```bash
$ tree
.
├── eighth_ninth_tenth.txt
├── fifth_sixth_seventh.txt
├── first_second_third_fourth.txt
└── folder
    ├── eighth_ninth_tenth.txt
    └── folder2
        └── fifth_sixth_seventh2.txt

2 directories, 5 files

# Add extension 666, only to files in the current directory.
$ np +e 666
eighth_ninth_tenth.txt        => eighth_ninth_tenth.666
fifth_sixth_seventh.txt       => fifth_sixth_seventh.666
first_second_third_fourth.txt => first_second_third_fourth.666

# Add extension 666, only to files in the current directory starting with f.
$ np -g "f*" +e 666
fifth_sixth_seventh.txt       => fifth_sixth_seventh.666
first_second_third_fourth.txt => first_second_third_fourth.666

# Add extension 666 recursively, defaults to only files.
$ np -R +e 666
/home/igaray/tmp/test/eighth_ninth_tenth.txt
    => /home/igaray/tmp/test/eighth_ninth_tenth.666
/home/igaray/tmp/test/fifth_sixth_seventh.txt
    => /home/igaray/tmp/test/fifth_sixth_seventh.666
/home/igaray/tmp/test/first_second_third_fourth.txt
    => /home/igaray/tmp/test/first_second_third_fourth.666
/home/igaray/tmp/test/folder/eighth_ninth_tenth.txt
    => /home/igaray/tmp/test/folder/eighth_ninth_tenth.666
/home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.txt
    => /home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.666

# Add extension 666 recursively, only to files starting with the letter f.
$ np -R -g "f*" +e 666
/home/igaray/tmp/test/fifth_sixth_seventh.txt
    => /home/igaray/tmp/test/fifth_sixth_seventh.666
/home/igaray/tmp/test/first_second_third_fourth.txt
    => /home/igaray/tmp/test/first_second_third_fourth.666
/home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.txt
    => /home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.666

# Add extension 666 recursively, only to directories starting with f.
$ np -M d -R -g "f*" +e 666
/home/igaray/tmp/test/folder         => /home/igaray/tmp/test/folder.666
/home/igaray/tmp/test/folder/folder2 => /home/igaray/tmp/test/folder/folder2.666

# Add extension 666 recursively, to both files and directories starting with f.
$ np -M b -R -g "f*" +e 666
/home/igaray/tmp/test/fifth_sixth_seventh.txt
    => /home/igaray/tmp/test/fifth_sixth_seventh.666
/home/igaray/tmp/test/first_second_third_fourth.txt
    => /home/igaray/tmp/test/first_second_third_fourth.666
/home/igaray/tmp/test/folder
    => /home/igaray/tmp/test/folder.666
/home/igaray/tmp/test/folder/folder2
    => /home/igaray/tmp/test/folder/folder2.666
/home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.txt
    => /home/igaray/tmp/test/folder/folder2/fifth_sixth_seventh2.666
```

---
``-p SOURCE_PATTERN DESTINATION_PATTERN``

The pattern matching filter makes regular expressions usable.
This is the most useful operator and is taken directly from **pyRenamer**'s code.

**Pattern**     | **Description**
----------------|----------------
``{#}``         | Numbers
``{L}``         | Letters
``{C}``         | Characters (Numbers & letters, not spaces)
``{X}``         | Numbers, letters, and spaces
``{@}``         | Trash
``{numX+Y}``    | Generates a number, padded to **X** characters with leading 0s, stepping by **Y**. **X** may be absent. **Y** may be absent and defaults to 1.
``{numX+Y,Z}``  | Generates a number, padded to **X** characters with leading 0s, stepping by **Y**. **X** may be absent. **Y** may be absent and defaults to 1.
``{rand}``      | Generates a random number from 0 to 100.
``{randX}``     | Generates a random number from 0 to **X**.
``{randX-Y}``   | Generates a random number from **X** to **Y**.
``{randX-Y,Z}`` | Generates a random number from **X** to **Y**, padded to **Z**. characters.
``{date}``      | Generates the date (e.g. 2014-12-31)
``{year}``      | Generates the year (e.g. 2014)
``{month}``     | Generates the month number (e.g. 12)
``{monthname}`` | Generates the month’s name (December)
``{monthsimp}`` | Generates the months abbreviated name (e.g. Dec)
``{day}``       | Generates the day’s number (31)
``{dayname}``   | Generates the day’s name (e.g. Wednesday)
``{daysimp}``   | Generates the day’s abbreviated name (e.g. Wed)

* Examples

---
```bash
% pwd
/Users/inaki/Music/Thriftworks - Deviation (2013)/Thriftworks - Deviation (2013)

% ls -1
01 - Untrue.mp3
02 - Fits the Bill.mp3
03 - Feeding Time.mp3
04 - Someone (feat. Oriel Poole).mp3
05 - The Touch.mp3
06 - Metal Tho.mp3
07 - Terminally Chill.mp3
08 - Nanometer.mp3

% name-pryer.py -v 3 -p "{#} - {X}" "{1} {2}"
actions:
verbosity 3
pattern   {#} - {X} {1} {2}

setting verbosity level to 3
----------------------------------------------------------------------
pattern {#} - {X} {1} {2}
01 - Untrue.mp3                      => 01 Untrue.mp3
02 - Fits the Bill.mp3               => 02 Fits the Bill.mp3
03 - Feeding Time.mp3                => 03 Feeding Time.mp3
04 - Someone (feat. Oriel Poole).mp3 => 04 Someone (feat. Oriel Poole).mp3
05 - The Touch.mp3                   => 05 The Touch.mp3
06 - Metal Tho.mp3                   => 06 Metal Tho.mp3
07 - Terminally Chill.mp3            => 07 Terminally Chill.mp3
08 - Nanometer.mp3                   => 08 Nanometer.mp3

y/n?
y

% ls -1
01 Untrue.mp3
02 Fits the Bill.mp3
03 Feeding Time.mp3
04 Someone (feat. Oriel Poole).mp3
05 The Touch.mp3
06 Metal Tho.mp3
07 Terminally Chill.mp3
08 Nanometer.mp3
```

### Transformations

Transformations visit every file name in the buffer and transform them in some way. None of the transformations will affect the extension or the period just before the extension.

---
``-C``

Split words in camelCase.

* Example

```bash
% ls -1
folder
EighthNinthTenth.txt
FifthSixthSeventh.txt
FirstSecondThirdFourth.txt

$ np -C
EighthNinthTenth.txt       => Eighth Ninth Tenth.txt
FifthSixthSeventh.txt      => Fifth Sixth Seventh.txt
FirstSecondThirdFourth.txt => First Second Third Fourth.txt

y/n?

% ls -1
folder
Eighth Ninth Tenth.txt
Fifth Sixth Seventh.txt
First Second Third Fourth.txt
```

---
``+C``

Join words separated by underscores into camelCase.

* Example

```bash
% ls -1
folder
eighth_ninth_tenth.txt
fifth_sixth_seventh.txt
first_second_third_fourth.txt

$ np +C
eighth_ninth_tenth.txt        => EighthNinthTenth.txt
fifth_sixth_seventh.txt       => FifthSixthSeventh.txt
first_second_third_fourth.txt => FirstSecondThirdFourth.txt

y/n?

% ls -1
folder
EighthNinthTenth.txt
FifthSixthSeventh.txt
FirstSecondThirdFourth.txt
```

---
``-c [lc | uc | tc | sc]``

Change case.
If you wish to capitalize the extension, use the ``-e`` flag.

* Options
  * **lc**: lowercase
  * **uc**: uppercase
  * **tc**: title case
  * **sc**: sentence case

* Examples

```bash
$ ls
folder  eighth_ninth_tenth  fifth_sixth_seventh  first_second_third_fourth

$ np -c uc
eighth_ninth_tenth        => EIGHTH_NINTH_TENTH
fifth_sixth_seventh       => FIFTH_SIXTH_SEVENTH
first_second_third_fourth => FIRST_SECOND_THIRD_FOURTH

$ np -c tc
eighth_ninth_tenth        => Eighth_Ninth_Tenth
fifth_sixth_seventh       => Fifth_Sixth_Seventh
first_second_third_fourth => First_Second_Third_Fourth

$ np -c sc
eighth_ninth_tenth        => Eighth_ninth_tenth
fifth_sixth_seventh       => Fifth_sixth_seventh
first_second_third_fourth => First_second_third_fourth
```

---
``-d X [Y | end]``

Delete from position X to Y [or end].
The end is just before the last period.

* X must be a non-negative integer.
* Y must be a either the string 'end' or a non-negative integer.

* Examples

```bash
$ ls
folder  eighth_ninth_tenth  fifth_sixth_seventh  first_second_third_fourth

$ np -d 0 4
eighth_ninth_tenth        => h_ninth_tenth
fifth_sixth_seventh       => _sixth_seventh
first_second_third_fourth => _second_third_fourth

$ np -d 4 end
eighth_ninth_tenth        => eigh
fifth_sixth_seventh       => fift
first_second_third_fourth => firs
```

---
``-i X [Y | end]``

Insert X at position Y [or end].
The end is just before the last period.

* X must be a string
* Y must be either the string 'end' or a non-negative integer

* Examples

```bash
$ ls
folder  eighth_ninth_tenth  fifth_sixth_seventh  first_second_third_fourth

$ np -i xxx_ 0
eighth_ninth_tenth        => xxx_eighth_ninth_tenth
fifth_sixth_seventh       => xxx_fifth_sixth_seventh
first_second_third_fourth => xxx_first_second_third_fourth

$ np -i xxx_ 6
eighth_ninth_tenth        => eighthxxx__ninth_tenth
fifth_sixth_seventh       => fifth_xxx_sixth_seventh
first_second_third_fourth => first_xxx_second_third_fourth

$ np -i _xxx end
eighth_ninth_tenth        => eighth_ninth_tenth_xxx
fifth_sixth_seventh       => fifth_sixth_seventh_xxx
first_second_third_fourth => first_second_third_fourth_xxx
```

---
``[+|-]e [EXT]``

Modifies the extension.
* ``+e EXT`` adds the extension to the file name.
* ``-e`` removes the existing extension from the file name.
* ``-e EXT`` changes the existing extension to ``EXT``.

* Examples

---
``-r X Y``

Replace X with Y.

---
``-s [sd | sp | su | ud | up | us | pd | ps | pu | dp | ds | du ]``

Convert one character to another.

* Options:
  * **sd**: spaces to dashes
  * **sp**: spaces to periods
  * **su**: spaces to underscores
  * **ud**: underscores to dashes
  * **up**: underscores to periods
  * **us**: underscores to spaces
  * **pd**: periods to dashes
  * **ps**: periods to space
  * **pu**: periods to underscores
  * **dp**: dashes to periods
  * **ds**: dashes to spaces
  * **du**: dashes to underscores

* Examples

---
``-n``

Sanitizes filenames by removing anything that is not an alphanumeric field.

* Examples

---
``-t [1 | 2 | 3]``

Interactive tokenization mode. Tokenizes the file name and prints out each token with a reference character underneath it. It then waits for the user to input a pattern indicating how the tokens should be rearranged.

If mode is 1, then the input pattern is expected to be simple a space-separated list of token indicators.

If mode is 2, then the input pattern is expected to be a match expression similar to the ones used with the ``-p`` flag. The input string will be the new filename, after having all occurrences of ``{X}`` patterns replaced, where ``X`` is a token reference.

If mode is 3, it behaves exactly the same as mode 2 except that the token references do not need to be surrounded by braces, but anything matching a token reference will be replaced by the referenced token.

* Examples
