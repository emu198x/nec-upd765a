# Disk model

The crate's disk is a list of sectors for each track, not a recording of
flux. This page says what a sector holds, how the crate turns recorded
status into behaviour, how weak sectors work, and what happens when the
host changes a disk or saves state.

## The image

`DiskImage` holds tracks indexed by side and then by cylinder. Each
`DiskTrack` is a list of `DiskSector` in the order they sit on the track.

| Sector field | Meaning |
|---|---|
| `c`, `h`, `id`, `n` | The four ID bytes as recorded: cylinder, head, sector number and size code. They need not match where the sector is |
| `st1`, `st2` | The status the dumping tool recorded when it read the sector |
| `data` | The bytes stored for the sector. The length need not be 128 × 2^`n` |

The controller matches commands against the recorded ID bytes, so disks
that record deliberately wrong values behave as the commands on the
[Commands](commands.md) page describe.

What the image cannot hold:

- gaps, sync bytes, address marks or CRC bytes;
- where a sector sits on the revolution, or how long the track is;
- a part-written sector;
- data rate or recording mode: the command's MF bit is trusted and never
  checked against the disk.

### CRC errors

The crate reads four cases out of two recorded bits: DE (bit `20` of
`st1`) and DD (bit `20` of `st2`).

| `st1` DE | `st2` DD | The crate treats the sector as having |
|---|---|---|
| clear | clear | No error |
| set | clear | An ID CRC error |
| set | set | A data CRC error; weak-sector handling applies, and DE and DD are reported |
| clear | set | A data CRC error; weak-sector handling applies, and only DD is reported. No test covers this row |

A sector image cannot say that both the ID and the data are bad. DE with
DD is read as a data error only.

### Data marks

Bit `40` of `st2` (CM) means the sector has a deleted data mark. Bit `01`
of `st2` (MD) means it has no data mark at all. Read Data and Read Deleted
Data stop at a sector with MD. Read Track reads it anyway and reports MD.
Scan ignores MD and treats a recorded ST1 MA bit, or stored data shorter
than the sector, as a missing data mark.

### The `dsk` feature

With the `dsk` feature, `dsk::parse` reads CPCEMU DSK and extended DSK
images into a `DiskImage`, and `dsk::encode_extended` writes one out as
extended DSK. The container layout lives in the `format198x-amstrad-cpc-dsk`
crate. Encoding does not reproduce the original file's creator text,
padding, gap or filler fields.

## Weak sectors

Some copy-protected disks carry sectors that read differently each time.
The crate has two ways to reproduce that. Both apply to Read Data and Read
Deleted Data only, never to Read Track.

The crate counts consecutive reads of the same sector, identified by drive,
physical cylinder, head and sector number. The count is 0 on the first read
and goes up by one each time the same sector is read again with no other
sector read in between. Reading a different sector with Read Data or Read
Deleted Data, completing a write, formatting a track, inserting or ejecting
a disk in any drive, or `reset()` resets it. Read Track, Read ID and Scan
leave it alone. A sector
counts as read when its first byte is offered, not when it is selected.

### Stored copies

If a sector's stored data is longer than the sector and is a whole number
of times its length, the crate treats it as that many copies. Read number k
returns copy k modulo the number of copies, unchanged. This applies to
clean sectors too.

This follows the extended DSK definition's section on storing multiple
versions of weak sectors, which describes copies as whole multiples of the
sector size and leaves the choice of copy to the emulator. Rotating through
them in order is the crate's choice, made so that saved states replay
exactly. It is not a claim about how a real disk varies.

Stored data that is longer than the sector but not a whole multiple is not
treated as copies. The read uses the first 128 × 2^N bytes.

### Generated variation

If a sector has a data CRC error recorded and holds a single copy, the
first read returns the stored bytes. Later consecutive reads change some of
them:

- On the second read, each byte at an offset that is a multiple of 29 and
  below 64 is XORed with its own offset. That is offsets 0, 29 and 58, and
  XOR with 0 leaves offset 0 unchanged.
- From the third read on, every byte at a multiple of 29 through the whole
  sector is XORed with the low eight bits of its offset.

The recipe is copied from Fuse 1.7.0. It is deterministic so that saved
states replay exactly.

