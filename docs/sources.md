# Sources

These are the published documents the other pages cite. A page gives a
short name and a printed page or section; this page gives the full
identity.

The citations were first taken from the crate's source and tests and from
the working records kept while the crate was developed. I have since
checked each printed-page citation against the documents themselves and
corrected the pages where they differed. Citations to the A/B data sheet
by section name could not be checked; see below. Where a document's own
text and a page here differ, the document wins and the page should be
corrected.

## Manufacturer documents

| Short name | Document |
|---|---|
| 1978 data sheet | *µPD765 Single/Double Density Floppy Disk Controller*, data sheet. NEC Microcomputers, Inc., December 1978. 20 pages. The back page carries the print code SP765-12-78. Cited by printed page number |
| A/B data sheet | *µPD765A/µPD765B Single/Double Density Floppy-Disk Controller*, data sheet. NEC. 17 pages, printed 5-3 to 5-19, which suggests a section of a larger data book. The first page carries the code NECEL-000324. Cited by printed page number in the form 5-7, or by section name. **No date or revision is printed on any page**; see below |
| 1979 application note | *Application Note 8: µPD765 Single/Double Density Floppy Disk Controller*, Richard Weiner and Gregory York. NEC Microcomputers, Inc. 34 pages. Cited by printed page number (the printed number is one less than the page's position in the document; the appendix pages are unnumbered). The back page carries a 1979 print code beginning APP8 whose month is hard to read; March comes from the title under which the document is distributed |
| NEC APC System Reference Guide | *NEC APC System Reference Guide*. NEC Information Systems, Inc., April 1983. Document 819-000100-1003. Cited by printed page numbers A3-12, which describes the controller's processor interface, and A3-15, which carries the note on MFM with 128-byte sectors. The A3-15 footer did not survive text extraction; the page lies between those printed A3-14 and A3-16 |
| +3 service manual | *ZX Spectrum +3 Service Manual*. Amstrad. 20 pages, cited by page number. Page 2 prints the publisher as Amstrad PLC; the title is as distributed, because the cover page was not transcribed. **No year is printed**; see below |

## Disk image format

| Short name | Document |
|---|---|
| Extended DSK definition | Marco Vieth, Ulrich Doewich and Kevin Thacker, *Extended DSK image definition*, revision 5, section "Storing Multiple Versions of Weak/Random Sectors". Published at <https://cpctech.cpcwiki.de/docs/extdsk.html>. The records say the text was read from a search index extract because the site's certificate did not match |

## Other emulators

The pages name other emulators where the crate follows one, differs from
one, or was compared with one. They are not sources for what the chip
does.

| Name | Version |
|---|---|
| Fuse | 1.7.0 for the code the crate's comments refer to; commit `0ff7fe676394aa357f49b6fbdc3ecb38a6592ab2` for the recorded runs |
| MAME | 0.289 installed binary for the recorded runs, source revision unknown; commit `9391e1eff80eb04abd58d48218a1d3b9643c1ea8` where its source was read |
| Arnold | Kevin Thacker's source archive, as captured by the Internet Archive on 8 June 2017: <https://web.archive.org/web/20170608014028id_/http://cpctech.cpc-live.com/arnoldsrc.zip>, SHA-256 `bf124873d8e4a71cb0cb9ac92d846e4b0540c531c1581cc64cdb4e63145d58bd`. The capture date is not a publication date; the source commit is unknown |
| zxsp | Commit `27d2c30d86d3f4877e24dd3dd97d7ebd51bab7c6` |
| lib765 | Named once in the crate's source, for Sense Interrupt Status with nothing pending. Version not recorded |

## Not fully identified

These are cited on the pages but I could not establish a complete
published identity for them. I have not guessed.

- **The A/B data sheet's date and revision.** The PDF consulted, from a
  third-party mirror, prints neither on any of its 17 pages. Its pages
  hold the features, pin functions, the A/B differences, AC
  characteristics, the register tables, the command table and the data
  format, but no command descriptions. (It also says on 5-3 that there are
  16 commands and on 5-13 that there are 15.)
- **The HTML transcription of the A/B data sheet**, attributed to NEC
  Electronics, whose original scan is unknown. It is published at
  <https://www.tiffe.de/Robotron/Bausteinuebersicht/FDC/necfdc.htm>.
  Citations by section name (Seek, Invalid, polling) come from it,
  because the PDF has no such sections. I could not check those
  citations, and whether the transcription and the PDF are the same
  edition is not established. The one overlap is RESET: the PDF (5-4)
  gives an interrupt within 1.024 ms when a drive is ready during reset;
  the transcription is recorded as giving a polling interval of 1.024 ms
  at 8 MHz or 2.048 ms at 4 MHz.
- **The +3 service manual's year.** None is printed. The circuit diagram
  on page 19 carries an issue block whose latest entry, as far as a
  low-resolution scan shows, is dated 1987, so this edition is from 1987
  or later.
- **The application note page defining DTL**, cited in the records as PDF
  page 32. That is an unnumbered appendix page of the 1979 application
  note, which reprints the 1978 data sheet's command symbol table (printed
  p9).
- **Kevin Thacker's controller tests** from a 2019 archive
  (<https://web.archive.org/web/20190913223623id_/http://cpctech.cpc-live.com/test.zip>),
  with the comments in his Arnold source. They contain a first-hand report
  about N = 0 and DTL on his own machine, but no trace that settles it.
  [Known gaps](known-gaps.md#n--0-with-dtl--0) summarises the report.
- **The +3's unit-select wiring.** The crate's source states that only the
  first select line reaches the drive selector and attributes the same
  observation to Fuse. No document is cited.
- **The Intel controller Fuse cites** for Sense Interrupt Status with
  nothing pending. The records name it as the Intel 82078; no document is
  identified.
