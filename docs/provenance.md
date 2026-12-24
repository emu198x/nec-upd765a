# Where this code comes from

We checked `emu198x-nec-upd765a` on 24 December 2026, at `5892888`, before
moving it from GPL-2.0-or-later to MIT OR Apache-2.0.

**What we read:** all of the library, and only some of the tests. We found no
code taken from a copyleft program.

**Where its facts come from:** NEC's µPD765 data sheet (December 1978),
µPD765A/B data sheet and Application Note 8 (1979); the Extended DSK
specification, revision 5; the +3 service manual.

Comments say where Fuse or MAME settled a behaviour that the data sheets leave
open. Those are facts about the chip. The weak-sector pattern is our own, using
the public-domain SplitMix64 generator.

That is a reader's judgement, not proof that the code is original, and we don't
claim a clean room: the code was written with the help of language models, which
may have seen other people's programs. Facts about hardware aren't code.

Versions published before the change keep the licence they came with.