**This is the weakest claim in the crate.** A real controller reading a
marginal sector does not produce this pattern; it produces whatever the
read electronics resolve that time. The recipe exists because most
available +3 disk images hold one copy of each weak sector, so the varying
data is lost, and loaders that check for variation would otherwise fail.
The suite's decision record names the Speedlock loaders as the case that
prompted it. It was chosen because it satisfies those loaders in another
emulator, not because it was measured.

The suite's decision record sets limits on this model that still bind the
crate:

- The recipe triggers only on a recorded data CRC error, never on a clean
  sector. Stored copies rotate whatever the recorded status.
- It depends only on the re-read count, never on time or rotation.
- It is one recipe for all disks. A title that needs a different recipe is
  a reason to find a better dump, not to add a second recipe.
- Stored copies always win over the recipe.

Every read that reaches the end of the sector still reports the recorded
CRC error.

Tested by `marginal_sector_first_read_is_recorded_bytes_verbatim`,
`marginal_sector_second_read_varies_bytes`,
`marginal_sector_third_read_mangles_full_sector`,
`intervening_different_sector_resets_marginal_counter`,
`clean_sector_reads_deterministic_across_repeats` and
`abandoned_read_does_not_count_an_unvisited_future_marginal_sector`.
Stored copies have no test in this repository; see
[Verification](verification.md#behaviour-with-no-test-in-this-repository).

## Writing

A disk is mounted read-only by `insert_disk`. `insert_disk_with_writable`
takes a flag that says whether the mount is writable. Writes change the image in the controller's memory
only. The crate never writes to a file.

`disk_for_export` lends the host the live image so it can save it. It
refuses while a Write Data, Write Deleted Data or Format Track is in its
execution phase, so that an export never contains a half-finished
operation presented as complete.

What a write or format leaves behind is described under
[Write Data](commands.md#write-data-05-and-write-deleted-data-09) and
[Format Track](commands.md#format-track-0d).

Tested by
`export_refuses_active_writes_without_aborting_and_returns_committed_bytes`
and `export_refuses_active_format_and_allows_read_only_images`.

## Changing the disk

`insert_disk`, `insert_disk_with_writable` and `eject_disk` are physical
events. If a read, write, scan, format or clocked search is running on
that drive, it ends at once:

- reads and Read ID end with ST0 `48` set, keeping any status already met;
- writes, scans and formats end with ST0 `48` set and ST1 clear.

No further bytes are offered, so a read never mixes bytes from two disks.
Changing the disk in another drive has no effect on the command.

This is the crate's policy for a host action. It does not model how a real
drive's READY line behaves as a disk is pulled out, or what the controller
reports then.

A disk change also resets the weak-sector count, the drive's Read ID
cursor and its spindle position.

Tested by
`changing_selected_disk_aborts_reads_without_delivering_more_cached_bytes`,
`changing_unrelated_disk_does_not_abort_or_change_selected_read`,
`media_change_keeps_encountered_mark_and_excludes_incomplete_crc`,
`media_change_aborts_transfer_before_replacement_can_be_written` and
`scan_ejection_aborts_without_a_fictitious_comparison`.

## Saving state

`Upd765a` implements Serde's `Serialize` and `Deserialize`. The saved state
includes the mounted disks with every byte written so far, so restoring it
needs no separate image.

Three things a host must know:

- **Spindle state is separate.** The spindle state, the programmed head
  load time and any search in progress are saved apart from the rest of
  the controller. Save `read_id_timing()` beside the controller and restore it with `restore_read_id_timing()`. See
  [Rotation](timing-and-drive-interface.md#rotation).
- **The command list is append-only.** The saved form identifies the
  command in progress by its position in a list, so new commands are added
  at the end. Write Deleted Data shares Write Data's entry and is told
  apart by the opcode byte kept in the command buffer.
- **Call `after_restore()` after loading.** It repairs one case: a state
  saved by an older version in the middle of a Read Data or Read Deleted
  Data on a sector with an ID CRC error, which that version would have
  delivered. It ends the command with the ID CRC error instead, and drops
  any control mark the old version had already counted. It changes
  nothing else.

`reattach_disk` mounts an image without treating it as a disk change. It
is for a host that restores the image separately from the controller. A
host that saves the controller whole should not call it, because replaying
the original image would discard what was written.

The format a machine wraps round this state, and its version numbers, are
the machine's business and are not described here.

Tested by `reattach_disk_preserves_cached_read_state`,
`insert_disk_still_clears_cached_read_state` and
`legacy_bad_id_normalization_discards_a_previously_visited_data_mark`.
