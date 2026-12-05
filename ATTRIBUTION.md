# Attributions

The source code in this repository is under the MIT License in [LICENSE](LICENSE), copyright (c) 2026 Vijay Shastry. That license does not cover the word list or the dictionary. Neither file is in git or in the application bundle. The first launch downloads them, and the About panel shows the notices stored beside those files.

The texts below are the notices those downloads require. They were copied from the upstream files on 2026-12-05.

## Crossword Nexus collaborative word list

The scored fill list is `xwordlist.dict` from [Crossword-Nexus/collaborative-word-list](https://github.com/Crossword-Nexus/collaborative-word-list). It is MIT, copyright (c) 2021 Crossword-Nexus. The installer stores that repository's `LICENSE` next to the list.

```
MIT License

Copyright (c) 2021 Crossword-Nexus

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## English dictionary

Clues and thesaurus senses come from `dictionary.jsonl.gz` in [CloudBytes-Academy/English-Dictionary-Open-Source](https://github.com/CloudBytes-Academy/English-Dictionary-Open-Source) `v2/`. The code in that repository is MIT, copyright (c) 2021 UberPython, and is not vendored here. The data is not under that MIT license. Each row's `source` field selects the terms below. The installer stores upstream `v2/LICENSE-DATA.md` next to the file.

### Webster's 1913 (`webster1913`)

Webster's Revised Unabridged Dictionary (1913), via [Project Gutenberg ebook 29765](https://www.gutenberg.org/ebooks/29765) and [OPTED](http://www.mso.anu.edu.au/~ralph/OPTED/). Public domain in the United States, with OPTED's conditions. OPTED's wording, including its spelling of Gutenberg, is:

> The only usage conditions are that if the material is redistributed, the content (not the formatting) remain in the public domain (ie free) and that the content be easily accessible in non-encoded plain text format at no cost to the end user. The origin of the content should also be acknowledged, including OPTED, Project Gutenburg and the 1913 edition of Webster's Unabridged Dictionary. If the material is to be included in commercial products, Project Gutenburg should be contacted first. There are no restrictions for personal or research uses of this material.

This project is not a commercial product. The name Project Gutenberg is not part of the app name and is not used to promote it.

### Open English WordNet (`oewn`)

Open English WordNet 2025+, copyright (c) 2019-present, The Open English WordNet Team, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). CloudBytes adapted the rows: one row per sense, normalized whitespace, and renamed part-of-speech codes (`n`, `v`, `a`, `s`, `r` to `noun`, `verb`, `adjective`, `adverb`).

Citation: John P. McCrae, Alexandre Rademaker, Francis Bond, Ewa Rudnicka and Christiane Fellbaum (2019). [English WordNet 2019 – An Open-Source WordNet for English](https://aclanthology.org/2019.gwc-1.31/). In *Proceedings of the 10th Global WordNet Conference – GWC 2019*, Wrocław.

Open English WordNet is derived from Princeton WordNet. Its [WNDB_License.txt](https://github.com/globalwordnet/english-wordnet/blob/main/WNDB_License.txt) requires this notice on all copies:

```
This software and database is being provided to you, the LICENSEE, by
the Open English Wordnet team under the Creative Commons Attribution 4.0
International License (CC-BY 4.0).

Open English Wordnet 2023 Copyright 2023 by the Open English Wordnet team.

Permission to use, copy, modify and distribute this software and
database and its documentation for any purpose and without fee or
royalty is hereby granted, provided that you agree to comply with
the following copyright notice and statements, including the disclaimer,
and that the same appear on ALL copies of the software, database and
documentation, including modifications that you make for internal
use or for distribution.

WordNet 3.1 Copyright 2011 by Princeton University.  All rights reserved.

THIS SOFTWARE AND DATABASE IS PROVIDED "AS IS" AND PRINCETON
UNIVERSITY MAKES NO REPRESENTATIONS OR WARRANTIES, EXPRESS OR
IMPLIED.  BY WAY OF EXAMPLE, BUT NOT LIMITATION, PRINCETON
UNIVERSITY MAKES NO REPRESENTATIONS OR WARRANTIES OF MERCHANT-
ABILITY OR FITNESS FOR ANY PARTICULAR PURPOSE OR THAT THE USE
OF THE LICENSED SOFTWARE, DATABASE OR DOCUMENTATION WILL NOT
INFRINGE ANY THIRD PARTY PATENTS, COPYRIGHTS, TRADEMARKS OR
OTHER RIGHTS.

The name of Princeton University or Princeton may not be used in
advertising or publicity pertaining to distribution of the software
and/or database.  Title to copyright in this software, database and
any associated documentation shall at all times remain with
Princeton University and LICENSEE agrees to preserve same.
```
